use std::{
    fmt::Write,
    fs::{File, OpenOptions},
    io::{Read, Write as _},
    net::SocketAddr,
    path::{Path, PathBuf},
};

use creamchain_cli::{crypto, https_status, Account, Blockchain, NetworkManifest, Transaction};
use serde::{Deserialize, Serialize};

use crate::{account::Seed, node_status};

const MAX_PENDING_BYTES: u64 = 8192;
const HISTORY_PAGE_SIZE: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub recipient: String,
    pub amount: u64,
    pub network: String,
    genesis: String,
}

impl Draft {
    pub fn new(
        manifest: &NetworkManifest,
        sender: &str,
        recipient: &str,
        amount: &str,
    ) -> Result<Self, String> {
        let recipient = recipient.trim();
        creamchain_cli::validate_account_address(recipient)?;
        if sender == recipient {
            return Err("Enter an address different from your own.".into());
        }
        let amount = amount
            .trim()
            .parse::<u64>()
            .ok()
            .filter(|amount| *amount > 0)
            .ok_or("Enter a positive whole amount in smallest units.")?;
        Ok(Self {
            recipient: recipient.into(),
            amount,
            network: format!("{} / {}", manifest.network_id, manifest.chain_id),
            genesis: manifest.genesis_hash.clone(),
        })
    }

    pub fn sign(
        &self,
        manifest: &NetworkManifest,
        account: Account,
        seed: &Seed,
    ) -> Result<Transaction, String> {
        if self.genesis != manifest.genesis_hash {
            return Err("The network changed. Review the transfer again.".into());
        }
        if self.amount > account.balance {
            return Err("Insufficient confirmed funds.".into());
        }
        let nonce = account
            .last_nonce
            .checked_add(1)
            .ok_or("The account nonce is exhausted.")?;
        let id = crypto::sha256_hex(&crypto::random_bytes_32().map_err(|error| error.to_string())?);
        let mut transaction = Transaction::new(id, "", &self.recipient, self.amount, nonce, "");
        transaction.sign_transfer(manifest, &ed25519_dalek::SigningKey::from_bytes(seed));
        transaction.verify_transfer_signature(manifest)?;
        Ok(transaction)
    }
}

pub fn history(chain: &Blockchain, address: &str, page: usize) -> (String, bool) {
    let mut text = String::new();
    let mut transfers = chain
        .blocks()
        .iter()
        .rev()
        .flat_map(|block| {
            block.transactions.iter().rev().filter_map(move |tx| {
                (tx.from == address || tx.to == address).then_some((block.header.index, tx))
            })
        })
        .skip(page.saturating_mul(HISTORY_PAGE_SIZE));
    for (height, tx) in transfers.by_ref().take(HISTORY_PAGE_SIZE) {
        let (direction, peer) = if tx.from == address {
            ("Sent to", &tx.to)
        } else {
            ("Received from", &tx.from)
        };
        let _ = writeln!(
            text,
            "Block {height} | {} | {direction} {peer}\n{}\n",
            tx.amount, tx.id
        );
    }
    if text.is_empty() {
        text.push_str("No confirmed transfers.");
    }
    (text, transfers.next().is_some())
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub enum Delivery {
    Unknown,
    Pending,
    Rejected,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct SavedTransfer {
    pub transaction: Transaction,
    pub delivery: Delivery,
}

impl SavedTransfer {
    pub fn record_response(&mut self, response: Delivery, retry: bool) {
        self.delivery = match (self.delivery, response) {
            (_, Delivery::Pending) => Delivery::Pending,
            (Delivery::Pending, _) => Delivery::Pending,
            (_, Delivery::Rejected) if !retry => Delivery::Rejected,
            (previous, _) => previous,
        };
    }

    pub fn resolution(&self, chain: &Blockchain, account: Account) -> Option<&'static str> {
        if self.transaction.nonce > account.last_nonce {
            return None;
        }
        if chain
            .blocks()
            .iter()
            .any(|block| block.transactions.contains(&self.transaction))
        {
            Some("Transfer included in a verified block.")
        } else {
            Some("Another confirmed transfer consumed this nonce.")
        }
    }
}

pub struct Outbox {
    path: PathBuf,
    _lock: File,
}

impl Outbox {
    pub fn open(profile: &Path, manifest: &NetworkManifest, address: &str) -> Result<Self, String> {
        let folder = profile.join("transfers");
        std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
        let name = crypto::sha256_hex(format!("{}:{address}", manifest.genesis_hash).as_bytes());
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(folder.join(format!("{name}.lock")))
            .map_err(|error| error.to_string())?;
        lock.try_lock()
            .map_err(|_| "The transfer journal is in use. Try again shortly.")?;
        Ok(Self {
            path: folder.join(format!("{name}.json")),
            _lock: lock,
        })
    }

    pub fn load(
        &self,
        manifest: &NetworkManifest,
        address: &str,
    ) -> Result<Option<SavedTransfer>, String> {
        let file = match File::open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.to_string()),
        };
        let mut bytes = Vec::new();
        file.take(MAX_PENDING_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
        if bytes.len() as u64 > MAX_PENDING_BYTES {
            return Err("The transfer journal exceeds its size limit.".into());
        }
        let saved: SavedTransfer =
            serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
        if saved.transaction.from != address {
            return Err("The saved transfer belongs to a different account.".into());
        }
        saved.transaction.verify_transfer_signature(manifest)?;
        Ok(Some(saved))
    }

    pub fn clear(&self) -> Result<(), String> {
        match std::fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error.to_string()),
        }
    }

    pub fn save(&self, saved: &SavedTransfer) -> Result<(), String> {
        let bytes = serde_json::to_vec(saved).map_err(|error| error.to_string())?;
        let mut file =
            tempfile::NamedTempFile::new_in(self.path.parent().expect("journal directory"))
                .map_err(|error| error.to_string())?;
        file.write_all(&bytes)
            .and_then(|()| file.as_file().sync_all())
            .map_err(|error| error.to_string())?;
        file.persist(&self.path)
            .map_err(|error| error.error.to_string())?;
        Ok(())
    }
}

