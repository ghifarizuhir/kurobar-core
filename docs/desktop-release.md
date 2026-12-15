# Desktop Release

Desktop bundles are built and published by `.github/workflows/release.yml`.

## Triggers

- **Tag push (`v*`)**: builds Linux and Windows bundles, then publishes a GitHub
  Release with generated release notes and `SHA256SUMS.txt`.
- **Manual (`workflow_dispatch`)**: builds and uploads the bundles as workflow
  artifacts for validation without publishing a release.

The tag must match the version in `src-tauri/tauri.conf.json` (for example,
`v0.1.0` for version `0.1.0`).

## Bundles

| Platform | Runner | Bundles |
|---|---|---|
| Linux | `ubuntu-22.04` | `.deb`, `.AppImage` |
| Windows | `windows-latest` | NSIS `.exe`, `.msi` |

Shared sync crates are checked out from `ghifarizuhir/kurobar-sync` as a
sibling directory because `src-tauri` references them via `../../kurobar-sync`.

## Publishing

```bash
git tag v0.1.0
git push origin v0.1.0
```

Then watch the **Release** workflow in GitHub Actions. Bundles are unsigned for
now; Linux and Windows may show trust warnings on install.
