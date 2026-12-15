# Kế hoạch triển khai Frontend (GPUI) — Quản lý & Mở nhiều Tài khoản (`20261215-02`)

## 1. Luồng giao diện GPUI (100% Pure Rust, không thêm WebView)
Bố trí trực quan, quen thuộc giống trình quản lý hồ sơ của Chrome / Telegram Desktop, gắn tại 2 điểm truy cập chính:
1. **Popover Menu Avatar ở thanh Rail bên trái ([src/ui/rail.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/rail.rs)) & Modal Hồ sơ/Cài đặt ([src/ui/settings.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/settings.rs)):**
   - Thêm mục **"Chuyển / Mở thêm tài khoản"** mở danh sách các hồ sơ (`ProfileSwitcherModal` hoặc popover gọn).
   - Mỗi dòng hồ sơ hiển thị:
     - Avatar + Tên tài khoản Zalo (hoặc *"Chưa đăng nhập"* nếu vừa tạo mới).
     - Nhãn hồ sơ (`Cá nhân (Mặc định)`, `Công việc`, ...).
     - Badge trạng thái: **Đang hoạt động** (hồ sơ của cửa sổ hiện tại), **Đang mở** (cửa sổ khác đang chạy — bấm vào sẽ nổi cửa sổ đó lên trước), hoặc **Mở cửa sổ** (bấm vào sẽ khởi chạy song song tiến trình mới).
   - Nút **"+ Thêm tài khoản Zalo"** → nhập tên gợi nhớ ngắn (vd: `"Zalo Công việc"`) → tạo hồ sơ mới và mở ngay cửa sổ đăng nhập QR mới mà **không làm thoát tài khoản hiện tại**.
   - Menu phụ `...` trên từng hồ sơ phụ: **Đổi tên nhãn**, **Xoá hồ sơ** (kèm xác nhận 2 bước rõ ràng, không cho xoá hồ sơ đang mở hoặc `default`).
2. **Màn hình Đăng nhập QR ([src/ui/login.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/login.rs)):**
   - Hiển thị nhãn hồ sơ đang đăng nhập ở góc trên (ví dụ: `Hồ sơ: Công việc`) và nút nhanh **"Chọn hồ sơ khác"** nếu người dùng vừa mở nhầm hồ sơ trống.

---

## 2. Nhận diện cửa sổ & Hệ thống khay
- Cập nhật tiêu đề cửa sổ chính trong [src/ui/mod.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/mod.rs#L727-L735):
  - Nếu là `default`: `Zalo Rust - <Tên tài khoản>`.
  - Nếu là profile phụ: `Zalo Rust [<Nhãn profile>] - <Tên tài khoản>`.
- Cập nhật tooltip khay hệ thống (`tray.rs`) tương ứng để người dùng phân biệt nhanh khi thu gọn nhiều tài khoản xuống khay.

---

## 3. Nguyên tắc GPUI & Hiệu năng
- Danh sách hồ sơ, trạng thái `is_profile_running` và thao tác `launch_profile` / `create_profile` / `delete_profile` chạy hoàn toàn trên `spawn_bg`, đẩy state về `Entity<AppStore>` + `cx.notify()`, không chặn luồng render GPUI.
- Mỗi cửa sổ profile dùng 1 tiến trình GPUI độc lập với budget `media_cache` riêng, tránh làm phình GPU texture atlas của một cửa sổ duy nhất khi chat nhiều tài khoản.
