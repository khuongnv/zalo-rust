---
name: plan-docs
description: "Create implementation plans by module (Database, Backend, Frontend) before coding for Zalo Rust. Use when user says /plan-docs, /plan, lap ke hoach, viet tai lieu trien khai."
user-invocable: true
---

# Plan Docs (Zalo Rust)

## Purpose
Create formal implementation plans before modifying any code in `zalo-rust`.

## Mandatory rules
- **Plan only — do not edit source code**: only create plan documents under `docs/plans/`. Never edit `.rs`, `Cargo.toml`, scripts, or runtime data during planning.
- Read-only investigation (reading source files, `Select-String`/`rg`, inspecting `Cargo.toml` or schema definitions) is allowed so root causes and symbol paths are verified from real files.
- Follow `AGENTS.md` and `.agents/rules/` (`architecture.md`, `security-and-license.md`, `verification.md`) while designing:
  - Pure Rust + GPUI (`gpui-pre` / `gpui-component`), no Electron/WebView/GTK/Cairo.
  - Offload heavy/blocking work via `crate::app::spawn_bg` (Tokio); keep GPUI main thread non-blocking.
  - Keep OS-specific crates/APIs gated under `#[cfg(target_os = "...")]`.
  - Respect Envelope Encryption (`keyring` + HKDF-SHA256 + AES-256-GCM), HTTPS + SHA-256/Ed25519 updater integrity, `GPL-3.0-only`, and anti-abuse policy.
- Never invent file paths, symbol names, or numbers.

## Module mapping (`zalo-rust`)
Create only the impacted files in `docs/plans/`:
- `PLAN_YYYYMMDD_XX_DATABASE.md`: SQLCipher (`rusqlite`) schema/migrations, WAL `read_conn` FTS5/history queries (`EXPLAIN QUERY PLAN`), or Envelope Encryption key-storage changes in `crates/zalo-app`.
- `PLAN_YYYYMMDD_XX_BACKEND.md`: Core protocol (`crates/zalo-core`), app state/sync/media/call engine (`crates/zalo-app`, `crates/zalo-media`, `src/app/`), assets/build/CI/packaging (`Cargo.toml`, `build.rs`, `packaging/`, `scripts/`, `.github/workflows/`).
- `PLAN_YYYYMMDD_XX_FRONTEND.md`: GPUI desktop views/theme/fonts (`src/ui/`), window/tray/notification/updater shell (`src/system/`, `src/main.rs`, `src/api.rs`), `assets/`, or landing page (`docs/site/`).

## Procedure
1. Analyze the requested feature, security audit, or bug scope in the codebase.
2. Scan `docs/plans/` for `PLAN_YYYYMMDD_*`, take the max `XX` for today (or `00` if none) and add `1` (`01`, `02`, ...). All files of the **same request** share the **same `XX`**. Never create empty module files.
3. Write each impacted module plan with:
   - **DATABASE**: current schema/query state, migration/DDL plan, index & `SQLITE_BUSY` safety, rollback notes.
   - **BACKEND**: root cause / architecture design, crate/module changes, async `spawn_bg` & `session_gen` safety, verification plan.
   - **FRONTEND**: GPUI components, layout/theme/font impact, RAM/texture atlas hygiene, OS-specific UI integration.
4. Summarize the plan concisely with clickable `file:///` links, then call `ask_question`.

## Next-step buttons (clickable skill chaining)
Call `ask_question` right after summarizing:
- Question: `"Bước tiếp theo cho kế hoạch này?"`
- Options:
  1. `"(Recommended) Duyệt & thực thi ngay (/process-log)"` → immediately load and run `process-log`.
  2. `"Điều chỉnh lại kế hoạch (/plan-edit)"` → immediately load and run `plan-edit` (text typed in "Other" is the adjustment request).
  3. `"Tạm dừng, chưa thực thi"` → stop.
