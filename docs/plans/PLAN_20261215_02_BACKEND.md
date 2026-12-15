# Kế hoạch triển khai Backend — Đa tài khoản theo Mô hình Multi-Profile (`20261215-02`)

## 1. Đánh giá phương án: Clone 2 app vs Tích hợp vào 1 app
1. **Clone thành 2 app độc lập (KHÔNG khuyến nghị):**
   - Nếu chỉ copy file `zalo-rust.exe` sang 2 thư mục khác nhau, cả 2 bản vẫn dùng chung `default_data_dir()` (`%APPDATA%\me.zalo.lite.unofficial`), chung `session.json` và chung mutex `Local\ZaloRustSingleInstanceMutex_v1` ([single_instance.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/single_instance.rs#L160)) → **không chạy song song được**, tự đá nhau hoặc mất phiên của nhau.
   - Clone thành 2 bản vá cứng khác `app_id` gây nhân đôi dung lượng cài đặt và phá vỡ auto-updater.
2. **Tích hợp Multi-Account vào cùng 1 tiến trình đơn (`OnceLock<Shared>` gộp 2 `AppCore` — KHÔNG khuyến nghị):**
   - Hiện tại [src/api.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/api.rs#L27-L46) dùng `static SHARED: OnceLock<Shared>`, [src/app/media_cache.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/app/media_cache.rs#L220) dùng `static CACHE` toàn cục, cùng `tray` / `notification` / `CallManager` / `GroupManager`. Đập đi gộp nhiều `AppCore` trong 1 tiến trình tiềm ẩn rủi ro cao rò rỉ dữ liệu, xung đột thiết bị âm thanh/camera khi có cuộc gọi và tăng độ phức tạp bảo trì lớn.
3. **Phương án tối ưu được chọn — Tích hợp Multi-Profile Launcher ngay trong 1 app `zalo-rust` duy nhất:**
   - Giữ **1 binary `zalo-rust.exe` duy nhất**, mở rộng hỗ trợ `--profile <id>` (và `ZALO_PROFILE=<id>`).
   - Mỗi tài khoản chạy trên 1 tiến trình GPUI nhẹ (~80–120 MB RAM) gắn với `data_dir` riêng và `single_instance` riêng theo `<profile_id>`.
   - Người dùng có thể **chạy 2+ tài khoản Zalo song song cùng lúc** (nhận tin nhắn, thông báo, cuộc gọi đồng thời) và quản lý/mở thêm tài khoản trực tiếp từ bên trong app.

---

## 2. Thiết kế Backend Chi tiết

### 2.1. Phân giải Profile & `data_dir` (`crates/zalo-app/src/core.rs`)
1. **Hàm nhận diện Profile (`active_profile_id()`):**
   - Đọc cờ CLI `--profile <id>` (hoặc `--profile=<id>`) trong `std::env::args()`, fallback biến môi trường `ZALO_PROFILE`.
   - Chuẩn hoá & kiểm tra nghiêm ngặt: chỉ cho phép `[a-z0-9_-]`, độ dài `1..=32`; mặc định là `"default"` (chặn path traversal `..`, `/`, `\`).
2. **Tách `base_data_dir()` và `default_data_dir()`:**
   - `base_data_dir()`: trả đường dẫn gốc hiện tại (`%APPDATA%\me.zalo.lite.unofficial` trên Windows, tương tự Linux/macOS).
   - `default_data_dir()`:
     - Nếu `active_profile_id() == "default"` → trả `base_data_dir()` (giữ nguyên 100% dữ liệu hiện có).
     - Nếu là profile khác → trả `base_data_dir().join("profiles").join(profile_id)`.
   - Nhờ cấu trúc này, mọi caller đang dùng `default_data_dir()` (`src/api.rs`, `src/system/window_state.rs`, `src/main.rs`) tự động cô lập hoàn toàn theo profile mà không cần sửa rải rác!
   - Riêng `src/system/updater.rs`: giữ thư mục tải gói cập nhật `updates/` ở `base_data_dir()` để dùng chung.

### 2.2. Quản lý danh mục Hồ sơ & Launcher (`crates/zalo-app/src/profiles.rs` + `src/api.rs`)
1. **Struct `ProfileEntry`:** `{ id, label, uid, display_name, avatar_url, last_used_ts }`.
2. **Các hàm lõi (tách hàm thuần test được):**
   - `list_profiles(base_dir)` (luôn đảm bảo có mục `"default"` đầu danh sách).
   - `create_profile(base_dir, label)` → sinh `id` slug sạch duy nhất (`p_<short_slug>` hoặc `acc_<n>`), tạo thư mục `profiles/<id>/` với quyền `0700` trên Unix.
   - `sync_profile_metadata(base_dir, profile_id, uid, display_name, avatar_url)` → tự cập nhật tên & avatar của hồ sơ vào `profiles.json` sau khi đăng nhập / restore thành công.
   - `delete_profile(base_dir, profile_id)` → từ chối xoá `"default"`, kiểm tra hồ sơ không đang chạy (qua probe single-instance), rồi xoá sạch `<base_dir>/profiles/<profile_id>/`.
3. **Khởi chạy tiến trình hồ sơ mới (`src/api.rs` / `src/app/`):**
   - `launch_profile(profile_id)`: dùng `std::process::Command::new(std::env::current_exe()?)` kèm `.arg("--profile").arg(profile_id)` trên nền (`spawn_bg`), truyền `detached` sạch không kế thừa handle gây treo.
   - Nếu hồ sơ đó đã có tiến trình đang chạy, `single_instance` ở tiến trình mới sẽ gửi tín hiệu `SHOW` để nổi cửa sổ hồ sơ đó lên trước rồi tự thoát êm!

### 2.3. Khoá Single-Instance theo Profile (`src/system/single_instance.rs`)
- **Windows (`#[cfg(target_os = "windows")]`):**
  - Đổi tên Mutex & Event theo `profile_id`:
    - `Local\ZaloRustSingleInstanceMutex_v1_<profile_id>`
    - `Local\ZaloRustSingleInstanceEvent_v1_<profile_id>`
- **Linux / macOS (`#[cfg(unix)]`):**
  - Đổi tên socket thành `zalo-rust-<profile_id>.sock` (hoặc đặt trong `shell_data_dir()` đã tách theo profile).
- Thêm hàm `is_profile_running(profile_id) -> bool` (non-invasive check: thử `OpenMutexW` / `UnixStream::connect` hoặc probe an toàn không gửi `SHOW`) để UI hiển thị badge `Đang mở` trên danh sách tài khoản!

### 2.4. Hệ thống Tray, Thông báo & Auto-Updater (`src/system/`)
- **Tiêu đề cửa sổ & Tray tooltip (`src/ui/mod.rs`, `src/system/tray.rs`):**
  - Hiển thị `Zalo Rust - <Tên tài khoản>` (kèm `[<Nhãn profile>]` nếu khác `default`), giúp nhận diện chính xác từng tài khoản trên Taskbar / System Tray.
- **Thông báo (`src/system/notification.rs`):**
  - Với profile phụ, gắn thêm tiền tố hoặc dòng phụ `[<Tên tài khoản nhận>]` trên toast để người dùng biết tin nhắn đến tài khoản nào.
- **Auto-Updater (`src/system/updater.rs`):**
  - Trên Windows, nếu có nhiều tiến trình profile đang chạy khi người dùng bấm cập nhật, cảnh báo người dùng đóng các cửa sổ tài khoản khác trước khi thay thế `zalo-rust.exe` để tránh lỗi file đang bị khoá (`ERROR_SHARING_VIOLATION`).
- **Chính sách Anti-Abuse (`AGENTS.md`):**
  - Chỉ phục vụ đa hồ sơ cá nhân/công việc đăng nhập thủ công qua QR; không hỗ trợ kịch bản tự động đăng nhập hàng loạt hay nuôi tài khoản.

---

## 3. Kế hoạch kiểm chứng
- **Unit tests (`cargo test -p zalo-app` & `--bin zalo-rust`):**
  - Test `parse_profile_id_from_args`: kiểm tra `--profile work`, `--profile=acc_2`, từ chối ký tự nguy hiểm (`../etc`, dấu cách) và fallback `"default"`.
  - Test `default_data_dir` với profile `"default"` vs `"work"` giữ nguyên đường dẫn gốc cho `"default"`.
  - Test CRUD `profiles.json` (`create_profile`, `rename_profile`, `sync_profile_metadata`, `delete_profile` chặn xoá `"default"`).
  - Test `single_instance` tên mutex/socket theo `profile_id` khác nhau không xung đột.
- **Cổng kiểm chứng bắt buộc:**
  - `cargo check`, `cargo test`, `cargo test -p zalo-app`, `cargo clippy --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`.
