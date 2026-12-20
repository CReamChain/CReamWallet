# Release workflow

This document describes the CReamWallet release and maintenance workflow.

## Branches

- `master` - stable published line.
- `dev` - integration line for the next release.
- `release/0.1.1` - Wallet 0.1.1 stabilization line.
- `fix/0.1.1-<short-name>` - maintenance fixes for the 0.1.1 release.
- Task branches start from the current local `dev` and are merged through Pull Requests.

## Preparing a release

1. Confirm that `dev` contains the agreed scope and that the working tree is clean.
2. Create `release/<version>` from `dev` and record the branch creation date in `CHANGELOG.md`.
3. Complete release notes, dependency pins, installer prerequisites, and CI checks on the release branch.
4. Open a PR from `release/<version>` to `master`; wait for CI, review, and user-confirmed merge.
5. Create a GPG-signed annotated `v<version>` tag on the merge commit in `master`, then publish the GitHub Release.
6. The user opens a separate PR from `master` to `dev` to retain the published version in the integration line.
7. Keep `release/<version>` until the user explicitly decides to delete it.

## Maintenance fixes

For a bug found after release:

1. Create `fix/<version>-<short-name>` from `release/<version>`.
2. Add or update a regression test and run the required checks.
3. Open a PR to `release/<version>`.
4. Port the fix to `dev` through a separate PR when applicable.

Do not rewrite release history. All release commits and tags must be GPG-signed according to the workspace policy.
