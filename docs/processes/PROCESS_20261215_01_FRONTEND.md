# Nhật ký thực thi Frontend (GPUI) — Giao diện Nhập ảnh từ Zalo PC (`20261215-01`)

## 1. Tệp đã tạo / thay đổi
- **Tạo mới:** [src/ui/zalopc_import_panel.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/zalopc_import_panel.rs)
- **Cập nhật:**
  - [src/ui/mod.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/mod.rs)
  - [src/ui/storage_modal.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/storage_modal.rs)
  - [src/app/store.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/app/store.rs)
  - [src/app/media_cache.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/app/media_cache.rs)

## 2. Chi tiết triển khai GPUI & Quản lý bộ nhớ
1. **Tab mới `Nhập từ Zalo PC` (`storage_modal_tab == 3`) trong `StorageModalView`:**
   - Banner thông tin giải thích rõ phạm vi chuyển được (`Zalo Received Files` / thư mục ảnh rõ + đồng bộ server khi đăng nhập) và phần không đọc trực tiếp được (DB SQLCipher/cache nội bộ của Zalo PC).
   - Tự phát hiện các thư mục gợi ý trên máy (`api::detect_zalopc_sources` chạy nền qua `spawn_bg`) + chọn thư mục tuỳ ý qua `rfd::AsyncFileDialog`.
   - Nút **Quét trước** hiển thị thống kê ảnh / video / tài liệu, số mục khớp hội thoại, số mục lưu vào kho nhập và số mục trùng lặp sẽ bỏ qua.
   - Tuỳ chọn lọc loại tệp (Ảnh, Video, Tài liệu), giữ lại ảnh chưa khớp vào mục *"Ảnh nhập từ Zalo PC"*, và chế độ Sao chép (mặc định) hoặc Di chuyển.
   - Thanh tiến trình cập nhật qua kênh `tokio::sync::mpsc` (không chặn luồng UI GPUI) + nút **Huỷ** và tự huỷ an toàn khi đăng xuất/đổi tài khoản qua `AppStore::zalopc_import_cancel` + kiểm tra `session_gen`.
2. **Hiển thị & Làm mới ảnh tức thì:**
   - Thêm `media_cache::clear_failed_cache()` để xoá trạng thái lỗi CDN tạm sau khi nhập xong, giúp bong bóng ảnh trong chat tải lại ngay từ đĩa cục bộ.
   - Hiển thị nhãn `"Ảnh nhập từ Zalo PC"` / `"Imported from Zalo PC"` cho `IMPORTED_ZALOPC_THREAD_ID` (`_imported_zalopc`) trong danh sách quản lý dung lượng của `StorageModalView`.
   - Toàn bộ quá trình quét & nhập không giải mã ảnh lên GPU texture atlas, giữ RAM ổn định.

## 3. Kiểm chứng
- `cargo check --offline`: **đạt** (mã thoát `0`).
- `cargo clippy --offline --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`: **đạt** (mã thoát `0`).
- `cargo test --offline --bin zalo-rust -- --test-threads=1`: `256 passed; 1 failed` (`system::appicon::tests::data_dir_respects_xdg_and_home` lỗi sẵn trên Windows do kỳ vọng đường dẫn POSIX `/opt/data`).
