# PROCESS_20261215_05_BACKEND — Xử lý đẩy Logout, Đồng bộ thủ công (Tin nhắn + Danh bạ), Badge & IPC Profile (`SHOW/HIDE/RELOG/QUIT`)

Thực thi kế hoạch [PLAN_20261215_04_BACKEND.md](file:///d:/VNPT/Source/github.com/zalo-rust/docs/plans/PLAN_20261215_04_BACKEND.md) cùng bản vá [FIX_20261215_01_FRONTEND.md](file:///d:/VNPT/Source/github.com/zalo-rust/docs/fixes/FIX_20261215_01_FRONTEND.md).

## Tệp đã thay đổi
- `crates/zalo-app/src/session.rs`
  - Thêm `AppCore::is_auth_invalidated_error_msg` và `AppCore::check_auth_error_async` nhận diện mã lỗi `600` / HTTP `401` / `403` để tự xác thực hoặc kích hoạt `force_logout()`.
  - Chuẩn hoá `force_logout()`: kiểm tra & xoá `uid`/`secret_key` nguyên tử chống phát trùng `session-expired`, dọn `next_qr_generation()`, `reset_account_caches()`, `clear_profile_session_meta(...)`, và xoá `session.json` + chuyển DB về rỗng.
  - Theo dõi `initial_sync_pending = "1"` khi `complete_login()` bật `auto_sync`, và phát `"sync-pending-reminder"` khi `session_status()` khôi phục một phiên chưa hoàn tất đồng bộ đầu.
  - Thêm unit test `auth_invalidated_error_detection_and_idempotent_force_logout`.
- `crates/zalo-app/src/live.rs`
  - Giảm `MAX_CONSECUTIVE_WS_FAILURES_BEFORE_VALIDATE` từ `3` xuống `2`.
  - Mở rộng `is_session_expired` bắt thêm `/data/error_code == 600` và `cmd == 3000`.
  - Cập nhật unit test `session_expired_only_on_code_600`.
- `crates/zalo-app/src/chat.rs`
  - Trong `fetch_friends_raw`, kiểm tra lỗi auth (`check_auth_error_async`) thay vì fallback cache cũ khi phiên đã bị đẩy ra.
  - Thêm `AppCore::sync_contacts_and_groups(&self)`: ép làm mới `friends_list_refresh(true)` (bỏ qua cache 30s), `get_aliases()`, `friend_requests_incoming()`, `friend_requests_sent()`, `threads()` (bao gồm nhóm `getlg/v4`, `getlg/v3`), lưu tên/alias vào SQLite và phát sự kiện `"contacts-synced"`.
- `crates/zalo-app/src/sync.rs`
  - Xoá cờ `initial_sync_pending = "0"` khi `initial_sync_done` được ghi (`"1"` hoặc `"skipped"`).
- `crates/zalo-app/src/profiles.rs`
  - Thêm `clear_profile_session_only`, `ProfileRuntimeBadge`, `write_profile_runtime_badge`, `remove_profile_runtime_badge`, `list_profile_runtime_badges` tại `<base_data_dir>/profile-badges/<id>.json` (chỉ lưu số đếm & trạng thái cửa sổ, không chứa bí mật).
  - Cập nhật `delete_profile` để dọn thêm file badge.
  - Thêm unit test `profile_runtime_badge_and_clear_session_only_work`.
- `src/system/window_state.rs`
  - Thêm `ShellSettings::auto_hide_on_profile_switch` (mặc định `false`) vào whitelist patch & cập nhật unit test `shell_settings_serde_json_roundtrip_keeps_keys` (`33` khoá).
- `src/system/tray.rs` & `src/system/single_instance.rs`
  - Thêm `InstanceCommand { Show, Hide, Relog, Quit }`, `parse_instance_command`, `send_profile_command` hỗ trợ cả Unix domain socket và Windows (`.profile-cmd` + Named Event) cùng `request_hide_main`, `request_relog_profile`, `request_quit_app`.
  - Thêm unit test `parse_instance_command_recognizes_show_hide_relog_quit`.
- `src/api.rs`
  - Mở rộng `ProfileStatus` thêm `window_visible`, `unread_count`, `notif_count` từ `list_profile_runtime_badges`.
  - Thêm `update_current_profile_runtime_badge`, `remove_current_profile_runtime_badge`, `hide_profile_window`, `relog_profile`, cập nhật `launch_profile` (tái kích hoạt cửa sổ đang mở/ẩn qua `InstanceCommand::Show`) và `delete_profile` (gửi `QUIT` + chờ tiến trình tắt tối đa 5s trước khi xoá thư mục hồ sơ phụ).
  - Thêm `sync_contacts_now()` và kích hoạt đồng bộ danh bạ song song trong `sync_start()` / `sync_start_full()`.

## Kết quả kiểm chứng sau chỉnh sửa cuối
Chạy dưới môi trường MSVC x64 (`vcvars64.bat`) + CMake + Strawberry Perl + NASM (`--offline`):
- `cargo check --offline`: thoát `0` (đạt).
- `cargo clippy --offline --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`: thoát `0` (đạt).
- `cargo test --offline -p zalo-app`: `317 passed; 0 failed; 9 ignored`.
- `cargo test --offline -p zalo-core`: `70` lib + `4` `crypto_vectors` + `3` `qr_live` passed; `0 failed; 27 ignored`.
- `cargo test --offline -p zalo-media`: `13 passed; 0 failed; 2 ignored`.
- `cargo test --offline --bin zalo-rust -- --test-threads=1`: `260 passed; 1 failed` (`system::appicon::tests::data_dir_respects_xdg_and_home` — lỗi có sẵn trên Windows kỳ vọng `/opt/data`).
