---
name: archive-history
description: "Archive docs/plans, docs/processes, docs/fixes into one HISTORY file and clean the source files. Use when user says /archive-history, /history, archive logs, tong hop lich su."
user-invocable: true
---

# Archive History (Zalo Rust)

## Purpose
Consolidate completed `PLAN`, `PROCESS`, and `FIX` markdown logs into one concise long-term history file in `docs/history/` so working folders stay clean.

## Procedure
1. List and read **every** `.md` file in `docs/plans/`, `docs/processes/`, and `docs/fixes/`.
2. Group related files by date and sequence number `XX` (`PLAN` → `PROCESS` → `FIX` of the same request together).
3. Write `docs/history/HISTORY_YYYYMMDD.md` (if today's file already exists, use `_v2`, `_v3`, ...):
   - Preserve architectural context, root causes, changed modules, and verification outcomes; do **not** paste raw full copies of every log.
   - Keep reusable SQLite/SQLCipher migration notes or key verification caveats referenced concisely.
4. Ask the user to confirm before deleting source files (`ask_question`: `"Xóa file nguồn đã tổng hợp"` / `"Giữ lại"`).
5. Only after explicit confirmation, delete the archived `.md` files in `docs/plans/`, `docs/processes/`, and `docs/fixes/` — never delete the folders or `.gitkeep`.
6. Report the created history file path and count of archived/deleted files per folder.

## Mandatory rules
- If all three source folders contain no `.md` files, report that cleanly and stop.
- Never delete source files before `docs/history/HISTORY_*.md` is written and confirmed by the user.
