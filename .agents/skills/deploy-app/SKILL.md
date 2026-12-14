---
name: deploy-app
description: "Build, package, tag, generate latest.json/SHA256SUMS.txt, and publish a self-hosted Zalo Rust release to GitHub Releases without GitHub Actions. Use when user says /deploy-app, release app, phat hanh app, day release len github."
argument-hint: "[patch|minor|major|vX.Y.Z]"
user-invocable: true
---

# Deploy App — Self-Hosted GitHub Release (Zalo Rust)

## Purpose
Automate end-to-end self-hosted release publishing for **Zalo Rust** (`khuongnv/zalo-rust`): version bump → verification gate → local release build & archive → `latest.json` + `SHA256SUMS.txt` generation → git commit & `v*` tag → GitHub Release upload via `gh`.

## Mandatory Rules
- **No GitHub Actions:** never rely on or re-create `.github/workflows/release.yml`. All builds, checksums, and release uploads run locally (`self-hosted`).
- **Zero confirmation after invocation:** invoking `/deploy-app` authorizes building, tagging, and publishing (unless a check/gate fails, `gh` is unauthenticated, or `git status` contains uncommitted unrelated secrets).
- **No secrets in repo or logs:** never commit `UPDATER_SIGNING_KEY`, tokens, cookies, `.env`, or `.db` files. Read optional signing env vars (`ZALUX_UPDATER_PUBKEY`, `UPDATER_SIGNING_KEY`) from environment only.
- **Stop running app on Windows before building:** terminate any running `zalo-rust.exe` first so `target\release\zalo-rust.exe` is not file-locked during compilation.

## Procedure

### 1. Determine Target Version & Release Notes
1. Read current `version` in `Cargo.toml` and check existing tags (`git tag -l --sort=-v:refname`) and recent commits since the latest tag (`git log <latest_tag>..HEAD --oneline`).
2. Resolve `<X.Y.Z>`:
   - If the user passed an explicit version (`v1.2.0` or `1.2.0`), use `X.Y.Z`.
   - If `patch` / `minor` / `major` is given (or omitted while `HEAD` already has changes after the latest tag), bump SemVer from `Cargo.toml` (`patch` by default when commits exist since the latest tag; if `Cargo.toml` was already bumped and no `v<current>` release exists yet, keep `<current>`).
3. Update `version = "<X.Y.Z>"` in `Cargo.toml` (only if bumped) and draft concise Vietnamese release notes from real commits / `docs/processes/`.

### 2. Pre-Release Verification Gate
Run the repository verification gate (`.agents/rules/verification.md`) outside the sandbox on Windows MSVC (`vcvars64.bat` + `C:\Program Files\CMake\bin` + `C:\Strawberry\perl\bin` + `%LOCALAPPDATA%\bin\NASM`) or natively on Linux/macOS:
```powershell
python -m py_compile scripts/generate-latest-json.py
cargo check --offline
cargo test --offline -p zalo-app
cargo test --offline -p zalo-core
cargo test --offline -p zalo-media
cargo test --offline --bin zalo-rust -- --test-threads=1
cargo clippy --offline --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future
```
- Stop immediately if any compilation error, clippy error, or updater/core/app test failure occurs (note: on Windows, `system::appicon::tests::data_dir_respects_xdg_and_home` is a known POSIX-path test expectation if un-gated).

### 3. Build, Package & Generate Manifest (`dist/release-assets/`)
- **Windows:**
  ```powershell
  powershell -ExecutionPolicy Bypass -File scripts/publish-release.ps1 -Version <X.Y.Z> -Notes "<release_notes>"
  ```
  Produces in `dist/release-assets/`:
  - `zalo-rust-windows-x64.zip` (with `zalo-rust.exe`, `zalo-rust.ico`, `zalo-rust.png`, and local `bin/ffmpeg.exe` + `bin/ffprobe.exe` if installed)
  - `ZaloRust-Setup-x64.exe` *(if Inno Setup 6 is installed)*
  - `latest.json` (generated with `--repo khuongnv/zalo-rust`)
  - `SHA256SUMS.txt`
- **Linux / macOS (when building additional OS artifacts):**
  - Build native artifact (`./scripts/package-linux.sh appimage` or macOS `ZaloRust-macos-<arch>.app.tar.gz` + `.dmg`), copy into `dist/release-assets/`, then regenerate `latest.json` & `SHA256SUMS.txt`:
    ```bash
    python3 scripts/generate-latest-json.py --version <X.Y.Z> --repo khuongnv/zalo-rust --assets-dir dist/release-assets --notes "<release_notes>"
    ```
- Read `dist/release-assets/latest.json` and `dist/release-assets/SHA256SUMS.txt` to verify valid `version`, `https://github.com/khuongnv/zalo-rust/releases/download/v<X.Y.Z>/...` URLs, sizes, and 64-char hex SHA-256 digests.

### 4. Execution Log, Commit, Tag & Push
1. Write `docs/processes/PROCESS_YYYYMMDD_XX_BACKEND.md` (next `XX` in `docs/processes/`) with release tag, asset list, file sizes, SHA-256 checksums, and observed verification results.
2. Check `git status` (verify `dist/` is ignored and no secrets exist), commit on `main` (never `--force` push):
   ```powershell
   git add -A
   git commit -m "chore(release): phát hành Zalo Rust v<X.Y.Z>" -m "<tóm tắt thay đổi>"
   git tag -a v<X.Y.Z> -m "Zalo Rust v<X.Y.Z> (self-hosted release)"
   git push origin main --tags
   ```

### 5. Publish to GitHub Releases (`khuongnv/zalo-rust`)
1. Verify `gh auth status` (`khuongnv`). If not logged in, stop and ask the user to run `gh auth login`.
2. Create or update the release (`BypassSandbox: true` for network):
   - New release:
     ```powershell
     gh release create v<X.Y.Z> dist/release-assets/* --repo khuongnv/zalo-rust --title "Zalo Rust v<X.Y.Z>" --notes "<release_notes>"
     ```
   - Adding/updating assets on an existing release:
     ```powershell
     gh release upload v<X.Y.Z> dist/release-assets/* --repo khuongnv/zalo-rust --clobber
     ```
3. Verify the live release via:
   ```powershell
   gh release view v<X.Y.Z> --repo khuongnv/zalo-rust --json tagName,url,assets
   ```

### 6. Final Report
Present a concise summary table containing:
- Tag & GitHub Release URL (`https://github.com/khuongnv/zalo-rust/releases/tag/v<X.Y.Z>`)
- Uploaded assets, byte sizes, and SHA-256 checksums
- Verification results and clickable link to `docs/processes/PROCESS_YYYYMMDD_XX_BACKEND.md`.
