---
name: fix-log
description: "Handle unexpected bug fixes outside an approved plan and write FIX logs for Zalo Rust. Use when user says /fix-log, /fix, bug fix, hotfix, debug issue, patch loi ngoai plan."
user-invocable: true
---

# Fix Log (Zalo Rust)

## Purpose
Investigate, minimally patch, verify, and record out-of-plan bug fixes by module in `docs/fixes/`.

## Safety rules
- Follow `AGENTS.md` and `.agents/rules/*.md` (UI-thread isolation, `session_gen`/`owner_uid` guards, `#[cfg(target_os = "...")]`, SQLCipher `SQLITE_BUSY` safety, no secrets in code/logs).
- Never auto commit/push unless the user explicitly invokes `/git-sync`.

## Procedure
1. Reproduce and diagnose the reported issue (read actual compiler/runtime errors, `app.log`, and relevant Rust source files) to find the verified **root cause** — do not guess.
2. Apply the minimal, clean fix without duplicating logic or leaving unrelated regressions.
3. **Mandatory Verification Gate** (run after the final edit):
   ```powershell
   cargo check
   cargo test
   cargo test -p zalo-app
   cargo clippy --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future
   ```
   *(Plus `python -m py_compile` if Python release scripts changed; report exact observed pass/fail/block results honestly.)*
4. Create only relevant logs in `docs/fixes/`:
   - `FIX_YYYYMMDD_XX_DATABASE.md`
   - `FIX_YYYYMMDD_XX_BACKEND.md`
   - `FIX_YYYYMMDD_XX_FRONTEND.md`
5. **Numbering (XX):** scan `docs/fixes/` for `FIX_YYYYMMDD_*`, take max `XX` + 1 (`01` if none); all files of the same fix share `XX`. Never create empty files.
6. Report root cause, changed files, and verification results with clickable `file:///` links, then call `ask_question`.

## Required content
- **DATABASE**: issue header, root cause, safe SQLite/SQLCipher patch & query verification.
- **BACKEND / FRONTEND**: issue summary, verified root cause, changed files, key diff summary, verification results.

## Next-step buttons (clickable skill chaining)
Call `ask_question` after reporting:
- Question: `"Đã xử lý xong lỗi. Chọn bước tiếp theo:"`
- Options:
  1. `"(Recommended) Commit & Push (/git-sync)"` → load and run `git-sync`.
  2. `"Phát hành bản vá lên GitHub Release (/deploy-app)"` → load and run `deploy-app`.
  3. `"Hoàn tất, chưa cần thao tác thêm"` → stop.
