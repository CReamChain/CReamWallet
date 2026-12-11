# CReamWallet - initial architecture

Status: agreed direction for the initial scaffold.

## Product boundary

CReamWallet is the Slint desktop interface for the CReamChain node and its account functionality. The Wallet executable includes the same Rust library used by the standalone CReamChainCLI binary. Wallet connects to running nodes over the network using the shared CReamChainCLI transport.

## UI stack

- Slint for the desktop UI;
- Rust application layer;
- platform targets and packaging are deferred until the first UI prototype;
- no Tauri, web frontend or embedded browser in this scope.

The first milestone is a read-only network and node status screen. Transaction signing and account actions must not be added implicitly to the first prototype.

## Integration boundary

The wallet application layer will expose these operations through the shared core:

1. node status and network information;
2. read-only chain and transaction status;
3. user account operations after account-state rules are implemented;
4. signing operations using user-owned keys only.

The wallet must not:

- embed or generate a validator certificate;
- access validator signing keys, CA signing keys or another node's TLS private key;
- treat a node's CA authorization as a user's account authorization;
- bypass manifest, TLS, signature or chain validation performed by CReamChainCLI.

Cargo builds the shared Rust library from the CReamChainCLI Git revision pinned in `Cargo.toml` and resolved in `Cargo.lock`. The first screen sends `GET /v1/status` on a background thread over TLS 1.3 to the Docker observer on `127.0.0.1:7443`. Wallet verifies the server certificate and its `node3` name using the devnet public CA certificate. The HTTP listener accepts clients without a certificate. The separate node-to-node listener uses mTLS. The status screen displays the observer's report. The block view follows `next_start` and downloads one bounded snapshot. It pins the expected network, genesis and validator CA to the separately provisioned local `devnet-manifest.json`, checks signed revocations and validates the complete chain using the shared core. The snapshot must keep the same manifest, revocations and tip across pages. The UI displays only verified blocks and paginates them locally until refresh. Refresh requires the same manifest, a chain that preserves the previous verified hash prefix, and a successor revocation list. Wallet retains the verified snapshot in memory across screen changes and keeps it visible if refresh fails. A local checkpoint binds the manifest to the last accepted height, tip hash and signed revocations. Wallet checks and atomically advances it under a process lock before displaying a new snapshot. The checkpoint protects against rollback by the observer across restarts while the local profile remains intact. Snapshot verification establishes validity under the supplied signed revocations. Independent freshness checks and endpoint discovery remain later milestones.

## Key management boundary

User account keys are separate from validator and transport keys. Before implementing signing, define:

- account identifier and derivation format;
- key generation and backup/recovery flow;
- encrypted at-rest storage and unlock lifecycle;
- signing confirmation and transaction display;
- behavior on key loss, compromise and rotation;
- platform-specific secure storage.

These decisions must be documented in CryptoBrief before implementation.

## Initial milestones

1. Create a minimal Slint application shell.
2. Read node status from the Docker devnet through the embedded CReamChainCLI transport.
3. Add UI tests for state rendering and error states.
4. Add account and signing features only through separate reviewed tasks.
