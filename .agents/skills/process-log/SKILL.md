---
name: process-log
description: "Implement code after an approved plan and write PROCESS execution logs by module for Zalo Rust. Use when user says /process-log, /process, thuc thi plan, ghi nhat ky thuc thi."
user-invocable: true
---

# Process Log (Zalo Rust)

## Purpose
Implement the approved plan in `zalo-rust`, verify through the Cargo/Clippy gate, and record execution logs in `docs/processes/`.

## Safety & Architecture Rules
- Follow `AGENTS.md` and `.agents/rules/` (`architecture.md`, `security-and-license.md`, `verification.md`):
  - Pure Rust + GPUI only; no blocking SQLite/network/crypto/media/file I/O on the GPUI UI thread (`crate::app::spawn_bg` → `Entity<AppStore>` + `cx.notify()`).
  - Guard post-await `AppStore`/SQLite mutations with `session_gen` / `owner_uid`.
  - Keep OS-specific dependencies and calls inside `#[cfg(target_os = "...")]`.
  - **Database safety**: never run mutating SQL against a user's live `.db` or silently wipe SQLCipher on transient `SQLITE_BUSY`. Document schema/query changes cleanly in `*_DATABASE.md`.
  - **No secrets**: never write cookies, session tokens, encryption keys, or signing keys into code, logs, or docs.
  - **No auto commit/push**: only run git commit/push when the user explicitly invokes `/git-sync`.

## Procedure
1. Read the target approved plan (`docs/plans/PLAN_YYYYMMDD_XX_*`) and affected `.agents/rules/*.md`.
2. Implement the changes cleanly across impacted modules (`crates/zalo-core`, `crates/zalo-app`, `crates/zalo-media`, `src/`, `assets/`, `packaging/`, `scripts/`).
3. **Mandatory Verification Gate** (run after the final edit and report exact real results):
   ```powershell
   cargo check
   cargo test
   cargo test -p zalo-app
   cargo clippy --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future
   ```
   - When modifying Python release scripts (`scripts/*.py`), also run `python -m py_compile <script>` (or `python3 -m py_compile`).
   - On Windows hosts lacking nightly/unstable features in debug proc-macros or missing native build tools, report any blocked check honestly alongside what compiled/passed (`--release` / `--profile fast` / per-crate checks).
4. Create only relevant logs in `docs/processes/`:
   - `PROCESS_YYYYMMDD_XX_DATABASE.md`
   - `PROCESS_YYYYMMDD_XX_BACKEND.md`
   - `PROCESS_YYYYMMDD_XX_FRONTEND.md`
5. **Numbering (XX):** scan `docs/processes/` for `PROCESS_YYYYMMDD_*`, take max `XX` + 1 (`01` if none). Files of the same execution share `XX`. Never create empty files.
6. Report changed files and exact verification output with clickable `file:///` links, then call `ask_question`.

## Required content
- **DATABASE**: schema/migration SQL or `rusqlite` query diffs, index/`EXPLAIN QUERY PLAN` notes, rollback considerations.
- **BACKEND**: changed files, key diff summary, async/cross-platform impact, verification results.
- **FRONTEND**: changed files, GPUI UI/layout/font/asset updates, RAM/rendering impact, verification results.

## Next-step buttons (clickable skill chaining)
Call `ask_question` after reporting:
- Question: `"Đã hoàn tất thực thi. Chọn bước tiếp theo:"`
- Options:
  1. `"(Recommended) Commit & Push (/git-sync)"` → load and run `git-sync`.
  2. `"Phát hành bản build lên GitHub Release (/deploy-app)"` → load and run `deploy-app`.
  3. `"Chỉnh sửa/vá thêm nếu phát sinh (/fix-log)"` → load and run `fix-log`.
  4. `"Hoàn tất, chưa cần thao tác thêm"` → stop.
