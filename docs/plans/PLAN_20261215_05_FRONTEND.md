# PLAN_20261215_05_FRONTEND — Đồng bộ cỡ chữ (font size) giữa toàn bộ Panel UI & nội dung tin nhắn, bổ sung mức Lớn hơn

- **Ngày lập:** 2026-12-15
- **Phạm vi:** `src/system/window_state.rs`, `src/ui/theme.rs`, `src/ui/mod.rs`, `src/ui/settings.rs`, `src/ui/common.rs`, `src/ui/sidebar.rs`, `src/ui/chat.rs`, `src/ui/composer.rs`, `src/ui/bubbles.rs`, `src/ui/info.rs`, và các module UI còn lại trong `src/ui/*.rs`.
- **Trạng thái:** Chờ duyệt thực thi (`/process-log`).

---

## 1. Phân tích nguyên nhân & Hiện trạng

1. **Chỉ nội dung tin nhắn chính đọc `shell_settings.font_size`:**
   - Hàm `theme::msg_font_px` (`src/ui/theme.rs:276-282`) hiện chỉ quy đổi 3 mức (`"sm" | "small"` -> `13.0px`, `"lg" | "large"` -> `16.0px`, mặc định `"md"` -> `14.0px`) và **chỉ được gọi tại 1 điểm duy nhất** là `src/ui/bubbles.rs:1334` (nội dung tin nhắn chính).
   - Toàn bộ phần giao diện xung quanh — thanh hội thoại bên trái (`sidebar.rs`), tiêu đề & thanh ghim cuộc trò chuyện (`chat.rs`), ô soạn tin nhắn (`composer.rs` fallback `14.0` tại `line 2777`), panel thông tin phải (`info.rs`), các hộp thoại & popup (`profile_switcher.rs`, `modals.rs`, `settings.rs`, `contacts.rs`, `common.rs`, v.v.) — đang **hardcode `.text_size(px(...))`** (hơn 730 vị trí trên 26 tệp `src/ui/*.rs`).
   - Ngay cả trong `bubbles.rs`, một số thành phần phụ như tên người gửi, thời gian, trích dẫn trả lời (`render_quote_block`), ghi chú hệ thống và thẻ file/link/poll vẫn đang dùng `px(...)` cố định.
2. **Thiếu cỡ chữ lớn hơn:**
   - `ShellSettings::merged_with_patch` (`src/system/window_state.rs:286-292`) hiện chỉ chấp nhận `"sm" | "md" | "lg"`.
   - `SettingsModalView::render_general_tab` (`src/ui/settings.rs:1075-1127`) đang đặt tên là `"Cỡ chữ tin nhắn"` / `"Font size"` và chỉ có 3 nút `Nhỏ` / `Vừa` / `Lớn`.
3. **Các ràng buộc kích thước cố định có nguy cơ cắt chữ khi phóng to:**
   - `src/ui/sidebar.rs:45`: `THREAD_ROW_HEIGHT_PX = 66.0` (dùng trong `uniform_list` ở `line 1444`, `render_thread_row` ở `line 4736`, `render_strangers_group_row` ở `line 4946`) và `SIDEBAR_WIDTH_PX = 320.0` (`line 46`). Nếu chỉ tăng font lên `18px–20px` mà giữ nguyên chiều cao hàng `66px`, dòng tên và dòng xem trước tin nhắn sẽ bị cắt dọc.
   - `src/ui/common.rs:1610`: `render_inline_preview_text` giới hạn kích thước emoji xem trước ở `18.0px`, và `count_badge` (`line 1681`) cố định `17x17px`.
   - `src/ui/settings.rs:502`: `grouped_seg_row` cố định khung segmented control rộng `282.0px`, cần nới hợp lý khi tăng từ 3 lên 5 mức chọn.

---

## 2. Phương án kỹ thuật chi tiết

### 2.1. Mở rộng 5 bậc cỡ chữ & Chuẩn hoá cấu hình (`src/system/window_state.rs`, `src/ui/theme.rs`)

