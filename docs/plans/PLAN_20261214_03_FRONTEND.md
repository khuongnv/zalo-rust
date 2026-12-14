# Kế hoạch triển khai Frontend (GPUI) — Chuyển đổi & Mở Nhiều Tài khoản (`20261214-03`)

## 1. Thành phần giao diện cần bổ sung

### 1.1. Menu chuyển tài khoản trên thanh Rail (`src/ui/rail.rs` & `src/ui/modals.rs`)
- Khi bấm vào **Avatar người dùng** ở đầu thanh Rail bên trái (hoặc từ mục Tài khoản trong `settings.rs`):
  - Hiển thị danh sách các tài khoản đã đăng nhập (`uid`, tên hiển thị, avatar từ `accounts/index.json`), đánh dấu badge **"Đang dùng"** ở tài khoản hiện tại.
  - Mỗi tài khoản phụ có 2 thao tác:
    1. **Chuyển nhanh** (click vào dòng tài khoản → chạy `switch_account(uid)` ngay trong cửa sổ hiện tại).
    2. **Mở cửa sổ riêng** (icon mở cửa sổ mới → chạy tiến trình `--profile <uid_or_profile>` để online song song 2 tài khoản cùng lúc).
  - Nút **"+ Thêm tài khoản"** (chỉ hiện khi số tài khoản lưu < 5): chuyển sang màn hình QR đăng nhập mới (có nút **"Quay lại tài khoản cũ"** nếu người dùng huỷ quét QR giữa chừng).
  - Nút **"Đăng xuất tài khoản này"** tách biệt khỏi **"Xoá khỏi danh sách nhanh"**.

### 1.2. Tiêu đề cửa sổ & Phân biệt trực quan (`src/main.rs`, `src/ui/mod.rs`)
- Khi có nhiều tài khoản/profile đang mở cùng lúc, tiêu đề cửa sổ hiển thị rõ `Zalo Rust — <Tên tài khoản>` (đã có cơ chế ban đầu ở [src/main.rs#L75-L79](file:///d:/VNPT/Source/github.com/zalo-rust/src/main.rs#L75-L79), đảm bảo cập nhật động khi switch account).

### 1.3. Xử lý bộ nhớ & Cache UI khi chuyển tài khoản (`src/ui/`)
- Khi `account-switched` xảy ra:
  - Reset các cache UI tĩnh (`PERSON_CACHE`, `REACT_PROFILES`, `HOVERED_*`, draft composer theo thread) và giải phóng GPU texture trong `media_cache` qua `window.drop_image()` / `cx.drop_image()` để không giữ ảnh/avatar của tài khoản cũ trên VRAM hoặc hiển thị lẫn sang tài khoản mới.
  - Giữ toàn bộ thao tác switch/validate/load DB trên luồng nền `spawn_bg`, không gây khựng luồng UI GPUI.

## 2. Kiểm chứng giao diện
- Kiểm tra chuyển đổi qua lại giữa 2 tài khoản (và huỷ giữa chừng ở màn QR "Thêm tài khoản") không bị leak tin nhắn/avatar/draft giữa 2 `uid`.
- Kiểm tra mở 2 cửa sổ đồng thời với `--profile` có System Tray, thông báo và vị trí cửa sổ độc lập trên Windows/Linux/macOS.
