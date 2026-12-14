# Nhật ký thực thi Database (`20261214-03` — Kế hoạch `20261214-04`)

## 1. Tóm tắt phạm vi đã thực hiện
- Mở rộng `crates/zalo-app/src/db.rs` hỗ trợ trích xuất snapshot SQLite thuần nhất quán từ SQLCipher AES-256 đang chạy để phục vụ đóng gói **Gói Backup Mã hoá Độc lập**, đồng thời cung cấp lớp truy vấn chỉ-đọc và tìm kiếm FTS5 tiếng Việt cho Trình xem Backup Offline.
- Đảm bảo không giữ bản rõ trên đĩa và không khoá bảng chính kéo dài trong quá trình sao lưu.

## 2. Chi tiết thay đổi
- [crates/zalo-app/src/db.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/db.rs):
  - Thêm `Db::snapshot_to_plaintext_file(dest, thread_ids)`: dùng `PRAGMA wal_checkpoint(PASSIVE)` + SQLCipher `ATTACH DATABASE ... AS plain KEY ''` + `SELECT sqlcipher_export('plain')` để xuất nhanh sang snapshot tạm chuẩn quyền `0600` trên Unix; lọc theo `thread_ids` (nếu backup chọn lọc), xoá các khoá trạng thái đồng bộ (`sync_cursor`, `sync_state`, `deleted_msg_ids`), chạy `VACUUM` và xác minh toàn vẹn bằng `PRAGMA quick_check`.
  - Thêm `Db::list_local_files_for_backup(thread_ids)` liệt kê danh sách tệp cục bộ đã gắn `local_files` theo tài khoản.
  - Thêm `Db::list_media_rows_for_prefetch(thread_ids)` quét danh sách tin nhắn ảnh/video để tìm URL còn thiếu chưa tải cục bộ khi người dùng bật tuỳ chọn prefetch từ CDN.
  - Thêm kiểu đọc `BackupConvRow`, `BackupMsgRow` cùng các hàm chỉ-đọc `open_readonly_sqlite`, `query_backup_conversations`, `query_backup_messages` (ưu tiên `messages_fts` `MATCH` qua `build_fts5_query`, fallback `fold_vi_diacritics` hỗ trợ tìm không dấu cả chữ `Đ/đ`).
- [crates/zalo-app/src/media.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/media.rs):
  - Mở phạm vi `pub(crate)` cho `media_from_rows_with_meta` và `sanitize_thread_dir` để engine backup tái sử dụng logic phân giải URL ảnh/video/tệp chính xác tuyệt đối theo tầng chat.

## 3. Kết quả kiểm chứng
- Kiểm thử tích hợp cùng luồng `encrypted_backup_and_viewer_archive_roundtrip_and_rotation` trong `cargo test --offline -p zalo-app`: **đạt** (`snapshot_to_plaintext_file`, `open_readonly_sqlite`, `query_backup_conversations`, `query_backup_messages` tìm tiếng Việt không dấu `"Da Lat"` khớp `"Ảnh du lịch Đà Lạt"`).
