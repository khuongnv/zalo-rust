# PLAN_20261215_04_FRONTEND — Giao diện Đồng bộ Thủ công (Tin nhắn + Danh bạ), Thông báo Đẩy Logout & Xoá/Relog Profile

## Mục tiêu
Cập nhật giao diện GPUI (`src/ui/`, `src/app/`, `src/system/`) đồng bộ với kế hoạch Backend `PLAN_20261215_04_BACKEND.md`:
1. Hiển thị rõ trạng thái và xử lý giao diện khi bị đẩy logout (kể cả khi app đang mở modal hoặc ẩn xuống khay hệ thống).
2. Đặt nút & hộp thoại **Đồng bộ thủ công với điện thoại (Tin nhắn + Danh bạ)** tại các vị trí dễ thấy (Sidebar Danh bạ, Cài đặt, Modal Đồng bộ).
3. Bổ sung cơ chế **Ẩn cửa sổ** (`HideMainWindow`) và hiển thị **danh sách avatar các Profile trên thanh Left Sidebar (`main-rail`)** của các cửa sổ đang mở, kèm huy hiệu số lượng thông báo/tin nhắn chưa đọc và bấm để mở/khôi phục cửa sổ profile tương ứng.
4. Bổ sung các nút **Đăng nhập lại (Relog)**, **Ẩn/Mở cửa sổ**, **Xoá dữ liệu / Xoá hồ sơ** hoàn chỉnh trên màn hình **Đa tài khoản / Hồ sơ (`ProfileSwitcherModalView`)**.

---

## 1. Xử lý UI khi bị đẩy Logout nhưng App chưa thoát
- **Tập tin tác động:** `src/app/events.rs`, `src/ui/login.rs`, `src/app/store.rs`, `src/system/notification.rs`
- **Thay đổi chi tiết:**
  1. **Đóng sạch mọi lớp giao diện đang mở (`src/app/events.rs`):**
     - Trong `reset_session(store, cx)`: gọi `s.close_overlay_modals()`, dọn sạch `s.threads`, `s.messages`, `s.friends`, `s.incoming_reqs`, `s.sent_reqs`, `s.notifications`, cập nhật badge khay hệ thống về `0` và xoá `tray::set_account_label("")` + `notification::set_account_label("")`.
     - Trong nhánh `"session-expired"`: gọi `reset_session`, đặt banner lý do rõ ràng trên màn hình đăng nhập (trạng thái `s.qr_msg` / `s.qr_err = true` cảnh báo *"Phiên Zalo đã bị đăng xuất từ điện thoại hoặc hết hạn. Vui lòng quét mã QR để đăng nhập lại."*) trước khi tự động tải QR mới.
  2. **Đánh thức / thông báo nếu cửa sổ đang thu gọn ở khay hệ thống (`src/app/events.rs` & `src/system/notification.rs`):**
     - Khi nhận `"session-expired"`, nếu app đang chạy nền không focus, phát một thông báo hệ thống ngắn qua `system::notification` để người dùng biết tài khoản (hoặc hồ sơ `[label]`) vừa bị đẩy đăng xuất, tránh tình trạng app vẫn nằm im dưới tray mà tin nhắn không cập nhật nữa.
  3. **Kiểm tra khả năng thoát/đóng ở màn hình Login (`src/ui/login.rs` & `src/ui/mod.rs`):**
     - Ở trạng thái `!logged_in`, vẫn giữ đầy đủ toast, nút mở Quản lý hồ sơ / Đa tài khoản, Xem bản sao lưu, và phím tắt / nút đóng cửa sổ nhất quán.

---

