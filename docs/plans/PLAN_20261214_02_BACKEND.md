# Kế hoạch triển khai Backend, Updater & Self-Host Release (`20261214-02`)

## 1. Bối cảnh & Hiện trạng thực tế (đã xác minh từ mã nguồn & Git)

### 1.1. Đường dẫn GitHub chưa đồng bộ về repo hệ thống
- Remote hiện tại của dự án (`git remote -v`): `origin -> https://github.com/khuongnv/zalo-rust.git`.
- Tuy nhiên, phần lớn đường dẫn trong mã nguồn, cấu hình đóng gói, script phát hành và tài liệu vẫn đang trỏ về repo upstream `todo-laterx/zalux-r`:
  - [src/system/updater.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/updater.rs#L31-L40): `GITHUB_REPO`, `GITHUB_URL`, `RELEASES_URL`, `ISSUES_URL`, `LATEST_MANIFEST_URL`, `LATEST_API_URL`, `RELEASES_API_URL` (và các unit tests ở dòng 1116, 1122, 1125, 1156, 1173).
  - [Cargo.toml](file:///d:/VNPT/Source/github.com/zalo-rust/Cargo.toml#L15): `repository = "https://github.com/todo-laterx/zalux-r"`.
  - [packaging/windows/zalo-rust.iss](file:///d:/VNPT/Source/github.com/zalo-rust/packaging/windows/zalo-rust.iss#L15-L17): `AppPublisherURL`, `AppSupportURL`, `AppUpdatesURL`.
  - [scripts/generate-latest-json.py](file:///d:/VNPT/Source/github.com/zalo-rust/scripts/generate-latest-json.py#L7,L80): mặc định `--repo todo-laterx/zalux-r`.
  - [SECURITY.md](file:///d:/VNPT/Source/github.com/zalo-rust/SECURITY.md#L5,L11) và [.agents/rules/security-and-license.md](file:///d:/VNPT/Source/github.com/zalo-rust/.agents/rules/security-and-license.md#L13).
- Các mục ghi nhận nguồn gốc mã nguồn gốc theo giấy phép `GPL-3.0-only` trong [README.md](file:///d:/VNPT/Source/github.com/zalo-rust/README.md#L6,L61) và chính sách nhãn hiệu gốc [TRADEMARK.md](file:///d:/VNPT/Source/github.com/zalo-rust/TRADEMARK.md#L19) vẫn cần được giữ nguyên phần tri ân upstream.

### 1.2. Vấn đề của cơ chế Check Update & Self-Update hiện tại
Qua rà soát [src/system/updater.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/updater.rs):
1. **Kiểm tra sai repo:** app gọi `github.com/todo-laterx/zalux-r` thay vì `github.com/khuongnv/zalo-rust`.
2. **Fallback GitHub API chưa hỗ trợ tự tải / self-update:** Khi `latest.json` trả về 404 (ví dụ một bản release tự host đăng trực tiếp asset mà chưa kèm `latest.json`), nhánh `LATEST_API_URL` trong [`check_for_updates`](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/updater.rs#L661-L701) luôn đặt `asset_url: None`, `sha256: None`, `size_bytes: None` vì `GithubLatestRelease` không đọc mảng `assets[]`. Hệ quả là app chỉ hiện nút mở trình duyệt, không thể tải và tự cập nhật in-app.
3. **Thiếu độ linh hoạt giải nén `.zip` Windows khi self-host:** [`extract_windows_exe_from_zip`](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/updater.rs#L986-L1034) chỉ kiểm tra `zalo-rust.exe` ở tầng gốc của thư mục giải nén; nếu gói `.zip` tự đóng gói chứa thư mục bao ngoài (vd `zalo-rust-windows-x64/zalo-rust.exe`), quá trình swap sẽ báo lỗi không tìm thấy file thực thi.
4. **Quy trình phát hành đang dựa vào GitHub Actions:** [.github/workflows/release.yml](file:///d:/VNPT/Source/github.com/zalo-rust/.github/workflows/release.yml) tự kích hoạt mỗi khi push tag `v*`. Ngoài ra, trên remote `khuongnv/zalo-rust` hiện chưa có tag (`git ls-remote --tags origin` rỗng) và chưa có GitHub Release nào (`gh release list` rỗng), dù local đã có `v1.0.0`, `v1.0.1`, `v1.1.0`.

---

## 2. Kế hoạch thay đổi chi tiết

### 2.1. Đồng bộ toàn bộ đường dẫn GitHub hệ thống (`khuongnv/zalo-rust`)
1. Cập nhật các hằng số trong [src/system/updater.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/updater.rs#L31-L40):
   - `GITHUB_REPO = "khuongnv/zalo-rust"`
   - `GITHUB_URL = "https://github.com/khuongnv/zalo-rust"`
   - `RELEASES_URL = "https://github.com/khuongnv/zalo-rust/releases"`
   - `ISSUES_URL = "https://github.com/khuongnv/zalo-rust/issues"`
   - `LATEST_MANIFEST_URL = "https://github.com/khuongnv/zalo-rust/releases/latest/download/latest.json"`
   - `LATEST_API_URL = "https://api.github.com/repos/khuongnv/zalo-rust/releases/latest"`
   - `RELEASES_API_URL = "https://api.github.com/repos/khuongnv/zalo-rust/releases?per_page=15"`
   - Cập nhật doc comment và toàn bộ URL mẫu trong `mod tests` (vẫn giữ test từ chối `evil-user` và `http://`).
2. Cập nhật [Cargo.toml](file:///d:/VNPT/Source/github.com/zalo-rust/Cargo.toml#L15), [packaging/windows/zalo-rust.iss](file:///d:/VNPT/Source/github.com/zalo-rust/packaging/windows/zalo-rust.iss#L15-L17), [scripts/generate-latest-json.py](file:///d:/VNPT/Source/github.com/zalo-rust/scripts/generate-latest-json.py#L7,L80), [SECURITY.md](file:///d:/VNPT/Source/github.com/zalo-rust/SECURITY.md#L5,L11), và [.agents/rules/security-and-license.md](file:///d:/VNPT/Source/github.com/zalo-rust/.agents/rules/security-and-license.md#L13).

### 2.2. Nâng cấp Self-Hosted Auto-Updater trong `src/system/updater.rs`
1. **Fallback đầy đủ từ GitHub Releases API (`assets[]` + `SHA256SUMS.txt` / `digest`):**
   - Mở rộng `GithubLatestRelease` với `assets: Vec<GithubReleaseAsset>` (`name`, `browser_download_url`, `size`, `digest: Option<String>`).
   - Khi `latest.json` không khả dụng (`404` hoặc lỗi đọc manifest tĩnh), fallback sang `LATEST_API_URL` (và bỏ qua bản `draft`), tự khớp asset theo `current_platform_key()`:
     - `windows-x86_64-zip` / `windows-aarch64-zip`: ưu tiên `.zip` chứa `windows` (không lấy `Setup` installer làm payload swap), hoặc `.exe` portable nếu không có `.zip`.
     - `linux-x86_64-appimage` / `linux-aarch64-appimage`: `.AppImage`.
     - `macos-aarch64-tar` / `macos-x86_64-tar`: `.app.tar.gz`.
   - Xác thực URL qua `is_allowed_download_url(&asset.browser_download_url)` (chỉ cho phép HTTPS `github.com/khuongnv/zalo-rust/releases/...` và các CDN release chính thức của GitHub).
   - Trích `sha256` từ `asset.digest` (`"sha256:<hex>"`) hoặc tải file `SHA256SUMS.txt` từ cùng release (nếu có) để điền `UpdateRelease::sha256`, giữ nguyên cơ chế bắt buộc khớp SHA-256 trong [`download_and_verify`](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/updater.rs#L782-L794) (và xác minh Ed25519 nếu binary có nhúng `ZALUX_UPDATER_PUBKEY`).
   - Bổ sung unit test mới cho fallback GitHub API `assets[]` + parse `digest`/`SHA256SUMS.txt`.
2. **Hỗ trợ giải nén `.zip` có hoặc không có thư mục bao ngoài trên Windows:**
   - Trong [`extract_windows_exe_from_zip`](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/updater.rs#L986-L1034), tìm `zalo-rust.exe` ở root `extract_dir` hoặc tối đa 1 cấp thư mục con, đồng thời dùng đúng `bundle_root` đó khi gọi `sync_windows_bundle_dir` để đồng bộ `bin/ffmpeg.exe`, `bin/ffprobe.exe`, `zalo-rust.png`, `zalo-rust.ico`.

### 2.3. Loại bỏ phụ thuộc GitHub Action cho Release & Tạo script Self-Host Release
1. **Không dùng GitHub Actions để build/release:**
   - Gỡ bỏ hoặc vô hiệu hoá trigger tự động `push: tags: ['v*']` trong [.github/workflows/release.yml](file:///d:/VNPT/Source/github.com/zalo-rust/.github/workflows/release.yml) (hoặc xoá hẳn `.github/workflows/release.yml` theo yêu cầu *"không dùng github action"* để push tag `v*` không kích hoạt workflow Actions).
   - Cập nhật [docs/PACKAGING.md](file:///d:/VNPT/Source/github.com/zalo-rust/docs/PACKAGING.md) mô tả quy trình build & phát hành self-host trực tiếp bằng máy cá nhân + `gh release`.
2. **Thêm script đóng gói & đẩy release tại máy (`scripts/publish-release.ps1`):**
   - Đọc `version` từ [Cargo.toml](file:///d:/VNPT/Source/github.com/zalo-rust/Cargo.toml), chạy build `--release --bin zalo-rust` (nhúng `ZALUX_UPDATER_PUBKEY` nếu có biến môi trường khoá công khai local, không lưu khoá bí mật trong repo).
   - Đóng gói `dist/release-assets/zalo-rust-windows-x64.zip` (kèm `zalo-rust.exe`, `zalo-rust.ico`, `zalo-rust.png`, và `bin/ffmpeg.exe` + `bin/ffprobe.exe` nếu có sẵn từ `Gyan.FFmpeg`) và installer `ZaloRust-Setup-x64.exe` (nếu có Inno Setup `ISCC.exe`).
   - Gọi `python scripts/generate-latest-json.py --version <ver> --repo khuongnv/zalo-rust --assets-dir dist/release-assets --notes ...` để sinh `latest.json` + `SHA256SUMS.txt`.
   - Kiểm tra cú pháp Python bằng `python -m py_compile scripts/generate-latest-json.py`.

### 2.4. Đẩy bản build lên GitHub Release & tạo các tag tương ứng
1. Kiểm tra lại trạng thái nhánh `main`, commit các thay đổi sạch sẽ (tách biệt hoặc kèm theo `process-log`), đồng bộ tag:
   - Đẩy các tag lịch sử (`v1.0.0`, `v1.0.1`) lên `origin`.
   - Tăng phiên bản hoặc gắn tag bản phát hành hiện tại (ví dụ tạo mới tag `v1.1.1` sau khi cập nhật phiên bản trong [Cargo.toml](file:///d:/VNPT/Source/github.com/zalo-rust/Cargo.toml), hoặc đặt `v1.1.0` trỏ đúng commit phát hành mới nhất) rồi push tag lên `origin`.
   - Dùng `gh release create` (qua CLI `gh` đã đăng nhập `khuongnv`) tải toàn bộ `zalo-rust-windows-x64.zip`, `latest.json`, `SHA256SUMS.txt` (và installer nếu có) lên GitHub Release trên `https://github.com/khuongnv/zalo-rust/releases`.

## 3. Kế hoạch kiểm chứng (Verification Gate)
Sau khi hoàn tất chỉnh sửa mã nguồn:
- Chạy `cargo check`, `cargo test`, `cargo test -p zalo-app`, `cargo clippy --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future` (kèm `--release` trên MSVC Windows).
- Chạy `python -m py_compile scripts/generate-latest-json.py`.
- Xác minh `latest.json` và `gh release view` trên `khuongnv/zalo-rust`, kiểm tra URL allowlist và kiểm tra thực tế app nhận diện đúng `khuongnv/zalo-rust` khi bấm **Kiểm tra** cập nhật.