pub struct Validator {
    address: SocketAddr,
    name: String,
    ca: PathBuf,
}

impl Validator {
    pub fn load() -> Result<Self, String> {
        let path = node_status::devnet_file("devnet-validator.txt")?;
        let mut text = String::new();
        File::open(&path)
            .and_then(|file| file.take(8193).read_to_string(&mut text))
            .map_err(|error| error.to_string())?;
        if text.len() > 8192 {
            return Err("Validator configuration exceeds its size limit.".into());
        }
        let mut lines = text
            .trim_start_matches('\u{feff}')
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'));
        let mut fields = lines
            .next()
            .ok_or("Configure the transfer validator in devnet-validator.txt.")?
            .split('|')
            .map(str::trim);
        let address: SocketAddr = fields
            .next()
            .unwrap_or_default()
            .parse()
            .map_err(|_| "Invalid validator socket address.")?;
        let name = fields
            .next()
            .filter(|name| !name.is_empty())
            .ok_or("Missing validator TLS name.")?;
        let ca = fields
            .next()
            .filter(|path| !path.is_empty())
            .ok_or("Missing validator TLS CA path.")?;
        if address.port() == 0 || fields.next().is_some() || lines.next().is_some() {
            return Err("Expected one validator in address|TLS name|CA path format.".into());
        }
        Ok(Self {
            address,
            name: name.into(),
            ca: path.parent().expect("profile directory").join(ca),
        })
    }