## 2. Giao diện Đồng bộ thủ công với điện thoại (Tin nhắn + Danh bạ)
- **Tập tin tác động:** `src/app/store.rs`, `src/app/call_actions.rs`, `src/app/events.rs`, `src/ui/sidebar.rs`, `src/ui/settings.rs`, `src/ui/mod.rs`
- **Thay đổi chi tiết:**
  1. **Trạng thái danh bạ & đồng bộ trên `AppStore` (`src/app/store.rs`):**
     - Bổ sung trường nhẹ trong `AppStore` (hoặc `SyncProgress`):
       - `contacts_syncing: bool`
       - `contacts_sync_summary: String` (vd. *"142 bạn bè · 28 nhóm"*)
       - Lắng nghe sự kiện `"contacts-synced"` trong `src/app/events.rs` để cập nhật ngay `s.friends`, `s.incoming_reqs`, `s.sent_reqs`, `s.threads` và toast thông báo.
  2. **Điểm truy cập dễ thấy tại Tab Danh bạ (`src/ui/sidebar.rs`):**
     - Trong `render_contacts_sidebar`:
       - Giữ nút làm mới nhanh trên tiêu đề header nhưng gắn hành động **Đồng bộ danh bạ & nhóm (`sync_contacts_with_phone`)** kèm tooltip *"Đồng bộ danh bạ & nhóm với điện thoại"*.
       - Thêm nút rõ ràng **"Đồng bộ tin nhắn & danh bạ với điện thoại"** ngay dưới nút *"Tạo nhóm mới"* (hoặc thanh thao tác phụ ở sidebar Danh bạ) để người dùng vào Danh bạ là thấy ngay tuỳ chọn đồng bộ với điện thoại.
  3. **Điểm truy cập trong Cài đặt (`src/ui/settings.rs`):**
     - Trong tab **Chung** (`render_general_tab`) hoặc một mục gọn ngay dưới phần Lưu trữ/Dữ liệu: thêm dòng **"Đồng bộ với điện thoại"** với 2 nút gọn: **"Đồng bộ danh bạ"** và **"Mở đồng bộ tin nhắn"**.
  4. **Nâng cấp Modal Đồng bộ (`render_sync_modal` trong `src/ui/settings.rs`):**
     - Cập nhật 4 bước tiến trình trực quan:
       1. *Danh bạ & Nhóm* → 2. *Xác nhận ĐT* → 3. *Chuẩn bị* → 4. *Đang tải tin*
     - Hiển thị thêm thẻ tóm tắt kết quả đồng bộ danh bạ (`contacts_sync_summary`).
     - Bổ sung nút **"Đồng bộ danh bạ"** (chỉ đồng bộ bạn bè, nhóm, tên gợi nhớ, lời mời) bên cạnh **"Bắt đầu đồng bộ"** (đồng bộ cả danh bạ + tin nhắn mới) và **"Đồng bộ lại toàn bộ"**.

---

## 3. Ẩn cửa sổ & Danh sách Profile trên Left Sidebar (`src/ui/rail.rs`, `src/main.rs`, `src/app/`)
1. **Cơ chế Ẩn cửa sổ chạy nền (`AppEvent::HideMainWindow` trong `src/main.rs` & `src/app/types.rs`):**
   - Bổ sung biến thể `AppEvent::HideMainWindow`: khi kích hoạt, lưu hình học cửa sổ hiện tại (nếu đang đăng nhập), gọi `window.remove_window()` để ẩn cửa sổ chính **không thoát tiến trình** (ngay cả khi `minimize_to_tray` dành cho nút X đang tắt — vẫn giữ Tokio, WebSocket, thông báo và cập nhật `profile-badges/<id>.json` chạy nền bình thường), đồng thời ghi `window_visible = false` vào `profile-badges/<id>.json`.
   - Cập nhật vòng đời `main.rs`: không gọi `cx.quit()` khi cửa sổ đóng do `HideMainWindow` (phân biệt bằng cờ `hidden_in_background` hoặc kiểm tra `system::tray_available()` / multi-profile background), để bất kỳ lúc nào bấm lại vào avatar của hồ sơ này từ một cửa sổ khác (hoặc khay hệ thống) thì `AppEvent::FocusMainWindow` mở lại cửa sổ ngay lập tức.
   - Bổ sung nút thao tác nhanh **"Ẩn cửa sổ"** (icon mắt/thu gọn gọn nhẹ trên phần dưới `main-rail`, cạnh nút Đa tài khoản hoặc trên thẻ profile trong `ProfileSwitcherModalView`) để người dùng ẩn bớt cửa sổ hiện tại khi chỉ muốn giữ một cửa sổ trên màn hình.
