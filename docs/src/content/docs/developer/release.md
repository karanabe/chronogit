---
title: Release the workspace crates
description: Validate a revision, publish dependencies in order and verify a native archive.
updatedAt: 2026-12-26
tags: [release, packaging, checklist]
sidebar:
  order: 3
---

## Decide what to publish

- **ChronoGit only** — if the required `chronogit-core` and `vim-navigation` releases are already on crates.io, skip the library publication step.
- **Library changes** — choose a new library version and update ChronoGit’s dependency requirement to the first release containing the APIs it needs. Keep the relative `path` for workspace builds.

A local build uses the path dependency. The packaged application resolves the version from crates.io. This is why the application packaging check must run after the library is available.

Before publishing, tagging or producing public artifacts, confirm publish access for each affected crate, unused versions, consistent manifests, lockfile, changelog and planned tags. Complete the [manual terminal checks](/developer/terminal-smoke/) on Linux and macOS. Stop if a required check is incomplete.

## Verify the local revision

Use a clean checkout of the release revision with Rust 1.88 or newer, Cargo Audit and the docs toolchain. Run from the workspace root.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --tests --benches -- -D warnings
cargo test --workspace --all-features
cargo build --workspace --release --locked
cargo install --path . --locked
cargo audit
cargo tree --duplicates
pnpm --dir docs install --frozen-lockfile
pnpm --dir docs test
pnpm --dir docs build
```

Before publishing the documentation, check that `docs/dist/robots.txt` points to `https://chronogit.foundation2.dev/sitemap-index.xml`. Open the sitemap files listed in the index and verify that they link the English and Japanese pages.

Review the generated documentation, dependency findings and exact diff. Record maintenance warnings separately from vulnerabilities and check upgrade paths. Check each package list for private paths, credentials, unrelated files or internal notes before publishing.

## Publish in dependency order

:::caution[Publishing is irreversible]
Only an authorized maintainer should run a publication command. Check the crates.io account, crate name, version, file list and dry run on the same revision first. A published version cannot be reused.
:::

### chronogit-core, if changed

Verify the standalone package with `cargo package -p chronogit-core --locked`.
For application release checks, wait until the required Core version is on
crates.io and omit the local patch used by CI.

### vim-navigation, if changed

```sh
cargo package -p vim-navigation --list
cargo package -p vim-navigation --locked
cargo publish -p vim-navigation --dry-run --locked
```

Expect library sources, compatibility and oracle tests, benchmarks, README, compatibility contract, licenses and Cargo metadata. After the library checks pass, publish with `cargo publish -p vim-navigation --locked`. Wait for crates.io to resolve the new version.

### Application

```sh
cargo package -p chronogit --list
cargo package -p chronogit --locked
cargo publish -p chronogit --dry-run --locked
```

Expect application and test sources, configuration samples, README, changelog, licenses and Cargo metadata. Exclude the docs site, workflows, agent integrations and contributor files. A dependency resolution failure blocks publication even when local tests pass.

Once the application checks pass, publish with `cargo publish -p chronogit --locked`.

## Build and verify a native archive

Build on the target OS with the default Cargo target directory. The example uses `x86_64-unknown-linux-gnu`. On macOS set `release_target` to `aarch64-apple-darwin` or `x86_64-apple-darwin` as appropriate. Check the version and use a directory free of previous archives with the same name.

```sh
cargo build -p chronogit --release --locked
release_version=$(target/release/chronogit --version | cut -d ' ' -f 2)
release_target=x86_64-unknown-linux-gnu
release_name="chronogit-${release_version}-${release_target}"
release_stage=$(mktemp -d)

mkdir -p "${release_stage}/${release_name}"
cp target/release/chronogit "${release_stage}/${release_name}/chronogit"
cp README.md CHANGELOG.md LICENSE-APACHE LICENSE-MIT \
  "${release_stage}/${release_name}/"
tar -C "${release_stage}" -czf "${release_name}.tar.gz" "${release_name}"
```

In the same shell, list the archive. It should contain only the executable, README, changelog and both licenses.

```sh
tar -tzf "${release_name}.tar.gz"
```

Create and verify the checksum on **Linux** with these commands.

```sh
sha256sum "${release_name}.tar.gz" > "${release_name}.tar.gz.sha256"
sha256sum -c "${release_name}.tar.gz.sha256"
```

On **macOS**, use these commands instead.

```sh
shasum -a 256 "${release_name}.tar.gz" > "${release_name}.tar.gz.sha256"
shasum -a 256 -c "${release_name}.tar.gz.sha256"
```

After verifying the archive, remove only the temporary directory created in `release_stage`. Tagging and uploading are separate operations.
