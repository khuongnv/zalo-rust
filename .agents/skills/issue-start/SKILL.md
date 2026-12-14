---
name: issue-start
description: "Start a new issue, feature, or fix branch from main in Zalo Rust. Use when user says START [issue_name], /issue-start."
user-invocable: true
---

# Issue Start (Zalo Rust)

## Purpose
Create a clean working branch from the latest `main` integration branch.

## Procedure
1. Check `git status` first — if there are uncommitted changes, ask the user whether to stash/commit/carry them before switching branches.
2. Sync the integration branch (`main`):
   ```powershell
   git checkout main
   git pull origin main
   ```
3. Create the branch using lowercase kebab-case without Vietnamese accents and a matching prefix (`feature/`, `fix/`, `refactor/`, `chore/`, `docs/`):
   ```powershell
   git checkout -b feature/<issue_name>
   ```
   *(Use `fix/<issue_name>` for bug fixes to match existing repository convention such as `fix/sync-cloud-menu-winvideo`.)*
4. Confirm the active branch name and clean working tree to the user.
