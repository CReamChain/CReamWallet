use std::{env, net::SocketAddr, path::PathBuf};

use creamchain_cli::{https_status, network::NetResponse};

const DEVNET_STATUS_ADDRESS: &str = "127.0.0.1:7443";
const DEVNET_TLS_NAME: &str = "node3";

pub fn read() -> Result<String, String> {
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
    let address: SocketAddr = DEVNET_STATUS_ADDRESS.parse().expect("valid devnet address");
    let response =
        https_status::fetch(address, DEVNET_TLS_NAME, &root).map_err(|error| error.to_string())?;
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
