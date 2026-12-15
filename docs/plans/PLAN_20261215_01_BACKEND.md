# Kế hoạch triển khai Backend — Chuyển & Nhập lưu trữ ảnh/tệp từ Zalo PC (`20261215-01`)

## 1. Đánh giá kỹ thuật thực tế: Phần nào chuyển được, phần nào không?
1. **Chuyển được (Đọc/Nhập trực tiếp):**
   - Thư mục tệp/ảnh rõ của Zalo PC chính thống trên Windows: `Zalo Received Files` (mặc định `%APPDATA%\ZaloPC\Zalo Received Files`, `%USERPROFILE%\Documents\Zalo Received Files`, hoặc thư mục lưu tuỳ chọn của người dùng), nơi ảnh/video/tài liệu được lưu dạng chuẩn (`.jpg`, `.png`, `.webp`, `.gif`, `.mp4`, `.pdf`, ...).
   - Ảnh còn trên máy chủ/CDN Zalo: khi đăng nhập `zalo-rust`, lịch sử tin nhắn đồng bộ về `messages` và tự tải hiển thị qua `photo_raw()`.
2. **Không đọc/giải mã trực tiếp (theo chính sách bảo mật & kỹ thuật):**
   - Cơ sở dữ liệu tin nhắn SQLCipher (`%APPDATA%\ZaloData\Database\*.db`) và kho blob/cache nội bộ bị mã hoá hoặc gắn chỉ mục riêng của ứng dụng Zalo PC chính thống (`%LOCALAPPDATA%\ZaloPC\<uid>\...`). Theo nguyên tắc của `zalo-rust`, **không** reverse-engineer hay vượt cơ chế bảo vệ dữ liệu mã hoá của ứng dụng bên thứ ba.
   - Tuy nhiên, nếu người dùng đã giải nén/xuất ảnh ra định dạng ảnh chuẩn vào một thư mục trên máy, bộ nhập của `zalo-rust` vẫn quét và nhập được bình thường.

---

## 2. Thiết kế Backend Chi tiết

### 2.1. Module mới `crates/zalo-app/src/media_import.rs` (hoặc tích hợp gọn trong `crates/zalo-app/src/media.rs`)
1. **Tự động phát hiện thư mục nguồn Zalo PC (`detect_zalopc_media_sources`)**
   - Tách riêng theo hệ điều hành bằng `#[cfg(target_os = "windows")]` (và trả danh sách rỗng/tuỳ chọn chọn tay trên Linux/macOS):
     - Dò các đường dẫn phổ biến:
       - `%APPDATA%\ZaloPC\Zalo Received Files`
       - `%USERPROFILE%\Documents\Zalo Received Files`
       - `%USERPROFILE%\Downloads\Zalo Received Files`
     - Kiểm tra xem `%APPDATA%\ZaloData\Database` hoặc `%LOCALAPPDATA%\ZaloPC` có tồn tại để trả về cờ thông tin `has_encrypted_zalopc_store: bool` (chỉ kiểm tra `is_dir()`, **không** mở đọc nội dung DB mã hoá) giúp UI giải thích chính xác cho người dùng.
2. **Pha 1 — Quét & Phân loại an toàn (`AppCore::scan_zalopc_folder(root_dir)`)**
   - Chạy trong `tokio::task::spawn_blocking` (gọi qua `crate::app::spawn_bg` ở tầng `src/api.rs`).
   - Duyệt đệ quy thư mục nguồn với các ràng buộc an toàn:
     - **Bỏ qua symlink / directory junction** (`symlink_metadata().file_type().is_symlink()`) để tránh vòng lặp vô hạn hoặc thoát ra ngoài thư mục người dùng chọn.
     - Giới hạn độ sâu đệ quy (vd. tối đa 16 cấp) và bỏ qua file ẩn/tạm (`.tmp`, `.part`, `thumbs.db`, `desktop.ini`).
     - Nhận diện định dạng thật bằng **magic bytes + extension** (`is_native_image_bytes` / `image::guess_format`, video `.mp4/.mov/.mkv/.webm`, và tuỳ chọn tài liệu).
   - Dựng chỉ mục đối chiếu từ `Db::list_media_match_rows()`:
     - Trích xuất các tên tệp gốc & basename URL từ `messages.content` (`hdUrl`, `oriUrl`, `rawUrl`, `href`, `thumb`, `title`, `params.fileName`).
     - Tính `SHA-256` stream 64 KiB cho từng tệp ứng viên và kiểm tra `Db::lookup_local_file_by_sha256` để đánh dấu `AlreadyImported` (bỏ qua nếu file đích trên đĩa vẫn tồn tại).
   - Trả về `ZaloPcScanSummary`: tổng số ảnh, video, tệp khác, tổng dung lượng, số mục khớp hội thoại (`matched_count`), số mục lưu vào kho nhập (`unmatched_count`), số mục trùng lặp (`duplicate_count`), danh sách mẫu.
