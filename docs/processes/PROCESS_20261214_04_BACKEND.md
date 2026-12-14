# Nhật ký phát hành Self-Hosted Release (`v1.1.2`)

## 1. Tóm tắt phát hành
- **Phiên bản:** `v1.1.2` (nâng từ `v1.1.1` sau commit `9ed8374`)
- **Kho lưu trữ & Release URL:** `https://github.com/khuongnv/zalo-rust/releases/tag/v1.1.2`
- **Cơ chế phát hành:** Self-hosted trực tiếp tại máy Windows qua `scripts/publish-release.ps1` + `gh release create`, không dùng GitHub Actions.
- **Nội dung chính:**
  - Gói Backup Mã hoá Độc lập (`Argon2id` + `AES-256-GCM` streaming 64 KiB) tách hoàn toàn khỏi OS Keyring `master_key_v1`.
  - Hỗ trợ sao lưu thủ công và lịch tự động hằng ngày (mật khẩu lịch bọc khoá qua OS Keyring trong `backup-key.enc`, xoay vòng chỉ xoá `*_daily`, giữ nguyên `*_manual`).
  - Trình xem Backup Offline ngay trong `StorageModalView` (mở được cả từ Cài đặt và màn hình Đăng nhập) cùng công cụ CLI `zalo-rust-backup-tool`.

## 2. Tài sản phát hành (`dist/release-assets/`)
- `zalo-rust-windows-x64.zip`: `236,464,252` bytes — SHA-256 `faa554986b9690da65be8acec068ee5c6c4eb179a1671423c5e546d93ab73a54`
- `latest.json`: `606` bytes (`release_url`: `https://github.com/khuongnv/zalo-rust/releases/tag/v1.1.2`)
- `SHA256SUMS.txt`: `93` bytes

## 3. Kết quả kiểm chứng trước phát hành
- `python -m py_compile scripts/generate-latest-json.py`: **đạt** (mã thoát `0`).
- `cargo check --offline`: **đạt** (mã thoát `0`).
- `cargo clippy --offline --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`: **đạt** (mã thoát `0`).
- `cargo test --offline -p zalo-app`: **đạt** (`309 passed; 0 failed; 9 ignored`).
- `cargo test --offline -p zalo-core`: **đạt** (`70` lib + `4` `crypto_vectors` + `3` `qr_live` passed, `0 failed`, `27 ignored`).
- `cargo test --offline -p zalo-media`: **đạt** (`13 passed; 0 failed; 2 ignored`).
- `cargo test --offline --bin zalo-rust -- --test-threads=1`: `256 passed; 1 failed` (`system::appicon::tests::data_dir_respects_xdg_and_home` thất bại sẵn trên Windows do kỳ vọng đường dẫn POSIX `/opt/data`).
- `powershell -ExecutionPolicy Bypass -File scripts/publish-release.ps1 -Version 1.1.2 ...`: **đạt** (`release` profile built in `7m 08s`, đã tạo đủ 3 tệp trong `dist/release-assets/`).
