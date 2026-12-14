# Nhật ký thực thi Frontend (GPUI & Docs Site) — Đổi App Icon & Đổi tên thành Zalo Rust (`20261214-01`)

## 1. Tóm tắt phạm vi đã thực hiện
- Thay thế toàn bộ icon app cũ (`Zx`) trên giao diện GPUI và trang web giới thiệu tĩnh `docs/site/` bằng bộ icon mới đã crop sát squircle và tách nền trong suốt.
- Cập nhật tên thương hiệu hiển thị trên toàn bộ màn hình GPUI và trang giới thiệu `docs/site/` sang **Zalo Rust**.

## 2. Danh sách tệp thay đổi

### Giao diện GPUI (`src/app/media_cache.rs`, `src/ui/`)
- [src/app/media_cache.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/app/media_cache.rs#L666-L671): cập nhật `zalux_logo()` nhúng `include_bytes!("../../assets/zalo-rust.png")` (tự động cấp cho 6 điểm render trong UI: header đăng nhập, màn chat trống, sidebar trống, header modal cài đặt, thẻ giới thiệu cài đặt, CSD titlebar Wayland).
- [src/ui/login.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/login.rs#L157): tiêu đề thương hiệu `"Zalux"` → `"Zalo Rust"`.
- [src/ui/mod.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/mod.rs#L726-L730): tiêu đề cửa sổ chính `"Zalux"` / `"Zalux - {me_name}"` → `"Zalo Rust"` / `"Zalo Rust - {me_name}"`.
- [src/ui/rail.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/rail.rs#L252-L256): fallback `display_name` → `"Zalo Rust"`.
- [src/ui/profile.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/profile.rs#L1048): nút `"Thiết lập Zalux"` / `"Zalux Settings"` → `"Thiết lập Zalo Rust"` / `"Zalo Rust Settings"`.
- [src/ui/settings.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/settings.rs): đổi tên hiển thị `"Zalux"` → `"Zalo Rust"` tại tiêu đề modal, thẻ phiên bản, mô tả thông báo/tự khởi động/thu gọn khay, phần riêng tư và disclaimer cuối trang.
- [src/ui/active_call_window.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/active_call_window.rs#L327-L345,L474): tiêu đề `"Zalo Rust Call"` và `app_id: "zalo-rust-active-call"`.
- [src/ui/call_window.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/call_window.rs#L847): `app_id: "zalo-rust-incoming-call"`.

### Trang giới thiệu tĩnh (`docs/site/`)
- **Tài nguyên mới:**
  - [docs/site/assets/favicon.png](file:///d:/VNPT/Source/github.com/zalo-rust/docs/site/assets/favicon.png): thay bằng ảnh `64×64` RGBA PNG từ icon mới.
  - [docs/site/assets/zalo-rust-logo.webp](file:///d:/VNPT/Source/github.com/zalo-rust/docs/site/assets/zalo-rust-logo.webp): thay thế `zalux-logo.webp` bằng ảnh `192×192` RGBA WebP từ icon mới.
- [docs/site/index.html](file:///d:/VNPT/Source/github.com/zalo-rust/docs/site/index.html): cập nhật `<title>`, `<meta description>`, logo header & footer (`./assets/zalo-rust-logo.webp`), bảng so sánh và `alt` mô tả sang `Zalo Rust`.
- [docs/site/app.js](file:///d:/VNPT/Source/github.com/zalo-rust/docs/site/app.js): cập nhật `alt` và mô tả các tab gọi điện / gallery sang `Zalo Rust`.
- Kiểm tra tỷ lệ bo góc: squircle mới có bo góc ~`23.4%` (`120/512`), khớp các container `rounded(px(7..16))` trong GPUI và `.brand-logo` (`border-radius: 10px` trên `36×36`) / `.footer-brand img` (`border-radius: 7px` trên `28×28`) trong [docs/site/styles.css](file:///d:/VNPT/Source/github.com/zalo-rust/docs/site/styles.css), không cắt chữ `RUST`.

## 3. Kiểm chứng
- Đã kiểm tra trực quan `assets/zalo-rust.png`, `docs/site/assets/favicon.png`, `docs/site/assets/zalo-rust-logo.webp` (nền 4 góc trong suốt, không còn viền trắng, dải băng `RUST` và khiên `Z` sắc nét).
- Kiểm tra biên dịch binary GPUI (`cargo check` / `cargo clippy --bin zalo-rust`) bị chặn trên máy Windows hiện tại do `rustc 1.96.0` chưa hỗ trợ tính năng `trim_prefix_suffix` mà crate `gpui-pre-macros v0.3.16` sử dụng.