3. **Pha 2 — Nhập dữ liệu (`AppCore::import_zalopc_folder(opts, cancel, on_progress)`)**
   - Tham số `ImportZaloPcOptions`:
     - `source_dir: PathBuf`
     - `include_images: bool`, `include_videos: bool`, `include_files: bool`
     - `import_unmatched: bool` (mặc định `true`: ảnh không khớp tin nhắn vẫn đưa vào `accounts/<uid>/files/_imported_zalopc/...`)
     - `move_files: bool` (mặc định `false`: **Copy** giữ nguyên bản gốc ở Zalo PC; nếu `true` chỉ xoá nguồn sau khi `copy` + xác thực `SHA-256` thành công)
     - `populate_thumb_cache: bool` (mặc định `true` cho ảnh khớp tin nhắn)
   - Luồng xử lý từng tệp (không giữ DB lock khi IO đĩa):
     - Nếu **Matched**:
       - Đích: `accounts/<uid>/files/<thread_seg>/<short_key_hash(&fk)>/<sanitized_name>`.
       - Copy atomic qua file `.part` rồi rename.
       - Ghi `local_files` với `file_key = media_file_key(url)`, `thread_id`, `msg_id`, `sha256`.
       - Nếu là ảnh chuẩn (`is_native_image_bytes`), ghi luôn vào `accounts/<uid>/thumbs/<cache_key(url, 0)>-orig.bin` (atomic `.bin.tmp` → rename) để lần mở chat tiếp theo hiển thị ngay 0ms.
     - Nếu **Unmatched** và `import_unmatched == true`:
       - Đích: `accounts/<uid>/files/_imported_zalopc/<sha256_12>/<sanitized_name>`.
       - Ghi `local_files` với `file_key = "import://zalopc/<sha256>"`, `thread_id = "_imported_zalopc"`, `sha256`.
   - Hỗ trợ `Arc<AtomicBool>` huỷ giữa chừng an toàn; báo cáo `ImportProgress` và `ImportReport`.

### 2.2. Nâng cấp đọc ảnh cục bộ trong `AppCore::photo_raw` (`crates/zalo-app/src/media.rs`)
- Hiện tại `AppCore::photo_raw(url)` ([media.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/media.rs#L273-L326)) chỉ tìm trong `thumbs/<cache_key>-orig.bin` rồi tải mạng ngay.
- **Thay đổi quan trọng:**
  - Trước khi gọi mạng HTTP (hoặc làm fallback ưu tiên ngay sau fast-path `thumbs/`), tra cứu `self.db.lookup_local_file(&media_file_key(url))`:
    - Nếu có `local_path` tồn tại trên đĩa và `kind == "image"`: đọc bytes từ `local_path` (giới hạn `MAX_BYTES` để tránh OOM). Nếu `is_native_image_bytes(&bytes)` đúng → trả thẳng bytes (và tuỳ chọn cache nhẹ nếu cần); nếu định dạng lạ (`.heic`/`.jxl`/`.avif`) → decode 1 lần sang Fast-PNG.
  - Lợi ích kép:
    1. Mọi ảnh đã nhập từ Zalo PC (hoặc đã bấm "Lưu về máy" trước đây) sẽ **hiển thị trực tiếp trong bong bóng chat, Lightbox và Tab Ảnh/Video** kể cả khi link CDN cũ trên máy chủ Zalo đã hết hạn (HTTP 403/404/410) hoặc đang mất mạng.
    2. Không trùng lặp logic giữa `photo_raw` và kho `local_files`.

### 2.3. Tích hợp `src/api.rs` & bảo vệ `session_gen` / `uid`
- Thêm các wrapper trên `src/api.rs` (gọi qua `spawn_bg` từ UI):
  - `detect_zalopc_sources() -> ZaloPcDetectInfo`
  - `scan_zalopc_folder(dir: PathBuf) -> Result<ZaloPcScanSummary, String>`
  - `import_zalopc_folder(opts, cancel, progress_cb) -> Result<ImportReport, String>`
- Chốt chặn phiên (`SessionGuard` / `session_gen` & `owner_uid`): trước và trong quá trình chạy nền, nếu người dùng đăng xuất hoặc chuyển tài khoản (`core().session_gen()` thay đổi hoặc `uid` khác `owner_uid`), tác vụ tự dừng an toàn, tuyệt đối không ghi ảnh của tài khoản A vào `accounts/<uid_B>/`.
- Trong `AppCore::storage_summary()` ([media.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/media.rs#L872-L1052)): nhận diện `thread_id == "_imported_zalopc"` để gán nhãn hiển thị chuẩn thay vì bị xem như hội thoại vô danh.

---

## 3. Kế hoạch kiểm chứng
- **Unit tests (`cargo test -p zalo-app`):**
  - Test phát hiện trùng lặp theo `sha256` (import 2 lần cùng thư mục → lần 2 skip 100%, không tạo bản sao).
  - Test khớp ảnh từ thư mục giả lập `Zalo Received Files` với tin nhắn `chat.photo` trong DB → ghi đúng `local_files` và `AppCore::photo_raw(expired_url)` đọc được bytes ảnh từ đĩa mà không cần mạng.
  - Test nhánh ảnh không khớp tin nhắn → vào `_imported_zalopc` và được `create_encrypted_backup` đóng gói bình thường.
  - Test an toàn symlink/file rác bị bỏ qua + test huỷ giữa chừng qua `AtomicBool`.
- **Cổng kiểm chứng đầy đủ:**
  - `cargo check`
  - `cargo test`
  - `cargo test -p zalo-app`
  - `cargo clippy --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`
