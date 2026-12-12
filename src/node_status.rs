use std::{env, fmt::Write, fs::File, io::Read, net::SocketAddr, path::PathBuf};

mod observers;

use creamchain_cli::{https_status, network::NetResponse, NetworkManifest};

const DEVNET_STATUS_ADDRESS: &str = "127.0.0.1:7443";
const DEVNET_TLS_NAME: &str = "node3";
const BLOCKS_PER_PAGE: usize = 10;
const MAX_MANIFEST_BYTES: u64 = 256 * 1024;

pub(crate) fn devnet_file(name: &str) -> Result<PathBuf, String> {
    let path = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or("LOCALAPPDATA is unavailable.")?
        .join("CReamWallet")
        .join(name);
    if !path.is_file() {
        return Err(format!(
            "Install the trusted devnet file at {}.",
            path.display()
        ));
    }
    Ok(path)
}

fn devnet_address() -> SocketAddr {
    DEVNET_STATUS_ADDRESS.parse().expect("valid devnet address")
}

pub fn read() -> Result<String, String> {
    let address = devnet_address();
    let response = https_status::fetch(address, DEVNET_TLS_NAME, &devnet_file("devnet-ca.pem")?)
        .map_err(|error| error.to_string())?;
    let NetResponse::Status {
        node_id,
        role,
        height,
        tip_hash,
        mempool,
        peers,
    } = response
    else {
        return Err("Unexpected HTTPS status response.".into());
    };
    Ok(format!(
        "Connected to: {DEVNET_TLS_NAME} ({address}) via HTTPS\nNode: {node_id}\nRole: {role}\nHeight: {height}\nTip hash: {tip_hash}\nMempool: {mempool}\nPeers: {peers}"
    ))
}

pub struct VerifiedBlocks(https_status::VerifiedChain);

impl VerifiedBlocks {
    #[cfg(windows)]
    pub fn verified_chain(&self) -> &https_status::VerifiedChain {
        &self.0
    }

    pub fn fetch(previous: Option<&Self>) -> Result<Self, String> {
        let path = devnet_file("devnet-manifest.json")?;
        let mut contents = String::new();
        File::open(&path)
            .and_then(|file| {
                file.take(MAX_MANIFEST_BYTES + 1)
                    .read_to_string(&mut contents)
            })
            .map_err(|error| format!("Cannot read {}: {error}", path.display()))?;
        if contents.len() as u64 > MAX_MANIFEST_BYTES {
            return Err("Trusted devnet manifest exceeds the size limit.".into());
        }
        let manifest = NetworkManifest::from_json(contents.trim_start_matches('\u{feff}'))
            .map_err(|error| format!("Invalid local devnet manifest: {error}"))?;
        let profile = path.parent().expect("devnet file has a profile directory");
        let chain = match observers::load(profile)? {
            Some(observers) => observers::fetch_matching(observers, &manifest)?,
            None => https_status::fetch_verified_chain(
                devnet_address(),
                DEVNET_TLS_NAME,
                &devnet_file("devnet-ca.pem")?,
                &manifest,
            )
            .map_err(|error| error.to_string())?,
        };
        if let Some(previous) = previous {
            chain.check_update_from(&previous.0)?;
        }
        chain.save_checkpoint(profile)?;
        Ok(Self(chain))
    }

    pub fn page(&self, start: usize) -> (String, Option<usize>) {
        let chain = self.0.chain();
        let manifest = self.0.manifest();
        let end = (start + BLOCKS_PER_PAGE).min(chain.blocks().len());
        let mut text = format!(
            "Verified against the local devnet manifest\nNetwork: {} / {}\nBlocks {start}-{} of height {}\n",
            manifest.network_id, manifest.chain_id, end - 1, chain.height()
        );
        for block in &chain.blocks()[start..end] {
            write!(
                text,
                "\nBlock {}\nHash: {}\nTransactions: {}\n",
                block.header.index,
                block.hash,
                block.transactions.len()
            )
            .expect("writing to String cannot fail");
        }
        (text, (end < chain.blocks().len()).then_some(end))
    }
}
