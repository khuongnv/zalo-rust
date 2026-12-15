# Kế hoạch triển khai Frontend & Shell — Tuỳ chọn & Trạng thái Tự mở lại sau Update (`20261215-03`)

## 1. Cấu hình `ShellSettings` (`src/system/window_state.rs`)
- Bổ sung trường phi bí mật vào `ShellSettings` (`shell-settings.json`, mặc định `true` qua `#[serde(default = "default_true")]`):
  - `pub auto_restart_after_update: bool`
- Hỗ trợ đọc/ghi qua `update_settings` hiện có trong [window_state.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/window_state.rs).

---

## 2. Giao diện Cài đặt Hệ thống (`src/ui/settings.rs`)
- Trong tab **Hệ thống** (ngay dưới công tắc `"Tự động kiểm tra bản cập nhật"`):
  - Thêm công tắc **"Tự động khởi động lại sau khi tải xong bản cập nhật"** (`auto_restart_after_update`, mặc định Bật), kèm mô tả rõ: *"Khi bấm Cập nhật, ứng dụng sẽ tự cài đặt và mở lại ngay (tạm hoãn nếu đang có cuộc gọi)."*
- Cập nhật mô tả trạng thái `UpdatePhase::Applying(release)`:
  - Hiển thị *"Đang cài đặt vX.Y.Z và tự mở lại ứng dụng…"* để người dùng yên tâm khi cửa sổ cũ đóng xuống để bản mới bật lên.

---

## 3. Nguyên tắc GPUI & Vòng đời thoát (`src/main.rs`)
- Trong handler `AppEvent::QuitApp` ([src/main.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/main.rs#L548-L571)):
  - Gọi `system::single_instance::release_current_guard()` ngay khi thoát để đóng Win32 Mutex/Event hoặc xoá Unix socket trước khi `cx.quit()` / `std::process::exit(0)`, phối hợp với `--wait-pid` ở tiến trình mới nhằm đảm bảo ứng dụng mới luôn mở lại thành công 100%.