2. **Hiển thị danh sách Profile trên thanh Left Sidebar (`src/ui/rail.rs` & `src/app/store.rs`):**
   - Trong `AppStore`: thêm `rail_profiles: Vec<api::RailProfileItem>` (chứa `id`, `label`, `display_name`, `avatar_url`, `is_current`, `running`, `window_visible`, `unread_count`, `notif_count`), được làm mới định kỳ nền (mỗi ~3–4s hoặc khi mở/focus cửa sổ, thay đổi unread) qua `spawn_bg` — không bao giờ đọc file trên luồng UI.
   - Trong `render_rail` (`src/ui/rail.rs`, ngay phía trên `btn_accounts` và `btn_settings` ở khu vực dưới thanh 64px, trong khung cuộn gọn nếu có nhiều hồ sơ):
     - Hiển thị avatar tròn (`34×34`) cho **các hồ sơ còn lại** (hoặc hiển thị toàn bộ danh sách với hồ sơ hiện tại được viền sáng phân biệt, ưu tiên gọn gàng trên màn hình thấp).
     - Chấm trạng thái nhỏ ở góc dưới-phải avatar: xanh lá nếu hồ sơ đang chạy & mở cửa sổ, xám/hổ phách nhạt nếu đang ẩn cửa sổ, ẩn/viền mờ nếu đã đóng.
     - **Huy hiệu số lượng thông báo/tin nhắn chưa đọc (`total_badge = unread_count + notif_count`):** nếu `> 0`, hiển thị pill đỏ `count_badge` góc trên-phải avatar (vd. `3`, `12`, `99+`) giống hệt quy chuẩn huy hiệu trên tab Tin nhắn/Thông báo của `main-rail`.
     - **Hành vi khi Click:**
       - Click vào avatar một profile khác → gọi `api::launch_profile(id)` (sẽ mở tiến trình mới nếu đang đóng, hoặc gửi tín hiệu `SHOW` qua single-instance IPC để nổi/khôi phục cửa sổ dù cửa sổ đó vừa bị ẩn!).
       - Nếu tuỳ chọn `shell_settings.auto_hide_on_profile_switch` đang bật → sau khi kích hoạt cửa sổ đích thành công, tự phát `AppEvent::HideMainWindow` để ẩn cửa sổ hiện tại (tạo trải nghiệm chuyển 1-cửa-sổ mượt mà nhưng giữ mọi tài khoản khác chạy nền + hiển thị badge trên thanh bên).
     - **Tooltip rõ ràng** khi di chuột vào avatar: `"Tên hiển thị (Nhãn hồ sơ) · Đang chạy / Đang ẩn / Đã đóng · N tin/thông báo chưa đọc — Bấm để mở cửa sổ"`.

---

## 4. Hoàn thiện Modal Đa tài khoản / Profile: Ẩn, Xoá & Đăng nhập lại (Relog)
- **Tập tin tác động:** `src/ui/profile_switcher.rs`, `src/app/events.rs`, `src/app/store.rs`
- **Hiện trạng trong `src/ui/profile_switcher.rs`:**
  - Hiện chỉ có nút *Mở song song / Nổi cửa sổ*, *Đổi tên*, và *Xoá* (nhưng nút *Xoá* bị ẩn khi `!is_default && !st.running` khiến profile đang mở không xoá được và không có nút *Đăng nhập lại* hay *Ẩn cửa sổ*).
