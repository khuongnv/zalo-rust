# Nhật ký thực thi Frontend & Shell — Tuỳ chọn & Trạng thái Tự mở lại sau Update (`20261215-03`)

## 1. Tệp đã thay đổi
- [src/system/window_state.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/window_state.rs)
- [src/ui/settings.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/settings.rs)

## 2. Chi tiết triển khai
1. **Cấu hình `ShellSettings` ([window_state.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/window_state.rs)):**
   - Thêm trường `pub auto_restart_after_update: bool` (mặc định `true`), hỗ trợ `merged_with_patch` và cập nhật test `shell_settings_serde_json_roundtrip_keeps_keys` (`32` keys).
2. **Giao diện Cài đặt Hệ thống ([settings.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/settings.rs)):**
   - Thêm công tắc **"Tự mở lại sau khi cập nhật xong"** (`set-sys-autorestart-update`) ngay dưới mục kiểm tra cập nhật nền.
   - Cập nhật thông báo trạng thái `UpdatePhase::Applying(release)` thành *"Đang cài đặt v{} và tự mở lại ứng dụng…"*.

## 3. Kết quả kiểm chứng
- `cargo check --offline`: **đạt** (mã thoát `0`).
- `cargo clippy --offline --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`: **đạt** (mã thoát `0`).
- `cargo test --offline --bin zalo-rust -- --test-threads=1`: `259 passed; 1 failed` (`system::appicon::tests::data_dir_respects_xdg_and_home` lỗi sẵn trên Windows do kỳ vọng đường dẫn POSIX `/opt/data`).
