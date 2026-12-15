# FIX_20261215_01_FRONTEND — Sửa lỗi crash re-entrant GPUI khi hoàn tất QR login (khiến đồng bộ ban đầu chưa kịp chạy)

## Tóm tắt sự cố
Khi mở hồ sơ thứ 2 (`--profile khuong-nv`) và đăng nhập thành công qua QR, ứng dụng không thực hiện đồng bộ tin nhắn từ điện thoại (`sync.log` không được tạo, modal đồng bộ không hiện).

## Nguyên nhân gốc đã xác minh
1. Theo Windows Event Viewer (`Application`, `15/12/2026 1:54:00 PM`, Event ID `1000`), tiến trình `zalo-rust.exe` thoát đột ngột với mã ngoại lệ `0xc0000409` tại offset `0x000000000137ae14` đúng thời điểm `session.json` vừa được ghi sau bước quét QR.
2. Tra cứu offset `0x137ae14` bằng `llvm-symbolizer.exe` trên binary release vừa build cho thấy `std::sys::pal::windows::abort_internal` ← `std::process::abort` ← `std::panicking::panic_with_hook` (panic abort trong bản release).
3. Kiểm tra luồng xử lý sự kiện `qr-done` tại `src/app/events.rs`:
   - Trong `handle_qr_done` (`src/app/events.rs:674`), hàm `crate::app::backup_actions::refresh_backup_metadata(store.clone(), cx)` được gọi **trực tiếp bên trong** `store.update(cx, |s, cx| { ... })`.
   - `refresh_backup_metadata` (`src/app/backup_actions.rs:56-57`) gọi `store.read(cx)` ngay lập tức, gây panic GPUI do mượn lại `Entity<AppStore>` đang bị khoá ghi (`store.update`), làm tiến trình thoát ngay tại `handle_qr_done` trước khi kịp mở modal đồng bộ (`s.sync_open = true`) và trước khi task nền `spawn_initial_sync` hoàn tất chờ WebSocket (`sync.log` chưa kịp tạo).
   - Khi người dùng mở lại hồ sơ `khuong-nv` ở lần chạy tiếp theo (`1:54:17 PM`), `session_status()` khôi phục phiên từ `session.json` mà không kích hoạt lại luồng đồng bộ ban đầu (vốn chỉ chạy trong `complete_login()`).
   - Cùng mẫu gọi re-entrant này cũng tồn tại trong `reset_session` (`src/app/events.rs:332`) khi đăng xuất.

## Tệp đã thay đổi
- `src/app/events.rs`:
  - Đưa `crate::app::backup_actions::refresh_backup_metadata(...)` ra ngoài closure `store.update(cx, |s, cx| { ... })` ở cả `reset_session` và `handle_qr_done` (gọi tuần tự sau khi `store.update` nhả khoá mượn, đồng nhất với luồng khôi phục phiên).

## Kết quả kiểm chứng sau chỉnh sửa
Chạy trong môi trường Visual Studio 2022 BuildTools x64 + CMake + Strawberry Perl + NASM (`--offline`):
- `cargo check --offline`: thoát `0` (đạt).
- `cargo clippy --offline --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`: thoát `0` (đạt).
- `cargo test --offline -p zalo-app`: `315 passed; 0 failed; 9 ignored`.
- `cargo test --offline -p zalo-core`: `70` lib + `4` `crypto_vectors` + `3` `qr_live` passed; `0 failed; 27 ignored`.
- `cargo test --offline -p zalo-media`: `13 passed; 0 failed; 2 ignored`.
- `cargo test --offline --bin zalo-rust -- --test-threads=1`: `259 passed; 1 failed` (`system::appicon::tests::data_dir_respects_xdg_and_home` — lỗi có sẵn trên Windows do kỳ vọng đường dẫn POSIX `/opt/data`).
