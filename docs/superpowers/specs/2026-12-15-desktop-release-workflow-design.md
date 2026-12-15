# Desktop Release Workflow — Design

**Date:** 2026-12-15

## Intent

Publish downloadable KuroBar desktop bundles for Linux and Windows from GitHub
Releases, so tagged versions produce installers instead of requiring a local
build.

## Goals

- Push a `v*` tag to build and publish Linux (`deb`, `AppImage`) and Windows
  (`NSIS`, `MSI`) bundles to a GitHub Release.
- Allow manual `workflow_dispatch` builds to validate packaging and download
  artifacts without publishing a release.
- Fail fast if the release tag does not match the app version in
  `src-tauri/tauri.conf.json`.
- Include SHA-256 checksums in the release.

## Non-goals

- Code signing or notarization (bundles remain unsigned for now).
- Auto-updater support.
- Version bumping or release-tag creation automation.
- RPM, pacman, or macOS bundles.

## Approaches

1. **Single matrix with `tauri-apps/tauri-action`** — concise, but each matrix
   job creates/uploads to the same release, adding race handling and less
   explicit control over which files ship.
2. **Split build and publish jobs** (chosen) — a Linux/Windows matrix uploads
   bundles as workflow artifacts; one tag-gated publish job downloads both,
   writes `SHA256SUMS.txt`, and creates the release via
   `softprops/action-gh-release@v2`. Matches the mobile repo's release style
   and only publishes after every platform build succeeds.
3. **Local release script** — rejected; does not provide reproducible CI
   builds for both operating systems.

## Design

- Add `.github/workflows/release.yml`: triggers on `v*` tag pushes and
  `workflow_dispatch`.
- Check out `kurobar-core` as `core` and `ghifarizuhir/kurobar-sync` as its
  sibling `kurobar-sync` so Cargo path dependencies resolve.
- Build matrix: `ubuntu-22.04` with `--bundles deb,appimage` and
  `windows-latest` with `--bundles nsis,msi`; reuse the Linux dependency list
  from `ci.yml`, Node 24, stable Rust, and Rust cache.
- Upload `core/src-tauri/target/release/bundle/**` outputs per platform.
- Publish job runs only for tag pushes (`refs/tags/v*`), needs `build`,
  generates `SHA256SUMS.txt`, and publishes a GitHub Release with generated
  release notes.
- Document usage in `docs/desktop-release.md` and update the release note in
  `docs/mobile-sync/release.md`.

## Known limitations

- Linux and Windows bundles are unsigned; users may see OS trust warnings.
- `kurobar-sync` is checked out at its default branch, matching existing CI.