1. **5 mức chuẩn trong `ShellSettings.font_size`:**
   - `"sm"` (`"Nhỏ"` / `"Small"`): `13.0px` (tỉ lệ UI `13.0 / 14.0 ≈ 0.93x`)
   - `"md"` (`"Vừa"` / `"Medium"`, mặc định): `14.0px` (tỉ lệ UI `1.00x`)
   - `"lg"` (`"Lớn"` / `"Large"`): `16.0px` (tỉ lệ UI `16.0 / 14.0 ≈ 1.14x`)
   - `"xl"` (`"Rất lớn"` / `"Extra Large"` — **mới**): `18.0px` (tỉ lệ UI `18.0 / 14.0 ≈ 1.29x`)
   - `"2xl"` (`"Cực lớn"` / `"Huge"` — **mới**): `20.0px` (tỉ lệ UI `20.0 / 14.0 ≈ 1.43x`)
2. **Cập nhật `ShellSettings::merged_with_patch` (`src/system/window_state.rs`):**
   - Chấp nhận `"sm" | "md" | "lg" | "xl" | "2xl"` (kèm chuẩn hoá các alias tương thích như `"small"`, `"medium"`, `"large"`, `"xlarge"`/`"extra_large"`, `"huge"`/`"xxlarge"` -> mã chuẩn tương ứng; vẫn từ chối chuỗi lạ không xác định).
   - Cập nhật unit test `settings_patch_validates_theme_and_font_size` (`src/system/window_state.rs:982-1006`).
3. **API scale Typography tập trung trong `src/ui/theme.rs`:**
   - Dùng `AtomicU32` (`UI_FONT_SCALE_X1000`, mặc định `1000`) tương tự mô hình `SYSTEM_LIGHT_APPEARANCE` / `SYNCED_THEME_STATE` hiện tại của `theme.rs`, cập nhật tức thì qua `set_ui_font_size(&str)`:
     - `pub fn ui_font_scale() -> f32`
     - `pub fn msg_font_px(size: &str) -> f32` (cập nhật hỗ trợ `"xl"` = `18.0`, `"2xl"` = `20.0`, thêm unit test mới)
     - `pub fn scaled_ui_px(base_px: f32) -> f32` (nhân `base_px * ui_font_scale()`, làm tròn bước `0.5px` cho nét rõ, clamp sàn hợp lý tối thiểu `9.5px` để mức `"sm"` không quá nhỏ và trần an toàn theo ngữ cảnh)
     - `pub fn ui_px(base_px: f32) -> gpui::Pixels` (`px(scaled_ui_px(base_px))`)
     - `pub fn sidebar_width_px(viewport_w: f64, compact: bool) -> f32` & `pub fn info_panel_width_px() -> f32` (nới nhẹ bề rộng panel khi chọn `lg`/`xl`/`2xl` nếu `viewport_w` đủ rộng, dùng thống nhất ở `sidebar.rs`, `info.rs`, `bubbles.rs`, `picker.rs`, `menu.rs` để tính `chat_pane_width` khớp nhau 100%).
   - Đồng bộ luôn cỡ chữ nền cho `gpui_component::Theme` (trong `sync_gpui_component_theme` / `sync_ui_font_scale`) để `Input`, `Textarea`, `Tooltip` thuộc `gpui_component` tự động co giãn đồng nhất với các widget tự vẽ.
   - Gọi đồng bộ font scale tại:
     - `RootShell::new` & `RootShell::render` (`src/ui/mod.rs:225, 733`) mỗi khi `shell_settings.font_size` thay đổi.
     - `apply_shell_patch` (`src/ui/settings.rs:75-89`) ngay sau khi người dùng bấm đổi cỡ chữ.
     - `CallWindow` & `ActiveCallWindow` khi render cửa sổ cuộc gọi độc lập.

### 2.2. Cập nhật Cài đặt hiển thị (`src/ui/settings.rs`)

