# Nhật ký thực thi Backend (`20261214-03` — Kế hoạch `20261214-04`)

## 1. Tóm tắt phạm vi đã thực hiện
- Triển khai engine **Gói Backup Mã hoá Độc lập** (`Argon2id` salt ngẫu nhiên 16 byte + streaming chunk 64 KiB `AES-256-GCM` tách hoàn toàn khỏi OS Keyring `master_key_v1`) cho phép phục hồi và xem lại độc lập trên mọi máy.
- Hỗ trợ cả **sao lưu thủ công** lẫn **đặt lịch tự động hằng ngày** (mật khẩu lịch được bọc khoá qua OS Keyring `master_key_v1` + HKDF `"backup-pass-v1:<uid>"` trong `accounts/<uid>/backup-key.enc`; xoay vòng chỉ xoá bản `*_daily` vượt quá `backup_keep_last`, bảo toàn 100% bản `*_manual`).
- Bổ sung công cụ dòng lệnh độc lập `zalo-rust-backup-tool` để kiểm tra, tìm kiếm, xuất media hoặc giải mã SQLite offline.

## 2. Chi tiết thay đổi
- [crates/zalo-app/src/vault.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/vault.rs):
  - Tách helper dùng chung `encrypt_with_subkey` / `decrypt_with_subkey` và thêm `derive_key_argon2id`.
  - Thêm bộ hàm bọc/mở khoá mật khẩu lịch backup (`store_scheduled_backup_passphrase*`, `load_scheduled_backup_passphrase*`, `has_scheduled_backup_passphrase`, `clear_scheduled_backup_passphrase`) và đưa `backup-key.enc` vào danh sách siết quyền `0600` trong `harden_data_dir`.
- [crates/zalo-app/src/backup.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/backup.rs) & [crates/zalo-app/src/lib.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/lib.rs):
  - Triển khai `AppCore::count_missing_media_candidates` và `AppCore::create_encrypted_backup` (giai đoạn snapshot SQLite, prefetch tùy chọn từ CDN Zalo giới hạn 4 kết nối & bỏ qua an toàn URL hết hạn, mã hoá từng media/index/DB qua thư mục `.tmp` trước khi rename nguyên tử, xoay vòng `_daily`).
  - Triển khai `BackupArchive` (`read_manifest`, `open`, `conversations`, `messages`, `media_for_thread`, `find_media_entry`, `read_media_bytes`, `export_media_file`, `decrypt_sqlite_to`) với `TempDbGuard` đặt sau `conn` để đóng handle SQLite trước khi xoá tệp tạm và zero khoá AES trong RAM khi `Drop`, cùng `cleanup_stale_viewer_temps`.
  - Unit tests: `streaming_aead_roundtrip_handles_empty_multi_chunk_and_tamper`, `encrypted_backup_and_viewer_archive_roundtrip_and_rotation`, `scheduled_passphrase_wraps_with_master_and_zeroes_on_clear`.
- [crates/zalo-app/src/bin/zalo-rust-backup-tool.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/bin/zalo-rust-backup-tool.rs):
  - Binary CLI offline với các lệnh `verify`, `list-threads`, `search`, `export-media`, `decrypt-db`.
- [src/system/window_state.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/window_state.rs):
  - Bổ sung 8 trường cấu hình `backup_*` vào `ShellSettings`, chuẩn hoá `normalize_hhmm` (`HH:MM`), giới hạn `backup_keep_last` (`1..=90`), và unit test `backup_settings_patch_validates_hhmm_and_keep_last`.
- [src/api.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/api.rs), [src/app/backup_actions.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/app/backup_actions.rs), [src/app/store.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/app/store.rs), [src/app/types.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/app/types.rs), [src/app/events.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/app/mod.rs), [src/main.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/main.rs):
  - Kết nối `start_daily_backup_scheduler`, `start_manual_backup`, `cancel_running_backup`, `open_backup_viewer`, `viewer_query_thread`, `viewer_load_more`, `close_backup_viewer`, `refresh_backup_metadata` chạy hoàn toàn nền trên `spawn_bg`.
  - Unit tests: `daily_scheduler_gate_triggers_once_per_day_after_target_time`, `effective_backup_dir_uses_custom_or_default`.

## 3. Kết quả kiểm chứng
- `cargo check --offline`: **đạt** (mã thoát `0`).
- `cargo test --offline -p zalo-app`: **đạt** (`309 passed; 0 failed; 9 ignored` — toàn bộ unit tests `backup::tests::*` và `vault::tests::*` pass).
- `cargo test --offline -p zalo-core`: **đạt** (`70` lib + `4` `crypto_vectors` + `3` `qr_live` passed, `0 failed`, `27 ignored`).
- `cargo test --offline -p zalo-media`: **đạt** (`13 passed; 0 failed; 2 ignored`).
- `cargo build --offline -p zalo-app --bin zalo-rust-backup-tool`: **đạt** + smoke test `target\debug\zalo-rust-backup-tool.exe --help` in đầy đủ hướng dẫn sử dụng.
- `cargo clippy --offline --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`: **đạt** (mã thoát `0`).
