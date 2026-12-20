# Security policy

## Supported versions

Security fixes are currently provided for the latest `dev` and the latest published release line. Check the repository releases and branches before reporting a vulnerable version.

## Reporting a vulnerability

Do not open a public issue for an undisclosed vulnerability. Send a private report through this repository's GitHub Security Advisories page:

https://github.com/CReamChain/CReamWallet/security/advisories/new

If private reporting is unavailable, contact the repository maintainers through a trusted private channel and include only the minimum necessary details. Do not send private keys, credentials, backup passwords, account backups, or secret provisioning material.

Please include:

- affected commit, release, or branch;
- Windows version and deployment context;
- minimal reproduction or a precise description of the attack;
- impact and whether the issue affects confidentiality, integrity, or availability;
- any proposed mitigation.

Please allow maintainers time to reproduce, develop a fix, and coordinate disclosure. Do not test against infrastructure that you do not own or have permission to assess.

## Scope notes

CReamWallet currently targets Windows and depends on CReamChainCLI for protocol and account operations. Reports should distinguish a Wallet-specific defect from a documented MVP limitation or an issue in the separately maintained CLI.
