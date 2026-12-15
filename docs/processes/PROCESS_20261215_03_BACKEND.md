# Nhật ký thực thi Backend — Tự động khởi động lại & mở lại ứng dụng sau khi cập nhật (`20261215-03`)

## 1. Tệp đã thay đổi
- [src/system/single_instance.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/single_instance.rs)
- [src/system/updater.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/updater.rs)
- [src/app/updater_actions.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/app/updater_actions.rs)
- [src/main.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/main.rs)

## 2. Tóm tắt sửa lỗi & triển khai
1. **Triệt tiêu race condition ở `single_instance` ([single_instance.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/single_instance.rs), [main.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/main.rs)):**
   - Thêm `store_current_guard()` / `release_current_guard()` để nhả Win32 Mutex/Event hoặc xoá Unix socket chủ động trước khi `spawn_relaunch_process()` và trong `AppEvent::QuitApp` (tránh `std::process::exit(0)` bỏ qua destructor).
   - Thêm `parse_wait_pid_from_args()` & `wait_for_old_process_if_requested()`: tiến trình mới nhận `--wait-pid <pid>` sẽ chờ tiến trình cũ kết thúc hẳn (Windows `OpenProcess` + `WaitForSingleObject`, Unix `kill(pid, 0)`, tối đa 8 giây) trước khi chạy `acquire_or_activate()`.
2. **Truyền `--profile` & tách tiến trình an toàn ([updater.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/updater.rs)):**
   - Thêm `build_relaunch_args(old_pid, profile_id)` giữ nguyên `--profile <id>` cho hồ sơ phụ khi cập nhật xong.
   - `spawn_relaunch_process()`: gán `Stdio::null()` và trên Windows đặt `CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS`; trên macOS dùng `open -n <bundle> --args ...`.
3. **Tự động áp dụng & mở lại ngay sau khi tải xong ([updater_actions.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/app/updater_actions.rs)):**
   - Trong `start_download_update`: sau khi `download_and_verify` thành công, nếu `shell_settings.auto_restart_after_update == true` và không có cuộc gọi 1-1/nhóm (`call_state.is_none() && group_call.is_none()`), chờ 600ms để UI hiển thị trạng thái rồi tự gọi `apply_staged_update_and_restart`.

## 3. Kết quả kiểm chứng (sau lần sửa cuối với môi trường MSVC `vcvars64.bat`)
- `cargo check --offline`: **đạt** (mã thoát `0`).
- `cargo clippy --offline --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`: **đạt** (mã thoát `0`).
- `cargo test --offline -p zalo-app`: **đạt** (`315 passed; 0 failed; 9 ignored`).
- `cargo test --offline --bin zalo-rust -- --test-threads=1`: `259 passed; 1 failed` (`system::appicon::tests::data_dir_respects_xdg_and_home` lỗi sẵn trên Windows do kỳ vọng đường dẫn POSIX `/opt/data`; các test mới `parse_wait_pid_accepts_valid_flags_and_rejects_zero_or_invalid`, `build_relaunch_args_preserves_non_default_profile_and_wait_pid`, `shell_settings_serde_json_roundtrip_keeps_keys` đều đạt).