- **Thay đổi chi tiết trên từng dòng hồ sơ trong `ProfileSwitcherModalView`:**
  1. **Tuỳ chọn chuyển đổi mượt:** Thêm công tắc nhỏ ở đầu/cuối modal: *"Tự ẩn cửa sổ hiện tại khi chuyển sang hồ sơ khác"* (`auto_hide_on_profile_switch`).
  2. **Hồ sơ hiện tại (`st.is_current`):**
     - Nút **"Ẩn cửa sổ"**: phát `AppEvent::HideMainWindow` để ẩn cửa sổ này xuống nền (tiếp tục nhận tin & báo số lượng thông báo lên avatar ở các cửa sổ còn lại).
     - Nút **"Đăng nhập lại"** (`prof-relog-{i}`): hiển thị hộp xác nhận gọn trên dòng đó với 2 lựa chọn rõ ràng:
       - *"Đăng nhập lại (giữ lịch sử chat)"* → `logout(false)` + hiện màn hình QR.
       - *"Xoá dữ liệu & quét QR mới"* → `logout(true)` + hiện màn hình QR (dùng được cho cả hồ sơ `"default"` lẫn hồ sơ phụ).
  3. **Hồ sơ khác đã đóng (`!st.is_current && !st.running`):**
     - Nút **"Mở song song"** + nút **"Đăng nhập lại"** (`prof-relog-{i}`): xoá phiên cũ (`session.json` + metadata UID) và tự mở cửa sổ hồ sơ đó ở màn hình quét QR mới.
     - Giữ nút **Xoá** (`prof-del-{i}`, cho hồ sơ phụ) kèm xác nhận xoá sạch thư mục `profiles/<id>/`.
  4. **Hồ sơ phụ đang mở / đang ẩn (`!st.is_current && st.running`):**
     - Hiện badge trạng thái phân biệt *"Đang mở"* / *"Đang ẩn"* + số lượng thông báo chưa đọc nếu có; nút chính *"Mở / Nổi cửa sổ"* gửi `SHOW`.
     - Nút **"Ẩn cửa sổ"** (nếu đang hiện) gửi `HIDE` tới tiến trình đó.
     - Nút **"Đăng nhập lại"** (`prof-relog-{i}`): gửi lệnh IPC `RELOG` tới cửa sổ đó và đưa cửa sổ lên trước ở màn hình QR.
     - Nút **Xoá** (`prof-del-{i}`): hộp xác nhận giải thích *"Sẽ đóng cửa sổ hồ sơ này và xoá toàn bộ dữ liệu cục bộ?"* → khi xác nhận, gửi lệnh IPC `QUIT`, chờ cửa sổ đó đóng hẳn rồi xoá sạch `profiles/<id>/` mà không bị lỗi kẹt file đang mở trên Windows.
  5. **Giữ gọn layout card (theme / palette / font):**
     - Dùng cùng hệ `pal.surface`, `pal.surface2`, `pal.danger`, `pal.accent` và biểu tượng SVG hiện có (`IconKind::RotateCw`, `IconKind::Trash`, `IconKind::Edit`, `IconKind::User`, `IconKind::EyeOff` / `IconKind::Minus`) để thẻ profile gọn, không tràn ngang ở chiều rộng modal `480–560px`.

---

## Kiểm chứng Frontend & Quy chuẩn
- Không gọi thao tác file/SQLite/HTTP đồng bộ trên luồng UI chính; toàn bộ thao tác xoá/relog profile và đồng bộ danh bạ chạy qua `spawn_bg` / `tokio::task::spawn_blocking`.
- Không tạo/giữ closure `store.read`/`store.update` lồng nhau bên trong `store.update`.
- Kiểm thử UI state / i18n / clippy và build đầy đủ qua cổng kiểm thử sau khi triển khai ở pha `/process-log`.
