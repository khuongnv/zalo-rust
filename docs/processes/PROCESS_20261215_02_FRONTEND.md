# Nhật ký thực thi Frontend (GPUI) — Quản lý & Mở nhiều Tài khoản (`20261215-02`)

## 1. Tệp đã tạo / thay đổi
- **Tạo mới:** [src/ui/profile_switcher.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/profile_switcher.rs)
- **Cập nhật:**
  - [src/ui/mod.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/mod.rs)
  - [src/ui/rail.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/rail.rs)
  - [src/ui/login.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/login.rs)
  - [src/app/store.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/app/store.rs)
  - [src/main.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/main.rs)

## 2. Chi tiết giao diện GPUI
1. **Modal Đa tài khoản (`ProfileSwitcherModalView`):**
   - Liệt kê danh sách hồ sơ (`ProfileStatus`) nạp nền qua `spawn_bg`, hiển thị Avatar, Tên tài khoản, UID, nhãn hồ sơ và trạng thái (`Cửa sổ này` / `Đang mở` / `Đã đóng`).
   - Cho phép bấm **Mở song song** (hoặc **Nổi cửa sổ** nếu đang chạy), **Tạo & Mở** tài khoản mới không làm thoát phiên hiện tại, đổi tên nhãn hồ sơ và xoá hồ sơ phụ (có bước xác nhận 2 lần).
2. **Điểm truy cập 1 chạm & Nhận diện cửa sổ:**
   - Thêm nút `Users` (**Đa tài khoản / Hồ sơ**) ở cuối thanh điều hướng trái ([rail.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/rail.rs)) và nút **Đa tài khoản** + nhãn hồ sơ trên màn hình Đăng nhập QR ([login.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/login.rs)).
   - Gắn `ProfileSwitcherModalView` (và `StorageModalView` để dùng nút Backup Offline khi chưa đăng nhập) trên cả màn hình Đăng nhập lẫn giao diện chính ([mod.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/mod.rs)), hỗ trợ đóng bằng phím `Escape`.
   - Hiển thị tiêu đề cửa sổ kèm `[<Nhãn profile>]` cho các cửa sổ hồ sơ phụ ([main.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/main.rs), [mod.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/mod.rs)).

## 3. Kiểm chứng
- `cargo check --offline`: **đạt** (mã thoát `0`).
- `cargo clippy --offline --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`: **đạt** (mã thoát `0`).
- `cargo test --offline --bin zalo-rust -- --test-threads=1`: `257 passed; 1 failed` (`system::appicon::tests::data_dir_respects_xdg_and_home` lỗi sẵn trên Windows do kỳ vọng đường dẫn POSIX `/opt/data`).
