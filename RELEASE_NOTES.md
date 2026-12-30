# AppWatch v0.2.0

The trust-and-feel release: GitLab/Gitee update sources, WinUI3-style interaction sounds, and a deep security & hardening wave — every download is now integrity-verified, install directories are boundary-checked, and the app protects its own data and your winget installation.

## New

- **GitLab & Gitee update sources** — tracked apps from these origins now check against their real APIs instead of failing through GitHub.
- **WinUI3-style interaction sounds** — the actual `ElementSoundPlayer` assets from `%SystemRoot%\Media`: Invoke on buttons/shortcuts/palette actions, Show/Hide on dialogs. Toggle in Settings → "Sound effects".
- **Strict download verification** (Settings → Updates) — refuse updates whose release has no verifiable SHA-256 checksum; auto-apply always requires verification.
- **VirusTotal reputation check** (optional, Settings → Updates) — hash lookup before applying, the file is never uploaded; blocks on a multi-engine malicious consensus.

## Security & integrity

- Companion `.sha256` / release-body checksum resolution for every download.
- Authenticode gating extended to portable payloads and built-in updaters.
- Pre-download disk-space preflight — fail fast instead of dying mid-download.
- Install-directory boundary validation — updates can never touch Windows/Program Files roots or AppWatch's own data; `%LOCALAPPDATA%`/`%APPS%` path macros expand safely.
- HTTPS-only downloads with a redirect policy; loopback-only http for local mirrors.
- GitHub PAT is decrypted (DPAPI) before use — previously the ciphertext went out as the Bearer token (401 on authenticated calls); legacy plaintext migrates on save.
- winget's own engine (App Installer) is never upgraded through winget; every winget upgrade is version-verified afterwards — "success" without a version move is reported as *not applied*.
- Per-app update gate (background auto-apply can't race a manual click) and a real health check with automatic rollback.
- PATH registration rewritten — a failed read aborts instead of clobbering the user PATH; config writes are atomic and off the UI thread.

## Fixed

- Sidebar status footer removed (it read as technical noise) — results now surface as toasts, with correct Russian/English pluralization ("1 ошибка / 2 ошибки / 5 ошибок").
- Add/Edit dialog: body padding (was flush against the panel edges), duplicate labels removed, category/kind selects paired into one row.
- WinGet table: row actions no longer overflow the page; the App Installer upgrade loop is gone.
- Settings rows: long hints wrap instead of pushing controls off-screen.
- Startup double sound eliminated — toasts are silent; one explicit notification sound remains.
- Catalog is discovery-only; About is informational (self-update lives solely in Settings).

## Performance

- Config saves run on a latest-wins writer thread — the UI thread no longer blocks on disk.
- Icon extraction moved off the UI thread; the icon cache is no longer cleared per app.
- Stable keys for dynamic lists — no re-layout thrash.

## Cleanup

- ~1500 lines of dead code removed (duplicate scanners, an unused notification service, dead handlers); nine ported-but-unwired domain modules wired in.

**Full Changelog**: https://github.com/skllfi2/AppWatch-Rust/compare/v0.1.0...v0.2.0
