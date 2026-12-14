# Nhật ký thực thi Frontend (`20261214-03` — Kế hoạch `20261214-04`)

## 1. Tóm tắt phạm vi đã thực hiện
- Mở rộng `StorageModalView` thành trung tâm **Quản lý dữ liệu, Sao lưu & Xem lại Offline** gồm 3 tab (`Dung lượng` · `Sao lưu & Lịch` · `Xem lại Backup`) tuân thủ kiến trúc Pure Rust + GPUI không chặn luồng UI chính.
- Bổ sung điểm vào từ Cài đặt (`Sao lưu & Xem lại`) và cả màn hình Đăng nhập (`Mở gói Backup Offline`) để người dùng có thể mở xem lại gói backup cũ ngay cả khi chưa đăng nhập tài khoản.

## 2. Chi tiết thay đổi
- [src/ui/backup_panel.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/backup_panel.rs):
  - Triển khai `BackupPanelState`:
    - **Tab `Sao lưu & Lịch`**: chọn thư mục lưu (`pick_folder_native`), tuỳ chọn đính kèm tệp khác (`backup_include_files`) và tải bổ sung ảnh/video còn thiếu (`backup_prefetch_missing_media`), chọn phạm vi toàn bộ hay hội thoại đã tích, nhập mật khẩu hoặc tái sử dụng mật khẩu lịch từ Keyring, thanh tiến trình realtime + nút `Dừng sao lưu`, nút mở nhanh thư mục hoặc mở ngay Trình xem cho gói vừa tạo.
    - Khối **Lịch sao lưu hằng ngày**: bật/tắt lịch, chỉnh giờ `HH:MM` 24h, tăng/giảm số bản `_daily` giữ lại (`1..=90`), lưu/xoá mật khẩu lịch trong OS Keyring, hiển thị kết quả chạy gần nhất.
    - **Tab `Xem lại Backup`**: chọn thư mục gói `ZaloRust_Backup_*`, nhập mật khẩu (hoặc dùng khoá lịch) để giải mã bất đồng bộ; hiển thị giao diện 2 cột gồm danh sách hội thoại bên trái, ô tìm kiếm nội dung FTS5/tiếng Việt + timeline tin nhắn + nút tải tin cũ hơn bên phải; giải mã ảnh inline với bộ nhớ đệm LRU tối đa 32 ảnh (`media_cache::decode_bytes_to_render_image_sized` + `queue_drop_image`), modal phóng to ảnh khi click, xuất từng tệp/ảnh qua `save_file_dialog_native`, xuất SQLite thuần và đóng gói dọn RAM/file tạm.
- [src/ui/storage_modal.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/storage_modal.rs):
  - Gắn `BackupPanelState`, thanh chuyển 3 tab, tự mở rộng khung modal khi đang ở chế độ Viewer 2 cột, và dọn ảnh/phiên Viewer khi đóng modal.
- [src/ui/settings.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/settings.rs), [src/ui/login.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/login.rs), [src/ui/mod.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/mod.rs):
  - Khai báo `pub mod backup_panel`, thêm nút `Sao lưu & Xem lại` trong tab Hệ thống của Cài đặt và nút `Mở gói Backup Offline` ở màn hình đăng nhập QR.

## 3. Kết quả kiểm chứng
- `cargo check --offline`: **đạt** (mã thoát `0`).
- `cargo clippy --offline --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`: **đạt** (mã thoát `0`).
- `cargo test --offline --bin zalo-rust -- --test-threads=1`: `256 passed; 1 failed` (`system::appicon::tests::data_dir_respects_xdg_and_home` là lỗi sẵn trên Windows với path POSIX `/opt/data`; các test mới `backup_settings_patch_validates_hhmm_and_keep_last`, `daily_scheduler_gate_triggers_once_per_day_after_target_time`, `effective_backup_dir_uses_custom_or_default` và toàn bộ `ui::*` đều đạt).
