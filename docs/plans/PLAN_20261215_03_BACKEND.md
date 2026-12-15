# Kế hoạch triển khai Backend — Tự động khởi động lại & mở lại ứng dụng sau khi cập nhật (`20261215-03`)

## 1. Phân tích nguyên nhân gốc rễ (Root Cause)
Qua kiểm tra [src/system/updater.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/updater.rs#L1006-L1061), [src/app/updater_actions.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/app/updater_actions.rs#L215-L299), [src/system/single_instance.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/single_instance.rs#L50-L207) và [src/main.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/main.rs#L351-L353):

1. **Race condition giữa `apply_and_relaunch` và `single_instance::acquire_or_activate()` (nguyên nhân chính khiến app không tự mở lại):**
   - `apply_binary_swap_and_relaunch()` gọi `Command::new(target).spawn()` **trước** khi tiến trình cũ nhận `AppEvent::QuitApp` và thoát.
   - Tiến trình mới chạy ngay vào `acquire_or_activate()` trong `main.rs`, thấy mutex `Local\ZaloRustSingleInstanceMutex_v1` (Windows) hoặc socket `zalo-rust.sock` (Unix) vẫn đang thuộc tiến trình cũ → gửi tín hiệu `SHOW` cho tiến trình cũ rồi **tự thoát ngay (`return`)**.
   - Ngay sau đó tiến trình cũ xử lý `QuitApp` và `std::process::exit(0)` → **cả bản cũ lẫn bản mới đều tắt**, app không tự mở lại.
2. **Chưa tự động áp dụng ngay sau khi tải xong:**
   - Trong `start_download_update()` ([updater_actions.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/app/updater_actions.rs#L224-L236)), sau khi tải và xác thực `SHA-256` + `Ed25519` xong, luồng chỉ dừng ở `UpdatePhase::ReadyToRestart` chờ người dùng bấm thêm lần nữa vào nút **Khởi động lại**.
3. **Thiếu truyền `--profile <id>` và thiếu tách tiến trình Windows:**
   - Khi mở lại bản mới, lệnh `spawn()` chưa giữ nguyên `--profile <active_profile_id>` cho hồ sơ phụ, và trên Windows chưa đặt `CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS` + `Stdio::null()`.

---

## 2. Thiết kế khắc phục & Bổ sung

### 2.1. Bàn giao tiến trình an toàn không race-condition (`single_instance.rs` + `updater.rs` + `main.rs`)
1. **Nhả khoá `InstanceGuard` chủ động trước khi thoát/cập nhật (`src/system/single_instance.rs`):**
   - Lưu `InstanceGuard` vào slot toàn cục an toàn (`release_instance_guard()`), giải phóng ngay khi nhận `AppEvent::QuitApp` (và trước khi spawn tiến trình cập nhật mới nếu cần).
2. **Tham số chờ tiến trình cũ thoát (`--wait-pid <pid>`):**
   - Thêm hàm thuần `parse_wait_pid_from_args()` đọc `--wait-pid <u32>` (tách unit test được).
   - Ở đầu `main.rs` (trước `single_instance::acquire_or_activate()`), nếu có `--wait-pid <pid>`:
     - Chờ tiến trình cũ `pid` kết thúc hẳn (tối đa 8 giây để không bao giờ treo):
       - **Windows (`#[cfg(target_os = "windows")]`):** `OpenProcess(SYNCHRONIZE, 0, pid)` + `WaitForSingleObject(handle, 8000)` + `CloseHandle(handle)`.
       - **Unix (`#[cfg(unix)]`):** kiểm tra `libc::kill(pid as libc::pid_t, 0)` chu kỳ 50ms đến khi tiến trình cũ thoát (`ESRCH`), tối đa 8 giây.
   - Tiến trình mới **chỉ** gọi `acquire_or_activate()` sau khi tiến trình cũ đã nhả toàn bộ handle & thoát xong → đảm bảo **100% không bao giờ bị `single_instance` nuốt nhầm**.
3. **Truyền đúng `--profile` & tách tiến trình (`src/system/updater.rs`):**
   - Hàm tạo lệnh relaunch dùng chung (`build_relaunch_command(target, old_pid, profile_id)`):
     - Gắn `--wait-pid <old_pid>`.
     - Nếu `profile_id != "default"`, gắn thêm `--profile <profile_id>`.
     - Gắn `Stdio::null()` cho `stdin`/`stdout`/`stderr`; trên Windows gắn `CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS`.
     - Trên macOS (`apply_macos_bundle_swap_and_relaunch`): truyền `open -n <bundle_path> --args --wait-pid <old_pid> [--profile <profile_id>]`.

### 2.2. Tự động cài đặt & mở lại ngay khi tải xong bản cập nhật (`src/app/updater_actions.rs`)
- Trong `start_download_update(store, cx)`:
  - Sau khi `download_and_verify` trả `Ok(staged_path)`:
    1. Kiểm tra nếu người dùng **không** đang trong cuộc gọi (`!s.call_active && !s.group_call_active`) và `s.shell_settings.auto_restart_after_update` đang bật (mặc định `true`):
       - Chuyển sang `UpdatePhase::ReadyToRestart` + hiện toast ngắn *"Đã tải xong vX.Y.Z — đang tự động cập nhật và mở lại ứng dụng…"*.
       - Trì hoãn nhẹ `600ms` (đủ để GPUI vẽ trạng thái & toast, không đơ đột ngột) rồi tự động gọi `apply_staged_update_and_restart(store, cx)`.
    2. Nếu đang có cuộc gọi (`call_active || group_call_active`) hoặc người dùng tắt tuỳ chọn tự khởi động lại:
       - Giữ nguyên ở `UpdatePhase::ReadyToRestart` như cũ để người dùng chủ động bấm **Khởi động lại** khi xong việc.
- Thêm bảo vệ tránh gọi `apply_staged_update_and_restart` trùng lặp nếu đang ở `UpdatePhase::Applying(_)`.

---

## 3. Kế hoạch kiểm chứng
- **Unit tests:**
  - `parse_wait_pid_from_args`: kiểm tra parse `--wait-pid 12345`, `--wait-pid=12345`, bỏ qua giá trị không hợp lệ (`0`, chuỗi rác, số âm).
  - `build_relaunch_args`: kiểm tra khi `profile_id == "default"` chỉ có `--wait-pid <pid>`, khi `profile_id == "work"` có đủ `--wait-pid <pid> --profile work`.
  - `single_instance`: kiểm tra `release_current_guard()` giải phóng guard an toàn.
- **Verification Gate:** `cargo check`, `cargo test`, `cargo test -p zalo-app`, `cargo clippy --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`.