- Đổi nhãn hàng ở `render_general_tab` (`src/ui/settings.rs:1077`) từ `"Cỡ chữ tin nhắn"` / `"Font size"` thành `"Cỡ chữ hiển thị"` / `"Display font size"` để phản ánh đúng phạm vi toàn ứng dụng (panel + tin nhắn).
- Mở rộng độ rộng khung `seg_wrap` trong `grouped_seg_row` (`line 502`, hoặc cho phép độ rộng linh hoạt theo số nút) để hiển thị gọn **5 nút chọn**:
  - `Nhỏ` / `Small` (`"sm"`)
  - `Vừa` / `Medium` (`"md"`)
  - `Lớn` / `Large` (`"lg"`)
  - `Rất lớn` / `XL` (`"xl"`)
  - `Cực lớn` / `2XL` (`"2xl"`)
- Kèm Tooltip hiển thị cỡ px thực tế (vd `13px`, `14px`, `16px`, `18px`, `20px`) khi rê chuột vào từng nút.

### 2.3. Đồng bộ cỡ chữ & bảo toàn bố cục trên toàn bộ `src/ui/`

Thay vì giữ `px(<cố định>)`, chuyển toàn bộ `.text_size(...)` và các hằng số khung nhạy cảm theo 3 nhóm:

1. **Thành phần dùng chung (`src/ui/common.rs`):**
   - `render_inline_preview_text`: gỡ trần `18.0` ở `emo_px` (`line 1610`), nâng theo `(font_px + 2.5).clamp(13.5, 26.0)` để emoji xem trước tỷ lệ thuận với `xl`/`2xl`.
   - `pill_badge`, `count_badge`, `modal_header`, `action_btn`, `toast_banner`: dùng `ui_px(...)` cho chữ và nới chiều cao tối thiểu / padding theo `scaled_ui_px(...)` (vd `count_badge` không cắt số `99+` khi chữ lớn).

2. **Khung chính, Thanh bên, Soạn tin & Tin nhắn:**
   - **Sidebar (`src/ui/sidebar.rs`):**
     - Thay `THREAD_ROW_HEIGHT_PX` cố định (`66.0`) bằng hàm động `thread_row_height_px()` (tỉ lệ theo `ui_font_scale()`, khoảng `66px` ở `md`, `72px` ở `lg`, `79px` ở `xl`, `86px` ở `2xl`) cho cả `uniform_list`, `render_thread_row`, `render_strangers_group_row`.
     - Chuyển toàn bộ 64 vị trí `.text_size(px(...))` và tham số `12.5` trong `render_inline_preview_text` (`line 4650`) sang `ui_px(...)` / `scaled_ui_px(12.5)`.
     - Nới nhẹ kích thước thanh tìm kiếm, các tab `Ưu tiên / Khác / Phân loại` và chiều rộng sidebar trên màn hình lớn để tránh cắt chữ.
   - **Header & Khung chat (`src/ui/chat.rs`, `src/ui/mod.rs`, `src/ui/rail.rs`):**
     - Scale toàn bộ tiêu đề cuộc trò chuyện (`14.5`), dòng trạng thái (`11.5`), thanh ghim, ô tìm trong hội thoại, kết quả tìm kiếm, empty state và FAB xuống cuối.
     - Giữ bề rộng thanh `rail.rs` ở `64px` (chỉ scale nhẹ badge đếm chưa đọc trong phạm vi an toàn để không phá vỡ cột icon trái).
   - **Ô soạn tin (`src/ui/composer.rs`):**
     - Thay giá trị mặc định `14.0` tại `line 2777` bằng `msg_font_px(&s.shell_settings.font_size)` (trừ khi đoạn văn bản đang áp dụng định dạng RTF `font_size` riêng).
     - Scale `line_height`, thanh định dạng `Aa`, thanh xem trước trả lời, popup `@mention`, `:emoji:`, gợi ý sticker và dòng gợi ý phím tắt (29 vị trí).
   - **Bong bóng tin nhắn (`src/ui/bubbles.rs`):**
     - Giữ `msg_font_px` cho văn bản chính, đồng thời áp dụng `ui_px(...)` cho tên người gửi nhóm, giờ gửi, `render_quote_block`, nhãn thời gian/ngày hệ thống, thẻ file/link/call/poll/location/voice và số đếm reaction (69 vị trí) để mọi chi tiết trong luồng chat đồng điệu với cỡ chữ tin nhắn và panel.
     - Khi tin nhắn có RTF `run.font_size` (`line 5700`), giữ tương đối theo tỉ lệ cỡ chữ nền nếu cần hoặc tối thiểu không nhỏ hơn base font khi người dùng chọn `xl`/`2xl`.
   - **Panel Thông tin & Danh bạ (`src/ui/info.rs`, `src/ui/contacts.rs`):**
     - Chuyển toàn bộ `.text_size(px(...))` (78 vị trí ở `info.rs`, 46 ở `contacts.rs`) sang `ui_px(...)`.
     - Kiểm tra các hàng tuỳ chọn / nút hành động / danh sách thành viên để tự giãn chiều cao thay vì kẹt `h(px(...))` cứng.

