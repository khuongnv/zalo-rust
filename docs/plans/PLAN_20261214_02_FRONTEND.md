# Kế hoạch triển khai Frontend & Landing Page (`20261214-02`)

## 1. Phạm vi giao diện cần cập nhật
1. **Trang giới thiệu & tải về (`docs/site/`):**
   - [docs/site/app.js](file:///d:/VNPT/Source/github.com/zalo-rust/docs/site/app.js#L4-L8): hiện đang trỏ `REPO_LATEST_JSON`, `GITHUB_API_LATEST`, `RELEASES_PAGE` về `todo-laterx/zalux-r`. Cần đổi toàn bộ về `khuongnv/zalo-rust`.
   - [docs/site/index.html](file:///d:/VNPT/Source/github.com/zalo-rust/docs/site/index.html#L31,L84,L599,L603,L611-L612,L635-L638): đổi các liên kết header/hero (`GitHub`), nút tải chính (`releases/latest`), pill `.exe`/`.zip`, và các liên kết footer (`Mã nguồn GitHub`, `Bản phát hành`, `Giấy phép GPL-3.0-only`, `Lưu ý pháp lý`) về `https://github.com/khuongnv/zalo-rust`.
2. **Giao diện Cài đặt & Cập nhật trong GPUI ([src/ui/settings.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/settings.rs)):**
   - Các liên kết footer ở tab Hệ thống (`updater::GITHUB_URL`, `updater::RELEASES_URL`, `updater::ISSUES_URL` tại dòng 2920–2934) sẽ tự động trỏ đúng về `github.com/khuongnv/zalo-rust` sau khi cập nhật hằng số trong `src/system/updater.rs`.
   - Rà soát phần hiển thị trạng thái `UpdatePhase::Available` / `ReadyToRestart` / `Error` trong [src/ui/settings.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/settings.rs#L2353-L2568) để đảm bảo khi có bản mới từ GitHub Release (kể cả qua `latest.json` lẫn fallback GitHub API có asset + SHA-256), nút hành động hiển thị đúng **"Cập nhật"** (self-update trực tiếp trong app) và có thông báo rõ ràng nếu nền tảng đang kiểm tra không có gói tương ứng.

## 2. Nguyên tắc GPUI & Kiểm chứng
- Không chặn luồng UI chính; toàn bộ network check, tải file và băm SHA-256 vẫn chạy trên Tokio qua [`updater_actions`](file:///d:/VNPT/Source/github.com/zalo-rust/src/app/updater_actions.rs) và đẩy trạng thái về `Entity<AppStore>`.
- Kiểm tra bằng `cargo check` / `cargo build --release --bin zalo-rust` và kiểm tra các liên kết trong `docs/site/` không còn tham chiếu nhầm `todo-laterx/zalux-r`.
