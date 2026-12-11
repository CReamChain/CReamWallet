use std::{collections::HashSet, fs::File, io::Read, net::SocketAddr, path::Path, path::PathBuf};

use creamchain_cli::{https_status, NetworkManifest};

const MAX_CONFIG_BYTES: u64 = 8192;
const MAX_OBSERVERS: usize = 4;

pub(super) struct Observer {
    address: SocketAddr,
    tls_name: String,
    ca: PathBuf,
}

pub(super) fn load(profile: &Path) -> Result<Option<Vec<Observer>>, String> {
    let path = profile.join("devnet-observers.txt");
    let file = match File::open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("Cannot open {}: {error}", path.display())),
    };
    let mut config = String::new();
    file.take(MAX_CONFIG_BYTES + 1)
        .read_to_string(&mut config)
        .map_err(|error| format!("Cannot read {}: {error}", path.display()))?;
    if config.len() as u64 > MAX_CONFIG_BYTES {
        return Err("Observer configuration exceeds the size limit.".into());
    }
    parse(&config, profile).map(Some)
}

fn parse(config: &str, profile: &Path) -> Result<Vec<Observer>, String> {
    let mut addresses = HashSet::new();
    let mut observers = Vec::new();
    for (index, line) in config.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let invalid = || format!("Invalid observer configuration on line {}.", index + 1);
        let mut columns = line.split('|').map(str::trim);
        let address: SocketAddr = columns
            .next()
            .ok_or_else(invalid)?
            .parse()
            .map_err(|_| invalid())?;
        let tls_name = columns
            .next()
            .filter(|name| !name.is_empty())
            .ok_or_else(invalid)?;
        let ca = columns
            .next()
            .filter(|path| !path.is_empty())
            .ok_or_else(invalid)?;
        if columns.next().is_some() || address.port() == 0 {
            return Err(invalid());
        }
        let canonical_address = SocketAddr::new(address.ip().to_canonical(), address.port());
        if !addresses.insert(canonical_address) {
            return Err(format!("Duplicate observer address on line {}.", index + 1));
        }
        observers.push(Observer {
            address,
            tls_name: tls_name.into(),
            ca: profile.join(ca),
        });
        if observers.len() > MAX_OBSERVERS {
            return Err(format!("Configure at most {MAX_OBSERVERS} observers."));
        }
    }
    if observers.len() < 2 {
        return Err("Configure at least two distinct observers for comparison.".into());
    }
    Ok(observers)
}

pub(super) fn fetch_matching(
    observers: Vec<Observer>,
    manifest: &NetworkManifest,
) -> Result<https_status::VerifiedChain, String> {
    let snapshots = std::thread::scope(|scope| {
        let workers: Vec<_> = observers
            .into_iter()
            .map(|observer| {
                scope.spawn(move || {
                    https_status::fetch_verified_chain(
                        observer.address,
                        &observer.tls_name,
                        &observer.ca,
                        manifest,
                    )
                })
            })
            .collect();
        workers
            .into_iter()
            .filter_map(|worker| worker.join().ok()?.ok())
            .collect::<Vec<_>>()
    });
    choose(snapshots, |candidate, previous| {
        candidate.check_update_from(previous).is_ok()
    })
}

fn choose<T>(mut snapshots: Vec<T>, preserves: impl Fn(&T, &T) -> bool) -> Result<T, String> {
    if snapshots.len() < 2 {
        return Err(
            "Observer comparison unavailable. Fewer than two observers returned verified history."
                .into(),
        );
    }
    let selected = snapshots.iter().enumerate().position(|(index, candidate)| {
        snapshots.iter().enumerate().all(|(other_index, other)| index == other_index || preserves(candidate, other))
    }).ok_or("Observer conflict. No verified snapshot preserves the history and revocations reported by every responding observer.")?;
    Ok(snapshots.swap_remove(selected))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preserves(candidate: &(&[u8], u8), previous: &(&[u8], u8)) -> bool {
        candidate.0.starts_with(previous.0) && candidate.1 >= previous.1
    }

    #[test]
    fn selects_snapshot_that_extends_history_and_revocations() {
        let first = (&[0][..], 1);
        let newer = (&[0, 1][..], 2);
        assert_eq!(choose(vec![first, newer, first], preserves), Ok(newer));
        assert_eq!(choose(vec![newer, newer], preserves), Ok(newer));
    }

    #[test]
    fn rejects_forks_crossed_updates_and_insufficient_observers() {
        let first = (&[0, 1][..], 1);
        assert!(choose(vec![first, (&[0, 2], 1)], preserves)
            .unwrap_err()
            .starts_with("Observer conflict"));
        assert!(choose(vec![first, (&[0], 2)], preserves)
            .unwrap_err()
            .starts_with("Observer conflict"));
        assert!(choose(vec![first], preserves)
            .unwrap_err()
            .starts_with("Observer comparison unavailable"));
    }

    #[test]
    fn requires_distinct_observer_addresses_and_resolves_ca_paths() {
        let profile = Path::new("profile");
        assert!(parse(
            "127.0.0.1:7443|node3|ca.pem\n[::ffff:127.0.0.1]:7443|node3|ca.pem",
            profile
        )
        .is_err());
        let observers = parse(
            "# devnet\n127.0.0.1:7443|node3|ca.pem\n127.0.0.1:7444|node2|ca2.pem",
            profile,
        )
        .unwrap();
        assert_eq!(observers[1].ca, profile.join("ca2.pem"));
    }
}
