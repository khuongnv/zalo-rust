---
name: git-sync
description: "Prepare Vietnamese commit notes, verify no secrets, then commit and push for Zalo Rust. Use when user says /git-sync, /git, commit push, dong bo git, day code."
user-invocable: true
---

# Git Sync (Zalo Rust)

## Purpose
Safely stage, commit (Vietnamese Conventional Commits), and push repository changes to `origin`.

## Procedure
1. Inspect `git status` and `git diff` to review all changed files (including any new `docs/plans/`, `docs/processes/`, or `docs/fixes/` logs and `.agents/skills/`).
2. **Secret & safety pre-check:**
   - Ensure no secrets or local runtime artifacts are staged (`.env`, `.env.*`, `session.json`, `*.db`, `*.sqlite*`, plaintext cookies/tokens, private Ed25519 updater keys, `*.log`). If found, stop and report immediately.
   - Ensure mandatory verification from `.agents/rules/verification.md` was performed for code changes (note any host-blocked checks honestly).
3. Prepare a Vietnamese Conventional Commit message (`type(scope): mô tả ngắn`, e.g. `feat(ui): ...`, `fix(security): ...`, `chore(skills): ...`).
4. Execute (an explicit `/git-sync` or "commit & push" request is the confirmation — do not re-prompt):
   ```powershell
   git add -A
   git commit -m "<type(scope): mô tả tiếng Việt>" -m "<chi tiết thay đổi>"
   git push
   ```
   *(In PowerShell 5.1, run each command separately or separate with `;` and check `$LASTEXITCODE`.)*
5. Report the commit hash, branch name, and push result.

## Rules
- Never `git push --force` or rewrite published history.
- Respect branch rules: push to the active working branch (e.g. `main` when working directly on `main`, or the active `feature/*` / `fix/*` branch). If push is rejected or conflicts occur, stop and report to the user.
