# PROCESS_20261215_06_FRONTEND — Đồng bộ cỡ chữ (font size) toàn bộ Panel UI & nội dung tin nhắn, bổ sung mức Rất lớn / Cực lớn

Thực thi kế hoạch [PLAN_20261215_05_FRONTEND.md](file:///d:/VNPT/Source/github.com/zalo-rust/docs/plans/PLAN_20261215_05_FRONTEND.md).

## Tệp đã thay đổi
- `src/system/window_state.rs`
  - Bổ sung `normalize_font_size(raw: &str)` hỗ trợ chuẩn hoá 5 mức: `"sm"`, `"md"`, `"lg"`, `"xl"`, `"2xl"` cùng các alias tương thích ngược (`small`, `medium`, `large`, `xlarge`, `extra_large`, `extra-large`, `xxl`, `xxlarge`).
  - Cập nhật `ShellSettings::merged_with_patch` và mở rộng unit test `settings_patch_validates_theme_and_font_size`.
- `src/ui/theme.rs`
  - Mở rộng `msg_font_px` thêm `"xl"` (`18.0`) và `"2xl"` (`20.0`).
  - Bổ sung bộ đếm atomic lock-free `UI_FONT_SCALE_X1000` và các helper đồng bộ typography & kích thước panel: `set_ui_font_size`, `ui_font_scale`, `ui_base_font_px`, `scaled_ui_px`, `ui_px`, `sidebar_width_px`, `info_panel_width_px`.
  - Đồng bộ `th.font_size = px(ui_base_font_px())` trong `sync_gpui_component_theme` khi cỡ chữ hoặc chủ đề thay đổi.
  - Bổ sung assertion cho `"xl"`/`"2xl"` trong `msg_font_px_maps_sizes` và test `ui_scale_follows_selected_font_size`.
- `src/ui/mod.rs` & `src/ui/settings.rs`
  - `RootShell` theo dõi `last_font_size` để gọi `theme::set_ui_font_size` và `sync_gpui_component_theme` ngay khi khởi tạo và mỗi khi `shell_settings.font_size` thay đổi; scale cỡ chữ thanh tiêu đề CSD.
  - `apply_shell_patch` trong `settings.rs` cập nhật ngay `set_ui_font_size(&next.font_size)`.
  - Tab Chung (`SettingsModalView::render_general_tab`): đổi nhãn thành `"Cỡ chữ hiển thị"` / `"Display font size"` và mở rộng segmented control lên 5 nút (`Nhỏ`, `Vừa`, `Lớn`, `Rất lớn`, `Cực lớn`), đồng thời nới `seg_wrap`, chiều cao nút `seg_btn` và độ rộng modal Settings theo `ui_font_scale()`.
- `src/ui/common.rs`
  - `render_inline_preview_text`: nới trần `emo_px` từ `18.0` lên `26.0` để emoji xem trước đồng bộ ở cỡ `xl`/`2xl`.
  - Đồng bộ `ui_px(...)` và chiều cao/padding cho `pill_badge`, `count_badge`, `modal_header`, `action_btn`, `toast_banner`.
- `src/ui/sidebar.rs`, `src/ui/chat.rs`, `src/ui/composer.rs`, `src/ui/bubbles.rs`, `src/ui/info.rs`, `src/ui/picker.rs`, `src/ui/menu.rs`, `src/ui/rail.rs`
  - `sidebar.rs`: thay `THREAD_ROW_HEIGHT_PX = 66.0` bằng `thread_row_height_px()` co giãn theo `ui_font_scale()` cho `uniform_list`, `render_thread_row`, `render_strangers_group_row`; dùng `sidebar_width_px(...)`, nới chiều cao hộp tìm kiếm/tab `Ưu tiên`/`Khác`/nút lọc, scale 64 vị trí chữ & dòng xem trước.
  - `composer.rs`: thay cỡ chữ fallback `14.0` của `Textarea` bằng `msg_font_px(&font_size_name)` (và giữ tỉ lệ RTF theo `base_msg_px / 14.0`), scale 28 vị trí `.text_size` và preview trả lời.
  - `bubbles.rs` & `rich.rs`: đồng bộ toàn bộ tên người gửi, giờ gửi, `render_quote_block`, ghi chú hệ thống, rich block (`render_rich_inline`) và scale RTF `run.font_size` theo `base_font_px / 14.0`.
  - `bubbles.rs`, `picker.rs`, `menu.rs`, `info.rs`: dùng chung `sidebar_width_px` và `info_panel_width_px` để tính chiều rộng khung chat, bảng Thông tin và vị trí popover chính xác khi panel giãn theo cỡ chữ.
  - `rail.rs`: giữ bề rộng thanh rail trái `64px` và nới nhẹ badge phụ ở giới hạn an toàn.
- `src/ui/profile_switcher.rs` và các modal/màn hình phụ khác (`active_call_window.rs`, `backup_panel.rs`, `call.rs`, `call_window.rs`, `contact_manager.rs`, `contacts.rs`, `lightbox.rs`, `login.rs`, `modals.rs`, `profile.rs`, `reaction.rs`, `storage_modal.rs`, `zalopc_import_panel.rs`)
  - Đồng bộ tổng cộng ~750+ biểu thức `.text_size(px(...))` / `.line_height(px(...))` sang `ui_px(...)`; nới kích thước tối đa modal `ProfileSwitcherModalView` theo `ui_font_scale()` để thẻ hồ sơ không bị cắt chữ.

## Hiệu năng & Hiển thị
- Đọc hệ số co giãn chữ qua `AtomicU32` (`ui_font_scale`) lock-free O(1), không chặn luồng UI GPUI và không gây rebuild bảng màu thừa khi không đổi cấu hình.

## Kết quả kiểm chứng sau chỉnh sửa cuối
- `cargo check --offline`: đạt (exit `0`).
- `cargo clippy --offline --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`: đạt (exit `0`).
- `cargo test --offline -p zalo-core -p zalo-media`:
  - `zalo-core`: `70 passed; 0 failed` (unittests) + `4 passed; 0 failed` (`crypto_vectors`) + `3 passed; 0 failed; 27 ignored` (`qr_live`).
  - `zalo-media`: `13 passed; 0 failed; 2 ignored`.
- `cargo test --offline -p zalo-app`: `317 passed; 0 failed; 9 ignored`.
- `cargo test --offline --bin zalo-rust -- --test-threads=1`: `261 passed; 1 failed` (`system::appicon::tests::data_dir_respects_xdg_and_home` lỗi nền tảng có sẵn trên Windows kỳ vọng `/opt/data`, nhận `/home/u\.local/share`).
