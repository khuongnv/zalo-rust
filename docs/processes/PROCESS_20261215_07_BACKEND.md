# PROCESS_20261215_07_BACKEND — Phát hành Self-Hosted Zalo Rust v1.1.4

Thực thi quy trình `/deploy-app` phát hành phiên bản **Zalo Rust v1.1.4** (`tag: v1.1.4`) trực tiếp từ máy local lên GitHub Releases (`khuongnv/zalo-rust`), không dùng GitHub Actions.

## Thay đổi phát hành (`v1.1.3` -> `v1.1.4`)
- Nâng `version` trong `Cargo.toml` (và đồng bộ `Cargo.lock`) từ `1.1.3` lên `1.1.4`.
- Đóng gói đầy đủ toàn bộ thay đổi kể từ `v1.1.3`:
  - Sửa lỗi không đồng bộ tin nhắn & danh bạ khi mở tài khoản/hồ sơ thứ 2; bổ sung đồng bộ thủ công danh bạ & tin nhắn với điện thoại.
  - Xử lý phiên hết hạn / bị đẩy đăng xuất từ xa (`session-expired`), cảnh báo rõ và cho phép mở lại màn đăng nhập QR.
  - Bổ sung ẩn cửa sổ chạy nền, thanh danh sách hồ sơ ở left rail kèm badge số lượng thông báo chưa đọc, chuyển/nổi cửa sổ nhanh, và tính năng **Đăng nhập lại** / **Xoá hồ sơ phụ**.
  - Đồng bộ cỡ chữ (font size) giữa toàn bộ các panel giao diện, khung soạn tin, hộp thoại và nội dung tin nhắn; bổ sung 2 mức **Rất lớn (`xl`, 18px)** và **Cực lớn (`2xl`, 20px)** trong **Cài đặt > Chung**.

## Asset phát hành (`dist/release-assets/`)
- `zalo-rust-windows-x64.zip` — `236,953,302` bytes
  - SHA-256: `c4a2abd6d407f52ccc98b8f14840d58e09a68db1ba4aa31e8446757a5b504386`
- `latest.json` — `702` bytes (trỏ URL tải HTTPS tới `https://github.com/khuongnv/zalo-rust/releases/download/v1.1.4/zalo-rust-windows-x64.zip`)
- `SHA256SUMS.txt` — `93` bytes

## Kết quả kiểm chứng trước phát hành
- `python -m py_compile scripts/generate-latest-json.py scripts/gen-updater-keys.py`: đạt (exit `0`).
- `cargo check --offline`: đạt (exit `0`).
- `cargo clippy --offline --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`: đạt (exit `0`).
- `cargo test --offline -p zalo-core`: `70` + `4` + `3` passed (`27` ignored), `0` failed.
- `cargo test --offline -p zalo-media`: `13` passed (`2` ignored), `0` failed.
- `cargo test --offline -p zalo-app`: `317` passed (`9` ignored), `0` failed.
- `cargo test --offline --bin zalo-rust -- --test-threads=1`: `261` passed, `1` failed (`system::appicon::tests::data_dir_respects_xdg_and_home` lỗi có sẵn trên Windows do test kỳ vọng `/opt/data`).
- `powershell -ExecutionPolicy Bypass -File scripts/publish-release.ps1 -Version "1.1.4"`: đạt (exit `0`, biên dịch `--release` xong trong `13m 27s`).
