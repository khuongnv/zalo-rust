# Kế hoạch triển khai Backend — Hỗ trợ Nhiều Tài khoản Zalo (`20261214-03`)

## 1. Đánh giá khả thi & Phân tích kiến trúc

**Trả lời trực tiếp:**
- **Hiện trạng:** Đúng — app hiện tại chỉ đăng nhập được **1 tài khoản tại một thời điểm** và chỉ lưu 1 phiên (`<data_dir>/session.json`), đồng thời `single_instance` chặn mở tiến trình thứ 2.
- **Mức độ khả thi:** **Hoàn toàn khả thi (~Trung bình, độ an toàn cao)** vì lớp lõi (`Db::open_for_account`, `vault` HKDF theo `uid`, `SessionGuard` với `session_gen`/`db_gen`/`owner_uid`, thư mục `accounts/<uid>/`) **đã tách biệt sẵn theo `uid`**.

### So sánh 3 phương án kỹ thuật

| Tiêu chí | PA1: Multi-Profile theo tiến trình (`--profile <id>`) | PA2: In-App Account Switcher (1 cửa sổ, đổi nóng) | PA3: Nhiều phiên WS đồng thời trong 1 tiến trình |
| :--- | :--- | :--- | :--- |
| **Online cùng lúc nhiều nick** | **Có** (mỗi nick 1 cửa sổ/tiến trình) | Không (chỉ 1 nick active, nick kia ngắt WS cho tới khi chuyển) | Có |
| **Độ an toàn / cách ly bộ nhớ** | **Tuyệt đối** (tách `AppCore`, `webqr::JAR`, cache UI, DB) | Cao (nhờ `session_gen`, cần reset `webqr::JAR` & cache UI) | Thấp / rủi ro cao |
| **Khối lượng sửa code** | Nhỏ–Vừa (`core.rs`, `main.rs`, `single_instance.rs`, `tray.rs`) | Vừa (`session.rs`, `api.rs`, `events.rs`, cache reset) | Rất lớn (phải bỏ `OnceLock SHARED` khắp `src/api.rs` 9,291 dòng + `webqr::JAR` + mọi `OnceLock` UI) |
| **Mức RAM** | ~120–180 MB × số cửa sổ đang mở | ~120–180 MB (1 cửa sổ) | Cao hơn PA2, phức tạp quản lý texture atlas |

**Kiến trúc khuyến nghị: Kết hợp PA2 (Account Switcher) + PA1 (`--profile <id>` mở cửa sổ song song khi cần)**, không dùng PA3 để đảm bảo ổn định tuyệt đối và không rò cookie chéo phiên.

---

## 2. Kế hoạch thay đổi chi tiết ở Backend