3. **Các Modal, Switcher, Picker & Cửa sổ phụ:**
   - Áp dụng `ui_px(...)` nhất quán cho toàn bộ các module còn lại: `profile_switcher.rs` (23), `modals.rs` (54), `settings.rs` (76), `backup_panel.rs` (48), `storage_modal.rs` (33), `active_call_window.rs` (29), `picker.rs` (26), `rich.rs` (25), `contact_manager.rs` (24), `call.rs` (22), `menu.rs` (21), `zalopc_import_panel.rs` (17), `profile.rs` (16), `lightbox.rs` (14), `login.rs` (12), `call_window.rs` (8), `reaction.rs` (2).
   - Kiểm tra riêng hộp thoại **Đa tài khoản (`profile_switcher.rs`)** và **Cài đặt (`settings.rs`)**: tăng nhẹ độ rộng max modal theo `ui_font_scale()` (có kẹp theo viewport để không tràn màn hình nhỏ) nhằm đảm bảo chữ tiếng Việt ở mức `xl`/`2xl` vẫn hiển thị trọn vẹn bên cạnh các nút hành động.
   - Kiểm tra đồng bộ `Input` của `gpui_component` across các modal/panel để ô nhập tìm kiếm và ô nhập liệu thay đổi cỡ chữ cùng nhãn xung quanh.

---

## 3. Kế hoạch kiểm thử & Xác minh sau thực thi

1. **Unit tests:**
   - `cargo test -p zalo-app`
   - `cargo test --bin zalo-rust`:
     - Bổ sung test trong `src/ui/theme.rs` kiểm tra đủ 5 mức `"sm" | "md" | "lg" | "xl" | "2xl"` (và alias) cho `msg_font_px` và `scaled_ui_px`.
     - Cập nhật test `settings_patch_validates_theme_and_font_size` trong `src/system/window_state.rs` cho `"xl"`, `"2xl"`.
2. **Kiểm tra biên dịch & lint theo `AGENTS.md`:**
   - `cargo check`
   - `cargo clippy --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`
3. **Kiểm tra trực quan (Manual UI verification checklist khi chạy thử app):**
   - Đổi qua lại cả 5 mức (`Nhỏ` -> `Vừa` -> `Lớn` -> `Rất lớn` -> `Cực lớn`) trong **Cài đặt > Chung**: kiểm tra panel trái (`SidebarView`), tiêu đề chat (`ChatPaneView`), ô nhập tin (`ComposerView`), khung chat (`bubbles`), panel Thông tin (`InfoPanelView`), và popup Đa tài khoản (`ProfileSwitcherModalView`) đổi kích thước đồng bộ ngay lập tức mà không cần khởi động lại app.
   - Kiểm tra ở mức `Rất lớn` (`18px`) và `Cực lớn` (`20px`): danh sách hội thoại không bị cắt chữ dọc ở đáy hàng, nút tab & badge chưa đọc không tràn biên, nội dung modal có thanh cuộn và nút bấm đầy đủ.
