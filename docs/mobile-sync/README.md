# KuroBar Mobile Sync

Dokumen perjalanan mobile + relay.

- [analysis.md](analysis.md) — analisis arsitektur, protokol, keamanan, dan
  roadmap 9 iterasi.
- [iteration-0-report.md](iteration-0-report.md) — hasil spike: relay echo,
  APK Android, SQLite, notifikasi lokal, pairing manual, dan relay echo mobile.
- [iteration-1-report.md](iteration-1-report.md) — local-first data model:
  `kurobar-store`, UUID/HLC, outbox transaksional, migrasi, dua instance desktop.
- [iteration-2-report.md](iteration-2-report.md) — relay v1: Postgres, Ed25519,
  pairing, op log, WebSocket, CLI dua device, offline/restart.
- [iteration-3-report.md](iteration-3-report.md) — desktop sync runtime:
  outbox pump, apply HLC, Devices & Sync UI, draft pairing/join, `sync-smoke`.
- [iteration-4-report.md](iteration-4-report.md) — shared `kurobar-sync`,
  mobile shell, local store, notification scheduling, APK runtime tests.
- [iteration-5-report.md](iteration-5-report.md) — shared `kurobar-client`,
  mobile pairing via link + SAS, encrypted sync, devices/revoke, synced
  notifications, desktop ↔ phone e2e.
- [iteration-6-report.md](iteration-6-report.md) — encrypted presence, live
  notch card, remote media/volume, harness and real-desktop e2e.
- [iteration-7a-report.md](iteration-7a-report.md) — epoch key rotation,
  pairing after rotation, revoke cleanup, rate limits, recovery.
- [iteration-7b-report.md](iteration-7b-report.md) — OS keyring/Android Keystore,
  WorkManager background sync, Android 13+ permission, recovery UI.
- [iteration-8-report.md](iteration-8-report.md) — signed APK, CI/release
  workflows, local crash reporting, onboarding, distribution.
- [release.md](release.md) — Android signing, CI/release workflows, distribution
  checklist, and production relay TLS.
- [evidence/](evidence/) — screenshot dan log verifikasi.

Repo implementasi:

- `kurobar-relay` — relay axum + crate protocol + dokumentasi v1.
- `kurobar-mobile` — aplikasi Tauri v2 Android (shell + pairing + sync + live notch).
- `kurobar-core` — desktop Tauri + sync runtime + Devices & Sync UI.
- `kurobar-sync` — shared `kurobar-protocol`, `kurobar-store`, `kurobar-client`.
