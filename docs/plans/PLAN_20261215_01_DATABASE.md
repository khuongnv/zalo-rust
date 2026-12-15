# Kế hoạch thiết kế Database — Nhập & Khớp lưu trữ ảnh/tệp từ Zalo PC (`20261215-01`)

## 1. Hiện trạng Schema & Chỉ mục
Qua kiểm tra [crates/zalo-app/src/db.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/db.rs#L657-L745) và [crates/zalo-app/src/media.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/media.rs#L166-L310):
- Bảng `local_files` hiện có:
  - `file_key TEXT PRIMARY KEY` (khoá ổn định sinh từ `media_file_key(url)`), `thread_id`, `msg_id`, `kind`, `file_name`, `local_path`, `size_bytes`, `downloaded_at`, `last_accessed_at`.
  - Chỉ mục: `idx_lf_thread ON local_files(thread_id)`, `idx_lf_kind ON local_files(kind)`.
- Bảng `messages` lưu `thread_id`, `msg_type`, `text`, `content` (JSON chứa `thumb`, `href`, `hdUrl`, `oriUrl`, `rawUrl`, `params`, `title`), `ts`, `msg_id`, `cli_msg_id`.
- **Hạn chế hiện tại:**
  1. Chưa lưu `sha256` của tệp trong `local_files`, nên khi quét lại thư mục `Zalo Received Files` (hoặc thư mục ảnh xuất từ Zalo PC) nhiều lần chưa có chỉ mục chống nhập trùng lặp theo nội dung byte.
  2. Chưa có hàm truy vấn chỉ đọc liệt kê các tin nhắn media (`chat.photo`, `chat.doodle`, `chat.video.msg`, `chat.video`, `chat.video.live.msg`, `share.file`, `chat.file`) phục vụ ghép tên tệp/URL từ thư mục ngoài vào đúng `thread_id` và `file_key`.

---

## 2. Kế hoạch Migration & DDL (`crates/zalo-app/src/db.rs`)

### 2.1. Mở rộng bảng `local_files` (tương thích ngược 100%)
Trong `init_schema(conn)` / khối migration cột bổ sung:
```sql
ALTER TABLE local_files ADD COLUMN sha256 TEXT NOT NULL DEFAULT '';
CREATE INDEX IF NOT EXISTS idx_lf_sha256 ON local_files(sha256) WHERE sha256 != '';
```
- **Mục đích:**
  - Tra cứu tức thì xem một tệp ảnh/video có `sha256` đã tồn tại trong `accounts/<uid>/files/` hay chưa (chống trùng lặp khi người dùng chạy Import lại hoặc chọn nhiều thư mục chồng chéo).
  - Dùng chung được cho đối chiếu toàn vẹn khi đóng gói Backup ([backup.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/backup.rs#L155-L169)).
- Cập nhật `LocalFileRow`, `Db::upsert_local_file`, `Db::lookup_local_file`, `Db::list_local_files`, `Db::list_local_files_for_backup` đọc/ghi trường `sha256` (dùng `COALESCE(sha256, '')` để giữ tương thích dữ liệu cũ).

### 2.2. Quy ước kho lưu trữ cho tệp nhập từ Zalo PC
1. **Nhóm khớp được tin nhắn trong `messages` (`Matched`):**
   - `file_key = media_file_key(url)` (trùng khoá URL chuẩn của Zalo Rust).
   - `thread_id`, `msg_id`: lấy từ tin nhắn khớp trong `messages`.
   - `local_path`: `accounts/<uid>/files/<thread_seg>/<short_key_hash>/<sanitized_name>`.
2. **Nhóm không khớp trực tiếp tin nhắn nào (`Unmatched`, vd. tin nhắn quá cũ chưa đồng bộ hoặc tên file đã đổi):**
   - `file_key = "import://zalopc/<sha256_hex>"`
   - `thread_id = "_imported_zalopc"` (hằng số công khai `IMPORTED_ZALOPC_THREAD_ID`).
   - `local_path`: `accounts/<uid>/files/_imported_zalopc/<sha256_12>/<sanitized_name>`.
   - Cho phép hiển thị trong Quản lý dung lượng ([storage_modal.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/storage_modal.rs)) và tự động đi cùng Gói Backup Mã hoá Độc lập (`backup.rs`).

### 2.3. Truy vấn chỉ đọc (`read_conn`) phục vụ đối chiếu
- Thêm `Db::lookup_local_file_by_sha256(&self, sha256: &str) -> Option<LocalFileRow>` chạy qua `self.with_read(...)` sử dụng partial index `idx_lf_sha256` (tránh `SCAN local_files`).
- Thêm `Db::list_media_match_rows(&self) -> Vec<(String, String, String, String, i64)>` chạy qua `self.with_read(...)` đọc `(thread_id, msg_id, msg_type, content, ts)` với điều kiện:
  ```sql
  SELECT thread_id, COALESCE(msg_id, ''), COALESCE(msg_type, ''), COALESCE(content, ''), ts
  FROM messages
  WHERE msg_type IN ('chat.photo','chat.doodle','chat.video.msg','chat.video','chat.video.live.msg','share.file','chat.file')
    AND COALESCE(trashed, 0) = 0
    AND COALESCE(hidden, 0) = 0
  ORDER BY ts DESC, id DESC
  ```
- Kiểm chứng `EXPLAIN QUERY PLAN` trong unit test cho `idx_lf_sha256` và `idx_messages_thread_ts_id` / truy vấn media.

---

## 3. An toàn `SQLITE_BUSY` & Rollback
- Toàn bộ thao tác `upsert_local_file` khi nhập hàng loạt phải gom theo batch nhỏ (ví dụ mỗi 50–100 tệp một transaction `Immediate` hoặc ghi tuần tự nhẹ với `busy_timeout`), không giữ write lock DB khi đang copy/tính `SHA-256` file trên đĩa.
- **Rollback:** Thêm cột `sha256` với `DEFAULT ''` và partial index `idx_lf_sha256` không phá vỡ phiên bản app cũ; nếu xoá bản nhập, có thể lọc xoá các bản ghi `thread_id = '_imported_zalopc'` hoặc các file trong `accounts/<uid>/files/` mà không chạm tới bảng `messages`.
