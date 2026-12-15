# Nhật ký thực thi Database — Nhập & Khớp lưu trữ ảnh/tệp từ Zalo PC (`20261215-01`)

## 1. Tệp đã thay đổi
- [crates/zalo-app/src/db.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/db.rs)
- [crates/zalo-app/src/backup.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/backup.rs) *(cập nhật struct literal `LocalFileRow`)*
- [crates/zalo-app/src/media.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/media.rs) *(cập nhật struct literal `LocalFileRow`)*

## 2. Chi tiết thay đổi Schema & Truy vấn
1. **Migration cột `sha256` & partial index `idx_lf_sha256` trên `local_files`:**
   - Thêm cột tương thích ngược `ALTER TABLE local_files ADD COLUMN sha256 TEXT NOT NULL DEFAULT ''`.
   - Tạo partial index `CREATE INDEX IF NOT EXISTS idx_lf_sha256 ON local_files(sha256) WHERE sha256 != ''`.
   - Mở rộng struct `LocalFileRow` (kèm `Default`) và hàm ánh xạ dùng chung `Db::map_local_file_row` cho `lookup_local_file`, `list_local_files`, `list_local_files_for_backup`.
2. **Batch upsert & truy vấn chỉ đọc (`read_conn`):**
   - `Db::upsert_local_files_batch(&self, rows: &[LocalFileRow])`: gom các bản ghi nhập vào transaction `TransactionBehavior::Immediate`, tránh giữ write lock SQLite trong lúc đọc/copy/hash file trên đĩa.
   - `Db::lookup_local_file_by_sha256(&self, sha256: &str) -> Option<LocalFileRow>`: tra cứu trên `with_read` qua `idx_lf_sha256` để chống nhập trùng lặp.
   - `Db::list_media_match_rows(&self) -> Vec<(String, String, String, String, i64)>`: liệt kê tin nhắn media (`chat.photo`, `chat.doodle`, `chat.video.msg`, `chat.video`, `chat.video.live.msg`, `share.file`, `chat.file`) trên `with_read` phục vụ ghép tên tệp/URL.

## 3. Kiểm chứng Index & Rollback
- **Unit test mới:** `db::tests::local_files_sha256_lookup_uses_partial_index_and_batch_upsert` kiểm chứng `EXPLAIN QUERY PLAN` xác nhận truy vấn `sha256` sử dụng `idx_lf_sha256` (không full scan bảng `local_files`).
- **Rollback:** Cột `sha256` có `DEFAULT ''` và chỉ mục mới không ảnh hưởng schema cũ; dữ liệu ảnh chưa khớp nhập vào `thread_id = "_imported_zalopc"` nên có thể xoá tách biệt qua Quản lý dung lượng mà không đụng tới bảng `messages`.
