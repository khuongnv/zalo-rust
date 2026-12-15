# Nhật ký phát hành Self-Hosted Release (`v1.1.3`)

## 1. Tóm tắt phát hành
- **Phiên bản:** `v1.1.3` (nâng từ `v1.1.2`)
- **Kho lưu trữ & Release URL:** `https://github.com/khuongnv/zalo-rust/releases/tag/v1.1.3`
- **Cơ chế phát hành:** Self-hosted trực tiếp tại máy Windows qua `scripts/publish-release.ps1` + `gh release create`, không dùng GitHub Actions.
- **Nội dung chính:**
  - **Nhập ảnh/video/tệp từ Zalo PC chính thống (`20261215-01`):** Tự động dò thư mục `Zalo Received Files`, quét chống trùng lặp `SHA-256` (`idx_lf_sha256`), ghép với tin nhắn đã đồng bộ và hỗ trợ `AppCore::photo_raw` đọc fallback từ `local_files` khi link CDN cũ hết hạn.
  - **Đa tài khoản theo Hồ sơ độc lập (`20261215-02`):** Chạy song song nhiều tài khoản Zalo cùng lúc qua `--profile <id>`, tách khoá `single_instance`, tooltip khay hệ thống, tiêu đề cửa sổ, thông báo và Modal Quản lý hồ sơ.
  - **Tự động mở lại app sau khi cập nhật (`20261215-03`):** Triệt tiêu race condition `single_instance` bằng `release_current_guard()` + `--wait-pid <pid>`, giữ nguyên `--profile`, và bổ sung tuỳ chọn tự động áp dụng & khởi động lại ngay sau khi tải xong gói cập nhật.

## 2. Tài sản phát hành (`dist/release-assets/`)
- `zalo-rust-windows-x64.zip`: `236,747,382` bytes — SHA-256 `5cd6d82dec34f588e44b71a6104ccb252fe28ed11429523d302d6c6952d80efd`
- `latest.json`: `586` bytes (`release_url`: `https://github.com/khuongnv/zalo-rust/releases/tag/v1.1.3`)
- `SHA256SUMS.txt`: `93` bytes

## 3. Kết quả kiểm chứng trước phát hành
- `python -m py_compile scripts/generate-latest-json.py`: **đạt** (mã thoát `0`).
- `cargo check --offline`: **đạt** (mã thoát `0`).
- `cargo clippy --offline --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`: **đạt** (mã thoát `0`).
- `cargo test --offline -p zalo-app`: **đạt** (`315 passed; 0 failed; 9 ignored`).
- `cargo test --offline -p zalo-core`: **đạt** (`70` lib + `4` `crypto_vectors` + `3` `qr_live` passed, `0 failed`, `27 ignored`).
- `cargo test --offline -p zalo-media`: **đạt** (`13 passed; 0 failed; 2 ignored`).
- `cargo test --offline --bin zalo-rust -- --test-threads=1`: `259 passed; 1 failed` (`system::appicon::tests::data_dir_respects_xdg_and_home` lỗi sẵn trên Windows do kỳ vọng đường dẫn POSIX `/opt/data`).
- `powershell -ExecutionPolicy Bypass -File scripts/publish-release.ps1 -Version 1.1.3 ...`: **đạt** (`release` profile built in `7m 07s`, đã tạo đủ 3 tệp trong `dist/release-assets/`).
