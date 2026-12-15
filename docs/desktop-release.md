# Desktop Release

Desktop bundles are built and published by `.github/workflows/release.yml`.

## Triggers

- **Tag push (`v*`)**: builds Linux and Windows bundles, then publishes a GitHub
  Release with generated release notes, `SHA256SUMS.txt`, and its GPG
  signature `SHA256SUMS.txt.asc`.
- **Manual (`workflow_dispatch`)**: builds and uploads the bundles as workflow
  artifacts for validation without publishing a release.

The tag must match the version in `src-tauri/tauri.conf.json` (for example,
`v0.1.2` for version `0.1.2`).

## Bundles

| Platform | Runner | Bundles |
|---|---|---|
| Linux | `ubuntu-22.04` | `.deb`, `.AppImage` |
| Windows | `windows-latest` | NSIS `.exe`, `.msi` |

Shared sync crates are checked out from `ghifarizuhir/kurobar-sync` as a
sibling directory because `src-tauri` references them via `../../kurobar-sync`.

## Publishing

```bash
git tag v0.1.2
git push origin v0.1.2
```

Then watch the **Release** workflow in GitHub Actions.

## Signing and verification

Linux releases use a dedicated KuroBar release GPG key:

- Public key: [`assets/keys/kurobar-release-signing-key.asc`](../assets/keys/kurobar-release-signing-key.asc)
- Fingerprint: `DE25334607A5E76ADAC77443EC38958BDFBF49E1`
- Key expires: 2029-12-14

The key private material is stored only in the repository's GitHub Actions
secrets (`GPG_PRIVATE_KEY`, `GPG_PASSPHRASE`). The Linux build embeds a GPG
signature in the `.AppImage` and the publish job signs `SHA256SUMS.txt`
detached (`SHA256SUMS.txt.asc`).

Verify a release:

```bash
gpg --import kurobar-release-signing-key.asc
gpg --verify SHA256SUMS.txt.asc SHA256SUMS.txt
sha256sum -c SHA256SUMS.txt --ignore-missing
./kurobar_0.1.2_amd64.AppImage --appimage-signature
```

The embedded AppImage signature is not automatically validated by the OS;
users must verify it manually. Windows bundles are still unsigned.
