# PROCESS_20261215_05_FRONTEND — Giao diện Ẩn cửa sổ, Danh sách Profile kèm Badge trên Left Rail, Đồng bộ Danh bạ & Relog/Xoá Profile

Thực thi kế hoạch [PLAN_20261215_04_FRONTEND.md](file:///d:/VNPT/Source/github.com/zalo-rust/docs/plans/PLAN_20261215_04_FRONTEND.md).

## Tệp đã thay đổi
- `src/app/types.rs` & `src/app/store.rs`
  - Thêm `AppEvent::HideMainWindow` và `AppEvent::RelogProfile`.
  - Thêm `rail_profiles`, `main_window_visible`, `contacts_syncing`, `contacts_sync_summary` vào `AppStore`; cập nhật `sync_unread_badge()` đẩy bộ đếm unread/notification và trạng thái ẩn/hiện sang `api::update_current_profile_runtime_badge(...)` trên luồng nền.
- `src/main.rs` & `src/ui/mod.rs`
  - Xử lý `AppEvent::HideMainWindow` (ẩn cửa sổ xuống nền bằng `remove_window()` mà không thoát tiến trình ngay cả khi tắt `minimize_to_tray`), `AppEvent::RelogProfile` (đăng xuất giữ lịch sử + mở màn QR), và dọn runtime badge khi thoát app.
  - Khởi động `app::events::start_rail_profile_poller` (làm mới mỗi 4s trạng thái running/hidden & số thông báo của các hồ sơ khi cửa sổ đang hiển thị).
- `src/system/notification.rs`
  - Thêm `notify_session_expired(lang)` bắn thông báo hệ thống đa nền tảng (click mở lại cửa sổ QR) khi tài khoản bị đẩy đăng xuất từ xa hoặc hết hạn.
- `src/app/events.rs` & `src/app/call_actions.rs`
  - Cập nhật `reset_session`: dừng audio preview, xoá nhãn tray/notification, gọi `close_overlay_modals()`, dọn `friends`, `incoming_reqs`, `sent_reqs`, `notifications`.
  - Cập nhật `"session-expired"`, `"data-wiped" | "logged-out"`, `"contacts-synced"`, `"sync-pending-reminder"`, và `"hide-main"` / `"relog-profile"` trong `handle_system_event`.
  - Thêm `switch_profile_window`, `refresh_rail_profiles_now`, `logout_with_wipe`, `sync_contacts_only_now`.
- `src/ui/rail.rs`
  - Hiển thị dải avatar các profile khác ngay trên thanh trái `main-rail` kèm chấm trạng thái (xanh lá = đang mở, hổ phách = đang ẩn, xám = đã đóng), huy hiệu pill đỏ `count_badge` tổng tin nhắn & thông báo chưa đọc (`99+`), tooltip chi tiết, và click mở/khôi phục cửa sổ (tự ẩn cửa sổ hiện tại nếu bật `auto_hide_on_profile_switch`).
  - Thêm nút **Ẩn cửa sổ** (`rail-btn-hide-win`) ở khu vực dưới `main-rail`.
- `src/ui/sidebar.rs` & `src/ui/settings.rs`
  - Tab Danh bạ (`render_contacts_sidebar`): nút làm mới gọi `sync_contacts_only_now`, thêm nút **"Đồng bộ tin nhắn & danh bạ ĐT"** bên dưới nút Tạo nhóm mới.
  - Tab Chung (`SettingsModalView`): thêm thẻ **"Đồng bộ với điện thoại"** (nút **Danh bạ** + **Tin nhắn**).
  - Tab Hệ thống (`SettingsModalView`): thêm công tắc **"Tự ẩn cửa sổ khi chuyển hồ sơ khác"**.
  - Modal Đồng bộ (`render_sync_modal`): hiển thị dòng tóm tắt kết quả đồng bộ danh bạ và nút **"Đồng bộ danh bạ"** độc lập.
- `src/ui/profile_switcher.rs`
  - Thêm công tắc bật/tắt `auto_hide_on_profile_switch` ngay trong modal Đa tài khoản.
  - Mỗi dòng hồ sơ hiển thị trạng thái *"Cửa sổ này" / "Đang mở" / "Đang ẩn" / "Đã đóng"*, badge số thông báo chưa đọc, nút **Ẩn cửa sổ** (`prof-hide-{i}`), nút **Đăng nhập lại** (`prof-relog-{i}` với lựa chọn giữ lịch sử hoặc xoá sạch & quét QR mới), và cho phép **Xoá hồ sơ phụ** kể cả khi cửa sổ phụ đang mở (`prof-del-{i}`).

## Kết quả kiểm chứng sau chỉnh sửa cuối
- `cargo check --offline`: đạt (exit `0`).
- `cargo clippy --offline --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`: đạt (exit `0`).
- `cargo test --offline -p zalo-app`: `317 passed; 0 failed; 9 ignored`.
- `cargo test --offline --bin zalo-rust -- --test-threads=1`: `260 passed; 1 failed` (`system::appicon::tests::data_dir_respects_xdg_and_home` lỗi có sẵn trên Windows kỳ vọng `/opt/data`).
