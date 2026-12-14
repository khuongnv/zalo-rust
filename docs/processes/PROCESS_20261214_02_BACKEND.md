# Nhật ký thực thi Backend, Self-Host Auto-Updater & Release (`20261214-02`)

## 1. Tóm tắt phạm vi đã thực hiện
- Đồng bộ toàn bộ đường dẫn hệ thống GitHub từ `todo-laterx/zalux-r` sang **`khuongnv/zalo-rust`** (giữ nguyên phần ghi nhận mã nguồn gốc upstream GPL-3.0-only trong `README.md` và `TRADEMARK.md`).
- Nâng cấp trình tự cập nhật (`src/system/updater.rs`) hỗ trợ phát hành **self-host trực tiếp qua GitHub Releases** ngay cả khi chỉ có release assets / `SHA256SUMS.txt` hoặc `latest.json`, đồng thời mở rộng tìm file thực thi khi giải nén `.zip` Windows.
- Gỡ bỏ workflow GitHub Actions tự động build/release (`.github/workflows/release.yml`), thêm script đóng gói & phát hành tại máy (`scripts/publish-release.ps1`), nâng phiên bản lên `1.1.1`, đẩy tag & tải bản build lên GitHub Release `khuongnv/zalo-rust`.

## 2. Danh sách tệp thay đổi / thêm / xoá
- [src/system/updater.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/updater.rs):
  - Đổi `GITHUB_REPO`, `GITHUB_URL`, `RELEASES_URL`, `ISSUES_URL`, `LATEST_MANIFEST_URL`, `LATEST_API_URL`, `RELEASES_API_URL` sang `khuongnv/zalo-rust`.
  - Mở rộng `GithubLatestRelease` với `GithubReleaseAsset` (`name`, `browser_download_url`, `size`, `digest`), bổ sung `match_asset_for_platform`, `parse_sha256_digest`, `find_sha256_in_sums`, `build_release_from_github_api` trong `check_for_updates()` để tự khớp asset theo OS/arch và lấy SHA-256 từ `asset.digest` hoặc `SHA256SUMS.txt` khi `latest.json` trả 404.
  - Thêm `find_windows_exe_in_extracted_dir` trong `extract_windows_exe_from_zip` để hỗ trợ cả gói `.zip` phẳng lẫn có thư mục bao ngoài khi gọi `sync_windows_bundle_dir`.
  - Cập nhật unit tests URL và thêm `github_api_fallback_resolves_asset_and_sha256_from_digest_or_sums`, `find_windows_exe_supports_nested_bundle_dir`.
- [Cargo.toml](file:///d:/VNPT/Source/github.com/zalo-rust/Cargo.toml), [Cargo.lock](file:///d:/VNPT/Source/github.com/zalo-rust/Cargo.lock): cập nhật `version = "1.1.1"` và `repository = "https://github.com/khuongnv/zalo-rust"`.
- [packaging/windows/zalo-rust.iss](file:///d:/VNPT/Source/github.com/zalo-rust/packaging/windows/zalo-rust.iss): cập nhật `AppPublisherURL`, `AppSupportURL`, `AppUpdatesURL` sang `khuongnv/zalo-rust`.
- [scripts/generate-latest-json.py](file:///d:/VNPT/Source/github.com/zalo-rust/scripts/generate-latest-json.py): đổi mặc định `--repo` thành `khuongnv/zalo-rust`.
- [scripts/publish-release.ps1](file:///d:/VNPT/Source/github.com/zalo-rust/scripts/publish-release.ps1): tạo script self-host build, đóng gói `zalo-rust-windows-x64.zip` (kèm `bin/ffmpeg.exe` & `bin/ffprobe.exe`), tạo `latest.json` + `SHA256SUMS.txt` và tải lên GitHub Release bằng `gh`.
- [SECURITY.md](file:///d:/VNPT/Source/github.com/zalo-rust/SECURITY.md), [.agents/rules/security-and-license.md](file:///d:/VNPT/Source/github.com/zalo-rust/.agents/rules/security-and-license.md), [.agents/rules/verification.md](file:///d:/VNPT/Source/github.com/zalo-rust/.agents/rules/verification.md), [docs/PACKAGING.md](file:///d:/VNPT/Source/github.com/zalo-rust/docs/PACKAGING.md): đồng bộ URL `khuongnv/zalo-rust` và chuyển tài liệu phát hành sang mô hình self-hosted.
- Đã xoá `.github/workflows/release.yml` để không dùng GitHub Actions khi push tag `v*`.

## 3. Kết quả kiểm chứng
- `python -m py_compile scripts/generate-latest-json.py`: **đạt** (mã thoát `0`).
- `cargo check --offline`: **đạt** (mã thoát `0` toàn workspace).
- `cargo test --offline -p zalo-app`: **đạt** (`306 passed; 0 failed; 9 ignored`).
- `cargo test --offline -p zalo-core`: **đạt** (`70` lib + `4` `crypto_vectors` + `3` `qr_live` passed, `0 failed`, `27 ignored`).
- `cargo test --offline -p zalo-media`: **đạt** (`13 passed; 0 failed; 2 ignored`).
- `cargo test --offline --bin zalo-rust -- --test-threads=1`: `253 passed; 1 failed` (`system::appicon::tests::data_dir_respects_xdg_and_home` lỗi sẵn trên Windows vì path POSIX `/opt/data` không có ký tự ổ đĩa nên `Path::is_absolute()` trả `false`; toàn bộ test trong `system::updater::tests` và `ui::*` đều pass).
- `cargo clippy --offline --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`: **đạt** (mã thoát `0`).
- Đóng gói & sinh manifest self-host (`scripts/publish-release.ps1`): **đạt** — tạo `dist/release-assets/zalo-rust-windows-x64.zip` (`236,104,236` bytes), `latest.json` (`651` bytes), `SHA256SUMS.txt` (`5df1fae20f0abf99d8f6c11c9094ba803a9d3657258d36e0990ee7afa30667c4`).