    pub fn submit(&self, transaction: &Transaction) -> Delivery {
        match https_status::submit_transfer(self.address, &self.name, &self.ca, transaction) {
            Ok(
                https_status::TransferSubmission::Accepted
                | https_status::TransferSubmission::AlreadyPending,
            ) => Delivery::Pending,
            Ok(https_status::TransferSubmission::Rejected) => Delivery::Rejected,
            Err(_) => Delivery::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creamchain_cli::{commands, storage, Allocation, NodeRole};
    use ed25519_dalek::SigningKey;
    use zeroize::Zeroizing;

    fn address(seed: &[u8; 32]) -> String {
        crypto::verifying_key_to_hex(&SigningKey::from_bytes(seed).verifying_key())
    }

    fn init_validator(folder: &Path, sender: &str) -> PathBuf {
        let allocations = folder.join("allocations.json");
        std::fs::write(
            &allocations,
            serde_json::to_vec(&[Allocation {
                account: sender.into(),
                amount: 100,
            }])
            .unwrap(),
        )
        .unwrap();
        let data = folder.join("validator");
        commands::cmd_init_with_allocations(
            &data,
            commands::InitArgs {
                trusted_ca_id: "ca".into(),
                trusted_ca_public_key: None,
                trusted_ca_public_key_file: None,
                node_certificate_file: None,
                revocation_list_file: None,
                provision_local_ca: true,
                node_id: "validator".into(),
                role: NodeRole::AuthorizedValidator,
                cert_serial: "1".into(),
                cert_not_before: 0,
                cert_not_after: u64::MAX,
                timestamp: 100,
                network_id: "wallet-test".into(),
                chain_id: "transfers".into(),
            },
            Some(&allocations),
        )
        .unwrap();
        data
    }

    #[test]
    fn signed_transfer_survives_reopen_and_resolves_against_verified_account_history() {
        let folder = tempfile::tempdir().unwrap();
        let seed = Zeroizing::new([1; 32]);
        let sender = address(&seed);
        let recipient = address(&[2; 32]);
        let data = init_validator(folder.path(), &sender);
        let initial = storage::load_state(&data).unwrap();
        let manifest = &initial.manifest;
        let chain = initial.blockchain().unwrap();
        let account = chain.account(&sender).unwrap();
        assert_eq!(chain.account(&recipient), Some(Account::default()));
        assert!(Draft::new(manifest, &sender, &sender, "25").is_err());
        assert!(Draft::new(manifest, &sender, &recipient, "0").is_err());
        let too_much = Draft::new(manifest, &sender, &recipient, "101").unwrap();
        assert!(too_much.sign(manifest, account, &seed).is_err());
        let draft = Draft::new(manifest, &sender, &recipient, "25").unwrap();
        let transaction = draft.sign(manifest, account, &seed).unwrap();
        assert_eq!(transaction.nonce, 1);
        let outbox = Outbox::open(folder.path(), manifest, &sender).unwrap();
        outbox
            .save(&SavedTransfer {
                transaction: transaction.clone(),
                delivery: Delivery::Unknown,
            })
            .unwrap();
        assert!(Outbox::open(folder.path(), manifest, &sender).is_err());
        drop(outbox);

        let outbox = Outbox::open(folder.path(), manifest, &sender).unwrap();
        let mut saved = outbox.load(manifest, &sender).unwrap().unwrap();
        assert_eq!(saved.transaction, transaction);
        assert_eq!(saved.resolution(&chain, account), None);
        saved.record_response(Delivery::Rejected, true);
        assert_eq!(saved.delivery, Delivery::Unknown);
        saved.record_response(Delivery::Pending, true);
        saved.record_response(Delivery::Unknown, true);
        outbox.save(&saved).unwrap();
        assert_eq!(
            outbox.load(manifest, &sender).unwrap().unwrap().delivery,
            Delivery::Pending
        );
        assert!(outbox.load(manifest, &recipient).is_err());

        let Transaction {
            id,
            from,
            to,
            amount,
            nonce,
            signature,
        } = transaction;
        commands::cmd_submit_tx(
            &data,
            commands::SubmitTxArgs {
                id,
                from,
                to,
                amount,
                nonce,
                signature,
                broadcast: None,
            },
        )
        .unwrap();
        commands::cmd_propose_block(&data, 150, 0, false, None).unwrap();
        let chain = storage::load_state(&data).unwrap().blockchain().unwrap();
        let account = chain.account(&sender).unwrap();
        assert_eq!(
            account,
            Account {
                balance: 75,
                last_nonce: 1
            }
        );
        assert_eq!(chain.account(&recipient).unwrap().balance, 25);
        assert_eq!(
            saved.resolution(&chain, account),
            Some("Transfer included in a verified block.")
        );
        let (sent, more) = history(&chain, &sender, 0);
        assert!(sent.contains(&format!("Sent to {recipient}")));
        assert!(!more);
        assert!(history(&chain, &recipient, 0)
            .0
            .contains(&format!("Received from {sender}")));
        saved.transaction.id = "different".into();
        assert_eq!(
            saved.resolution(&chain, account),
            Some("Another confirmed transfer consumed this nonce.")
        );
    }
}
