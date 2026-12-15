# Nhật ký thực thi Backend — Chuyển & Nhập lưu trữ ảnh/tệp từ Zalo PC (`20261215-01`)

## 1. Tệp đã tạo / thay đổi
- **Tạo mới:** [crates/zalo-app/src/media_import.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/media_import.rs)
- **Cập nhật:**
  - [crates/zalo-app/src/lib.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/lib.rs)
  - [crates/zalo-app/src/media.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/media.rs)
  - [src/api.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/api.rs)

## 2. Tóm tắt triển khai
1. **Phát hiện nguồn Zalo PC an toàn (`detect_zalopc_sources`):**
   - Gated dưới `#[cfg(target_os = "windows")]`: dò các thư mục tải về dạng rõ chuẩn (`%APPDATA%\ZaloPC\Zalo Received Files`, `%APPDATA%\ZaloData\Zalo Received Files`, `%USERPROFILE%\Documents|Downloads|Desktop\Zalo Received Files`), và kiểm tra `is_dir()` sự tồn tại của `%APPDATA%\ZaloData\Database` / `%LOCALAPPDATA%\ZaloPC` để hiển thị giải thích minh bạch — **tuyệt đối không mở hay giải mã DB SQLCipher / cache blob của Zalo PC**.
2. **Quét & Nhập ảnh/video/tệp (`AppCore::scan_zalopc_folder` & `AppCore::import_zalopc_folder`):**
   - Bỏ qua symlink/junction (`symlink_metadata().file_type().is_symlink()`), file ẩn/tạm (`Thumbs.db`, `desktop.ini`, `.tmp`, `.part`) và tệp thực thi/DB (`.exe`, `.dll`, `.db`, `.ldb`, ...).
   - Nhận diện loại phương tiện qua đuôi & magic bytes (`is_native_image_bytes`), tính `SHA-256` streaming (`backup::sha256_file_hex`) để loại trùng lặp.
   - Ghép tên tệp với basename URL / `title` / `fileName` trong `messages.content` (`list_media_match_rows`):
     - **Khớp tin nhắn:** copy atomic vào `accounts/<uid>/files/<thread>/<key>/<name>`, cập nhật `local_files` theo batch 50 mục, đồng thời pre-populate cache `accounts/<uid>/thumbs/<cache_key>-orig.bin` cho ảnh chuẩn.
     - **Chưa khớp tin nhắn:** lưu vào `accounts/<uid>/files/_imported_zalopc/<sha256_12>/<name>` (`IMPORTED_ZALOPC_THREAD_ID`) để đồng bộ vào quản lý dung lượng và Gói Backup Mã hoá Độc lập.
   - Hỗ trợ chế độ Di chuyển (chỉ xoá file nguồn sau khi đối chiếu `SHA-256` đích khớp 100%), huỷ qua `Arc<AtomicBool>` và bảo vệ chuyển tài khoản qua `SessionGuard` (`session_guard()` / `check_session_guard()`).
3. **Fallback đọc từ `local_files` trong `AppCore::photo_raw`:**
   - Khi ảnh không có trong `thumbs/`, `photo_raw()` kiểm tra `self.db.lookup_local_file(&media_file_key(url))` trên đĩa trước khi gọi HTTP CDN — giúp ảnh đã nhập từ Zalo PC hiển thị lại bình thường ngay cả khi link CDN cũ đã hết hạn hoặc đang offline.
4. **Wrapper API (`src/api.rs`):**
   - Bổ sung `api::detect_zalopc_sources`, `api::scan_zalopc_folder`, `api::import_zalopc_folder`.

## 3. Kết quả kiểm chứng (sau lần sửa cuối, chạy kèm môi trường MSVC `vcvars64.bat`)
- `cargo check --offline`: **đạt** (mã thoát `0`).
- `cargo clippy --offline --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`: **đạt** (mã thoát `0`).
- `cargo test --offline -p zalo-app`: **đạt** (`312 passed; 0 failed; 9 ignored` — gồm `local_files_sha256_lookup_uses_partial_index_and_batch_upsert`, `scan_and_import_zalopc_matches_messages_dedups_and_feeds_photo_raw`, `import_zalopc_respects_cancel_flag`).
- `cargo test --offline -p zalo-core`: **đạt** (`70` lib + `4` `crypto_vectors` + `3` `qr_live` passed, `0 failed`, `27 ignored`).
- `cargo test --offline -p zalo-media`: **đạt** (`13 passed; 0 failed; 2 ignored`).
- `cargo test --offline --bin zalo-rust -- --test-threads=1`: `256 passed; 1 failed` (`system::appicon::tests::data_dir_respects_xdg_and_home` lỗi sẵn trên Windows do kỳ vọng đường dẫn POSIX `/opt/data`).
