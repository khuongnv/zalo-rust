---
name: plan-edit
description: "Edit and refine existing plan documents in docs/plans/ after /plan-docs when the plan needs adjustment before coding. Use when user says /plan-edit, sua plan, dieu chinh ke hoach, cap nhat plan."
user-invocable: true
---

# Plan Edit (Zalo Rust)

## Purpose
Revise existing `docs/plans/PLAN_YYYYMMDD_XX_*.md` documents when the plan from `/plan-docs` needs adjustment **before** writing code.

## Mandatory rules
- Only edit plan documents in `docs/plans/`. Do **not** edit source code or create `PROCESS` / `FIX` logs.
- **Keep the same `XX`**: update files in place; never allocate a new sequence number for the same request.
- Verify any newly added file paths, symbols, or constraints against the codebase and `.agents/rules/*.md`.

## Procedure
1. Identify the target plan set: the file/`XX` named by the user, otherwise the latest `PLAN_YYYYMMDD_XX_*` set in `docs/plans/`.
2. Re-read the target plan file(s) and relevant codebase/rules for the requested changes.
3. Update impacted files directly (keep them clean and self-contained without noisy change-history sections):
   - Newly impacted module (`DATABASE` / `BACKEND` / `FRONTEND`) → create `PLAN_YYYYMMDD_XX_<MODULE>.md` with the same `XX`.
   - Module no longer impacted → remove it from the plan or clearly mark it skipped.
4. Summarize what changed with clickable `file:///` links, then call `ask_question`.

## Next-step buttons (clickable skill chaining)
Call `ask_question` right after summarizing:
- Question: `"Bước tiếp theo sau khi cập nhật kế hoạch?"`
- Options:
  1. `"(Recommended) Duyệt & thực thi ngay (/process-log)"` → immediately load and run `process-log`.
  2. `"Tiếp tục điều chỉnh kế hoạch (/plan-edit)"` → keep refining the same plan files.
  3. `"Tạm dừng, chưa thực thi"` → stop.
