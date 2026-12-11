use std::{env, fmt::Write, net::SocketAddr, path::PathBuf};

use creamchain_cli::{https_status, network::NetResponse};

const DEVNET_STATUS_ADDRESS: &str = "127.0.0.1:7443";
const DEVNET_TLS_NAME: &str = "node3";
const BLOCKS_PER_PAGE: usize = 10;

#[derive(PartialEq, Eq)]
pub struct ChainSnapshot {
    manifest: creamchain_cli::NetworkManifest,
    revocations: creamchain_cli::RevocationList,
    height: u64,
    tip_hash: String,
}

pub struct BlockPage {
    pub snapshot: ChainSnapshot,
    pub text: String,
    pub next: Option<usize>,
}

fn devnet_ca() -> Result<PathBuf, String> {
    let root = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or("LOCALAPPDATA is unavailable.")?
        .join("CReamWallet")
        .join("devnet-ca.pem");
    if !root.is_file() {
        return Err(format!(
            "Install the public devnet CA certificate at {}.",
            root.display()
        ));
    }
    Ok(root)
}

fn devnet_address() -> SocketAddr {
    DEVNET_STATUS_ADDRESS.parse().expect("valid devnet address")
}

pub fn read() -> Result<String, String> {
    let address = devnet_address();
    let response = https_status::fetch(address, DEVNET_TLS_NAME, &devnet_ca()?)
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

pub fn read_blocks(start: usize) -> Result<BlockPage, String> {
    let response = https_status::fetch_blocks(
        devnet_address(),
        DEVNET_TLS_NAME,
        &devnet_ca()?,
        start,
        BLOCKS_PER_PAGE,
    )
    .map_err(|error| error.to_string())?;
    let NetResponse::Chain {
        manifest,
        revocations,
        chain_height,
        tip_hash,
        blocks,
        next_start,
        ..
    } = response
    else {
        return Err("Unexpected block page response.".into());
    };
    let end = start
        .checked_add(blocks.len())
        .ok_or("Invalid block page range.")?;
    if blocks.is_empty()
        || blocks.len() > BLOCKS_PER_PAGE
        || (end - 1) as u64 > chain_height
        || next_start != ((end as u64 <= chain_height).then_some(end))
        || blocks
            .iter()
            .enumerate()
            .any(|(offset, block)| block.header.index != (start + offset) as u64)
        || (next_start.is_none() && blocks.last().is_some_and(|block| block.hash != tip_hash))
    {
        return Err("Invalid block page or continuation cursor.".into());
    }

    let mut text = format!("Network: {} / {}\nBlocks {start}-{} of height {chain_height}\nReported by {DEVNET_TLS_NAME}\n", manifest.network_id, manifest.chain_id, end - 1);
    for block in blocks {
        write!(
            text,
            "\nBlock {}\nHash: {}\nTransactions: {}\n",
            block.header.index,
            block.hash,
            block.transactions.len()
        )
        .expect("writing to String cannot fail");
    }
    Ok(BlockPage {
        snapshot: ChainSnapshot {
            manifest,
            revocations,
            height: chain_height,
            tip_hash,
        },
        text,
        next: next_start,
    })
}