### 2.1. Tham số `--profile` & tách `data_dir` sạch sẽ (PA1)
1. **Hỗ trợ `--profile <id>` / `ZALUX_DATA_DIR` trong [`crates/zalo-app/src/core.rs`](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/core.rs#L673-L708):**
   - Validate `profile_id` chỉ cho phép `[a-zA-Z0-9_-]{1,32}` (chặn path traversal).
   - Nếu `profile_id` rỗng hoặc `"default"`, giữ nguyên `<base_data_dir>`; ngược lại dùng `<base_data_dir>/profiles/<profile_id>`.
   - Rà soát các chỗ đang gọi cứng `crate::default_data_dir()` trong `crates/zalo-app/src/{chat,group_engine,sync,media}.rs`, `src/api.rs`, `src/system/window_state.rs` để tất cả đọc từ `active_data_dir()` / `self.data_dir` nhất quán theo profile.
2. **Cách ly Desktop Shell theo profile (`src/system/`):**
   - [`src/system/single_instance.rs`](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/single_instance.rs): đặt tên Win32 Mutex/Event (`Local\ZaloRustSingleInstanceMutex_v1_<profile>`) và Unix socket (`zalo-rust-<profile>.sock`) theo `profile_id` để các profile khác nhau mở được đồng thời, còn mở trùng cùng 1 profile vẫn focus đúng cửa sổ đó.
   - [`src/system/tray.rs`](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/tray.rs): gắn tên profile vào tooltip/ID tray (`"Zalo Rust (<profile>)"` nếu không phải default).
3. **Spawn cửa sổ tài khoản phụ từ app (`src/app/`):**
   - Thêm helper `spawn_profile_window(profile_id)` gọi `std::env::current_exe()` kèm `--profile <id>` khi người dùng muốn mở 2 nick chạy song song cùng lúc.

### 2.2. Quản lý nhiều phiên & Chuyển đổi tài khoản trong app (PA2)
1. **Lưu/đọc phiên theo `accounts/<uid>/session.json` trong [`crates/zalo-app/src/session.rs`](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/session.rs):**
   - Quản lý `accounts/index.json` (`active_uid` + tối đa **5 tài khoản**).
   - Khi quét QR đăng nhập tài khoản mới mà chưa bấm đăng xuất tài khoản cũ (`add_account_mode`):
     - Tạm dừng phiên đang chạy (`stop_live()`, `call.hangup()`, `sync::reset_state()`, `bump_session_gen()`) **nhưng KHÔNG gọi `logout_server()`** để giữ nguyên cookie/token của nick cũ trên máy chủ Zalo.
     - Sau khi nick mới login thành công, lưu vào `accounts/<new_uid>/session.json` và cập nhật `accounts/index.json`.
   - Thêm API `switch_account(uid)` và `list_saved_accounts()` / `remove_saved_account(uid)` trên `AppCore` và `src/api.rs`.
2. **Sửa lỗi dùng chung cookie jar toàn cục ở [`crates/zalo-core/src/webqr.rs`](file:///d:/VNPT/Source/github.com/zalo-core/src/webqr.rs#L14-L15):**
   - Bổ sung `webqr::clear_jar()` gọi trước mỗi lần `restore()` / `switch_account()` / `qr_start()` để tuyệt đối không dùng nhầm cookie `zpw_sek` của tài khoản cũ sang tài khoản mới.
3. **Đồng bộ `AppStore` & Reset Cache (`src/app/events.rs`, `src/app/media_cache.rs`):**
   - Khi sự kiện `account-switched` phát về UI, tăng `session_gen`, clear toàn bộ threads/messages/contacts đang giữ trên `AppStore`, gọi `media_cache::clear_all(cx)` (kèm `cx.drop_image()`), và gọi lại luồng bootstrap dữ liệu cho `uid` mới.

### 2.3. Nguyên tắc chống lạm dụng & Rủi ro từ phía Zalo
- **Anti-Abuse (`AGENTS.md`):** giới hạn tối đa **5** tài khoản/profile lưu cục bộ, mọi lần đăng nhập đều phải do người dùng quét QR thủ công; tuyệt đối không hỗ trợ tự động gửi tin hàng loạt, tự động kết bạn hay nuôi tài khoản.
- **Lưu ý phiên từ máy chủ Zalo:** Đăng nhập nhiều tài khoản từ cùng 1 IP / máy với tần suất bật tắt liên tục có thể bị Zalo yêu cầu quét lại QR hoặc hạn chế tốc độ; tránh polling song song quá dày khi mở nhiều profile (chỉ dùng 1 kết nối WS duy nhất cho mỗi profile đang mở).

## 3. Kiểm chứng dự kiến
- Unit tests cho `accounts/index.json`, `active_data_dir()` validate `profile_id` (chặn `..`, `/`, `\`), `webqr::clear_jar()`, `switch_account()` không mất `accounts/<uid_a>/session.json` khi thêm `uid_b`.
- Chạy đầy đủ verification gate: `cargo check`, `cargo test`, `cargo test -p zalo-app`, `cargo clippy --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`.
