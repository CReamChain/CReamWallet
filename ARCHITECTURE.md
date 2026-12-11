# CReamWallet - initial architecture

Status: agreed direction for the initial scaffold.

## Product boundary

CReamWallet is a desktop UI for CReamChain. It is not a second blockchain node and does not replace CReamChainCLI validation. The wallet must communicate with an explicitly selected node through a narrow client API.

## UI stack

- Slint for the desktop UI;
- Rust application layer;
- platform targets and packaging are deferred until the first UI prototype;
- no Tauri, web frontend or embedded browser in this scope.

The first milestone is a read-only network and node status screen. Transaction signing and account actions must not be added implicitly to the first prototype.

## Integration boundary

The wallet application layer will eventually provide separate clients for:

1. node status and network information;
2. read-only chain and transaction status;
3. user account operations after account-state rules are implemented;
4. signing operations using user-owned keys only.

The wallet must not:

- embed or generate a validator certificate;
- access `node.key`, `ca.key` or transport private keys;
- treat a node's CA authorization as a user's account authorization;
- bypass manifest, TLS, signature or chain validation performed by CReamChainCLI.

The exact API transport and authentication model are deferred. Until they are defined, the scaffold must not invent a wire protocol or copy private keys into the repository.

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
2. Define a typed read-only node client after the CReamChainCLI API boundary is agreed.
3. Add UI tests for state rendering and error states.
4. Add account and signing features only through separate reviewed tasks.
