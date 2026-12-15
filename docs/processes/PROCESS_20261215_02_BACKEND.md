# Nhật ký thực thi Backend — Đa tài khoản theo Mô hình Multi-Profile (`20261215-02`)

## 1. Tệp đã tạo / thay đổi
- **Tạo mới:** [crates/zalo-app/src/profiles.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/profiles.rs)
- **Cập nhật:**
  - [crates/zalo-app/src/lib.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/lib.rs)
  - [crates/zalo-app/src/core.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/core.rs)
  - [src/system/single_instance.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/single_instance.rs)
  - [src/system/updater.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/updater.rs)
  - [src/system/tray.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/tray.rs)
  - [src/system/notification.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/notification.rs)
  - [src/api.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/api.rs)
  - [src/app/events.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/app/events.rs)
  - [src/app/chat_actions.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/app/chat_actions.rs)

## 2. Tóm tắt triển khai
1. **Phân giải hồ sơ qua CLI/Env (`profiles.rs` + `core.rs`):**
   - `parse_profile_id_from_args` đọc `--profile <id>` / `--profile=<id>` (hoặc `ZALO_PROFILE`), chuẩn hoá chặt `[a-z0-9_-]` (tối đa 32 ký tự, chặn path traversal `..` và tên thư mục hệ thống), mặc định `"default"`.
   - Chia sẻ `updates_cache_dir()` tại `base_data_dir().join("updates")` trong [updater.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/updater.rs#L378-L382).
2. **Khoá `single_instance` theo từng hồ sơ ([single_instance.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/single_instance.rs)):**
   - Windows: giữ nguyên `Local\ZaloRustSingleInstanceMutex_v1` / `Local\ZaloRustShowMainEvent_v1` cho `"default"`, và tách `..._<profile_id>` cho các hồ sơ phụ.
   - Unix: tách socket `zalo-rust-<profile_id>.sock` và hỗ trợ lệnh `PING\n` không đánh thức cửa sổ khi dò trạng thái.
   - Bổ sung `is_profile_running(profile_id)` kiểm tra trạng thái chạy của hồ sơ khác (non-invasive).
3. **Tray & Thông báo phân biệt tài khoản (`tray.rs`, `notification.rs`):**
   - Thêm `set_account_label` cập nhật tooltip tray `Zalo Rust - <Tên>` (kèm badge unread) và tiền tố `[<Tên>]` trên notification của hồ sơ phụ.
4. **API & Đồng bộ metadata (`src/api.rs`, `events.rs`, `chat_actions.rs`):**
   - Bổ sung `list_profiles`, `create_profile`, `rename_profile`, `delete_profile`, `launch_profile` (spawn tiến trình độc lập bằng `current_exe() --profile <id>`, tách process group trên Windows).
   - Tự động gọi `sync_current_profile_metadata` khi `restore()`, đăng nhập QR hoặc `load_me()` thành công, và `clear_current_profile_metadata` khi đăng xuất.

## 3. Kết quả kiểm chứng (sau lần sửa cuối với môi trường MSVC `vcvars64.bat`)
- `cargo check --offline`: **đạt** (mã thoát `0`).
- `cargo clippy --offline --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`: **đạt** (mã thoát `0`).
- `cargo test --offline -p zalo-app`: **đạt** (`315 passed; 0 failed; 9 ignored`, gồm 3 test mới trong `profiles::tests`).
- `cargo test --offline -p zalo-core`: **đạt** (`70` lib + `4` `crypto_vectors` + `3` `qr_live` passed, `0 failed`, `27 ignored`).
- `cargo test --offline -p zalo-media`: **đạt** (`13 passed; 0 failed; 2 ignored`).
- `cargo test --offline --bin zalo-rust -- --test-threads=1`: `257 passed; 1 failed` (`system::appicon::tests::data_dir_respects_xdg_and_home` lỗi sẵn trên Windows do kỳ vọng đường dẫn POSIX `/opt/data`; các test mới ở `single_instance` và `tray` đều đạt).
