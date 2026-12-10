# Contributing to PoE Crafter

Write all project documentation, release notes and repository templates in English. The app can still offer localized interfaces.

These guidelines follow [LocalExile's contribution policy](https://github.com/LocalExile/LocalExile/blob/main/CONTRIBUTING.md) and [PR title rules](https://github.com/LocalExile/LocalExile/blob/main/.github/scripts/check-pr.py).

## Before you start

1. Check open issues and pull requests. File one bug or feature per issue. Describe the behavior in the title, for example “Crafter loses the queue after a pause”. No prefix is required.
2. Comment to claim the issue. Let others know if you stop working on it.
3. Branch from the latest `main`. Target all PRs, including release fixes, at `main`. The `release` branch tracks the release snapshot.

## Pull requests

Use a single Conventional Commits title of up to 120 characters. The scope is optional. For a breaking change, insert `!` before the colon.

    fix(inventory): preserve the batch after pause
    feat(filters): add minimum roll thresholds
    docs: update the setup guide

Allowed types are `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore` and `revert`. Use lowercase ASCII letters, digits and `._/-` in scopes.

Link the issue with `Closes #123`. Batch small related changes with one commit per change. A reproducible bug or broken build can have its own PR. External contributors may have up to three open PRs including drafts. Respond to feedback and mark finished drafts ready for review.

Include checks and evidence. For UI changes, attach a screenshot. For crafting changes, describe the LocalExile scenario, actual result and relevant log excerpt with personal details removed. Mention anything you could not verify.

## Manual releases

On Windows, update the version in Cargo.toml, Cargo.lock and README. Prepare notes in `docs/releases/` and merge into `main`.

Double-click `release.cmd` at the repository root. Install Rust, rustfmt, Clippy and Windows build tools first. The script checks formatting, runs Clippy and tests, builds the executable and verifies the archive. It creates a versioned folder and ZIP on the desktop. Rebuilding the same version replaces the executable, README and ZIP. Local settings stay in the folder and out of the archive.

Normal builds skip visible window tests. Run `cargo test -- --ignored --test-threads=1` manually when temporary windows and selection overlays are acceptable.

Test the build in LocalExile. The script does not change Git branches or publish a release.

Fast-forward `release` to the verified commit and push it. In GitHub Releases, create a tag such as `v0.0.1` at that commit, paste the notes, attach the ZIP and publish manually.
