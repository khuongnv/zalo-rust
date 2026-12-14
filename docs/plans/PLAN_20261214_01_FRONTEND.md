# Kế hoạch triển khai Frontend (GPUI & Docs Site) — Thay thế App Icon Zalux (`20261214-01`)

## 1. Bối cảnh & Hiện trạng thực tế

### 1.1. Giao diện ứng dụng GPUI (`src/ui/`, `src/app/media_cache.rs`)
Logo ứng dụng trong giao diện GPUI được nạp một lần từ [`media_cache::zalux_logo()`](file:///d:/VNPT/Source/github.com/zalo-rust/src/app/media_cache.rs#L666-L671):
- Đọc trực tiếp `include_bytes!("../../assets/zalux.png")` qua `decode_bytes_to_render_image(..., 0)`.
- Được hiển thị tại 3 vị trí giao diện:
  1. [src/ui/settings.rs#L2452-L2464](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/settings.rs#L2452-L2464): thẻ Giới thiệu trong Cài đặt (`40×40` px, `rounded(px(10.0))`, `ObjectFit::Cover`).
  2. [src/ui/settings.rs#L3728-L3734](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/settings.rs#L3728-L3734): header modal Cài đặt (`28×28` px, `rounded(px(7.0))`, `ObjectFit::Cover`).
  3. [src/ui/sidebar.rs#L5105-L5111](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/sidebar.rs#L5105-L5111): trạng thái danh sách hội thoại rỗng trên sidebar (`44×44` px, `rounded(px(11.0))`, `ObjectFit::Cover`, `opacity(0.8)`).
- Lưu ý hiển thị: Icon mới có dải băng `RUST` sát cạnh góc trên bên phải. Nếu `assets/zalux.png` được crop sát squircle và 4 góc được tách nền trong suốt khớp bo góc (~25%), `rounded(px(7/10/11))` sẽ khớp đường cong squircle mà không cắt lẹm chữ `RUST`; cần kiểm tra trực quan khi chạy thử (hoặc điều chỉnh `rounded` nếu bo góc GPUI cắt vào chữ).

### 1.2. Trang giới thiệu tĩnh (`docs/site/`)
Trang web giới thiệu hiện vẫn dùng bộ icon `Zx` cũ tại 2 tệp asset riêng:
- `docs/site/assets/favicon.png`: PNG `64×64` RGBA (`5,160` bytes), nền góc trong suốt, icon `Zx` cũ — được tham chiếu tại [docs/site/index.html#L9](file:///d:/VNPT/Source/github.com/zalo-rust/docs/site/index.html#L9).
- `docs/site/assets/zalux-logo.webp`: WebP `192×192` RGBA (`6,988` bytes), icon `Zx` cũ — được tham chiếu tại:
  - Header navbar: [docs/site/index.html#L21](file:///d:/VNPT/Source/github.com/zalo-rust/docs/site/index.html#L21) (`36×36`, class `.brand-logo` tại [docs/site/styles.css#L106-L111](file:///d:/VNPT/Source/github.com/zalo-rust/docs/site/styles.css#L106-L111) với `border-radius: 10px`).
  - Footer: [docs/site/index.html#L629](file:///d:/VNPT/Source/github.com/zalo-rust/docs/site/index.html#L629) (`28×28`, selector `.footer-brand img` tại [docs/site/styles.css#L1524-L1528](file:///d:/VNPT/Source/github.com/zalo-rust/docs/site/styles.css#L1524-L1528) với `border-radius: 7px`).

---

## 2. Kế hoạch thay đổi chi tiết

### 2.1. Cập nhật tài nguyên giao diện web (`docs/site/assets/`)
1. Thay thế `docs/site/assets/favicon.png` bằng phiên bản `64×64` RGBA PNG sinh từ icon mới đã crop & tách nền trong suốt (từ cùng nguồn sạch với `assets/zalux.png`).
2. Thay thế `docs/site/assets/zalux-logo.webp` bằng phiên bản `192×192` RGBA WebP (chất lượng cao, giữ kênh alpha) sinh từ icon mới đã crop & tách nền trong suốt.
3. Kiểm tra lại [docs/site/styles.css#L106-L111](file:///d:/VNPT/Source/github.com/zalo-rust/docs/site/styles.css#L106-L111) và [docs/site/styles.css#L1524-L1528](file:///d:/VNPT/Source/github.com/zalo-rust/docs/site/styles.css#L1524-L1528): vì ảnh mới tự mang bo góc trong suốt sẵn, `border-radius: 10px` / `7px` cần được đối chiếu trực quan để đảm bảo không cắt chữ `RUST` hoặc tạo viền mờ ở góc.

### 2.2. Kiểm tra hiển thị trong GPUI (`src/ui/`)
1. Sau khi `assets/zalux.png` được thay mới (kế hoạch `PLAN_20261214_01_BACKEND.md`), [`media_cache::zalux_logo()`](file:///d:/VNPT/Source/github.com/zalo-rust/src/app/media_cache.rs#L666-L671) tự động nạp ảnh mới.
2. Kiểm tra 3 điểm render trong [`src/ui/settings.rs`](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/settings.rs#L2452-L2464) và [`src/ui/sidebar.rs`](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/sidebar.rs#L5105-L5111):
   - Xác nhận bo góc `rounded(px(10.0))`, `rounded(px(7.0))`, `rounded(px(11.0))` không ăn lẹm vào phần dải băng `RUST` ở góc trên bên phải (nếu bán kính bo của GPUI lớn hơn bo góc thật của ảnh mới thì giảm nhẹ bán kính `rounded` hoặc bỏ clip dư thừa vì ảnh PNG mới đã bo góc sẵn với alpha trong suốt).
3. Kiểm tra hệ thống SVG UI icons trong [`src/ui/icons.rs`](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/icons.rs): không chứa app logo cũ (chỉ chứa bộ icon vector UI `24×24`), giữ nguyên không sửa đổi.

---

## 3. Kế hoạch kiểm chứng (Verification Gate)
1. Kiểm tra thông số `docs/site/assets/favicon.png` (`64×64` RGBA PNG, alpha 4 góc = `0`) và `docs/site/assets/zalux-logo.webp` (`192×192` RGBA WebP, alpha 4 góc = `0`).
2. Mở xem trước hoặc kiểm tra hình ảnh render của `favicon.png`, `zalux-logo.webp` và chạy `cargo check` / `cargo test` (đảm bảo `zalux_logo()` decode không lỗi).
3. Khi kiểm thử giao diện GPUI trên desktop (nếu môi trường có display), đối chiếu trực quan tại Settings header, Settings About card và Sidebar empty state.

---

## 4. Rollback Notes
- Các tệp `docs/site/assets/favicon.png`, `docs/site/assets/zalux-logo.webp` (và `docs/site/styles.css`, `src/ui/` nếu có tinh chỉnh bán kính bo góc) được quản lý trong Git và có thể khôi phục bằng `git checkout -- docs/site/ src/ui/`.
