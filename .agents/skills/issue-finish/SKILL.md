---
name: issue-finish
description: "Finish an issue by merging the working branch into main, pushing, and deleting the local branch in Zalo Rust. Use when user says FINISH [issue_name], /issue-finish."
user-invocable: true
---

# Issue Finish (Zalo Rust)

## Purpose
Merge a completed working branch back into `main`, push to `origin/main`, and clean up the local branch.

## Procedure
1. Verify the working branch has passed `.agents/rules/verification.md` checks (`cargo check`, `cargo test`, `cargo test -p zalo-app`, `cargo clippy --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`) and `git status` is clean.
2. Sync `main`:
   ```powershell
   git checkout main
   git pull origin main
   ```
3. Merge the working branch (e.g. `feature/<issue_name>` or `fix/<issue_name>`):
   ```powershell
   git merge <branch_name>
   ```
4. Push `main` to `origin`:
   ```powershell
   git push origin main
   ```
5. Only if both merge **and** push succeeded cleanly without conflict:
   ```powershell
   git branch -d <branch_name>
   ```
6. Report the merged commit, `main` status, and cleaned branch to the user.

## Rules
- Never force-push (`--force`) or force-delete (`-D`) an unmerged branch.
- If a merge conflict or push rejection occurs, stop immediately and report to the user.
