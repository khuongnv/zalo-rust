# Kế hoạch triển khai Backend, Asset & Packaging — Thay thế App Icon Zalux (`20261214-01`)

## 1. Bối cảnh & Hiện trạng thực tế

### 1.1. Bộ icon cũ cần loại bỏ
Qua rà soát toàn bộ mã nguồn và tài nguyên trong repository:
- `assets/zalux.png`: PNG `512×512` RGBA (`53,928` bytes), icon cũ nền xanh chữ `Zx` trong bong bóng chat trắng, nền 4 góc trong suốt (`topLeft=(0,0,0,0)`), vùng chứa icon chiếm toàn khung `(0,0)–(511,511)`.
- `assets/zalux.ico`: ICO `48,471` bytes gồm 7 kích thước `32bpp` (`16×16`, `24×24`, `32×32`, `48×48`, `64×64`, `128×128`, `256×256`) dựng từ icon `Zx` cũ.

### 1.2. Nguồn icon mới & vấn đề tiền xử lý
- `assets/Icon_App_Zalo_Rust.png` (hiện là tệp untracked trong `assets/`, trùng thiết kế với ảnh người dùng tải lên): PNG `2048×2048` RGBA (`2,363,021` bytes) — biểu tượng khiên trắng chứa silhouette người dùng + chữ `Z` trên nền xanh dương bo góc kèm dải băng `RUST` màu cam-đỏ ở góc trên bên phải.
- **Phát hiện quan trọng:** Tệp gốc `assets/Icon_App_Zalo_Rust.png` đang có **nền trắng đục** (`(255,255,255,255)` ở cả 4 góc) và phần squircle xanh thực tế chỉ nằm trong bounding box `(408,408)–(1638,1640)` (`1231×1233` px, ~60% chiều rộng canvas). Nếu đem thay trực tiếp vào `assets/zalux.png` hoặc `assets/zalux.ico` mà không crop & tách nền, icon hiển thị trên Dock/Taskbar/System Tray/Titlebar sẽ bị nhỏ xíu và nằm lọt thỏm trong một ô vuông trắng.

### 1.3. Các điểm nhúng & đồng bộ icon ở Backend / System / Packaging
1. **Nhúng compile-time vào binary:**
   - [src/main.rs#L355](file:///d:/VNPT/Source/github.com/zalo-rust/src/main.rs#L355): `include_bytes!("../assets/zalux.png")` cho `WindowOptions::icon`.
   - [src/system/tray.rs#L269](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/tray.rs#L269): `base_icon_rgba` đọc `include_bytes!("../../assets/zalux.png")` cho system tray (`TRAY_ICON_SIZE = 32`, `WINDOW_ICON_SIZE = 64`) và vẽ badge chưa đọc (`bake_badge` tại góc trên bên phải).
   - [build.rs#L2-L9](file:///d:/VNPT/Source/github.com/zalo-rust/build.rs#L2-L9) & [packaging/windows/zalux-r.rc#L2](file:///d:/VNPT/Source/github.com/zalo-rust/packaging/windows/zalux-r.rc#L2): nhúng `assets/zalux.ico` vào resource của `zalux-r.exe` trên Windows.
2. **Đóng gói đa nền tảng (giữ nguyên tên tệp chuẩn `assets/zalux.png` & `assets/zalux.ico`):**
   - Linux `.deb` / `.rpm`: [Cargo.toml#L86,L94](file:///d:/VNPT/Source/github.com/zalo-rust/Cargo.toml#L86-L94), [scripts/package-linux.sh#L36,L80,L108-L109](file:///d:/VNPT/Source/github.com/zalo-rust/scripts/package-linux.sh#L36), [packaging/linux/zalux-r.desktop#L7](file:///d:/VNPT/Source/github.com/zalo-rust/packaging/linux/zalux-r.desktop#L7) (`Icon=zalux-r`).
   - Windows Installer / Portable: [packaging/windows/zalux.iss#L27,L43-L44,L50-L51,L55](file:///d:/VNPT/Source/github.com/zalo-rust/packaging/windows/zalux.iss#L27), [.github/workflows/release.yml#L216-L217](file:///d:/VNPT/Source/github.com/zalo-rust/.github/workflows/release.yml#L216-L217).
   - macOS `.app` / `.icns`: [.github/workflows/release.yml#L260-L271,L358-L368](file:///d:/VNPT/Source/github.com/zalo-rust/.github/workflows/release.yml#L260-L271) dùng `sips` + `iconutil` dựng `Zalux.icns` từ `assets/zalux.png`.
3. **Lỗi kẹt icon cũ khi người dùng nâng cấp phiên bản (Root cause cần xử lý trong Rust):**
   - **Linux hicolor cache (`src/system/appicon.rs`):** Hàm [`install_into`](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/appicon.rs#L106-L117) hiện kiểm tra `if !icon_path.exists()` trước khi ghi `$XDG_DATA_HOME/icons/hicolor/256x256/apps/zalux-r.png`. Người dùng Linux đã từng chạy bản cũ sẽ giữ nguyên file `zalux-r.png` mang logo `Zx` cũ mãi mãi dù đã cập nhật binary/AppImage mới.
   - **Windows Toast AUMID (`src/system/notification.rs`):** Hàm [`ensure_windows_aumid_registered`](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/notification.rs#L462-L465) kiểm tra `if !icon_path.is_file()` trước khi ghi `%APPDATA%/.../zalux.png` cho `IconUri` trong Registry. Người dùng nâng cấp sẽ tiếp tục thấy icon `Zx` cũ trên Windows Toast notification.
   - **Windows Auto-Updater (`src/system/updater.rs`):** Hàm [`sync_windows_bundle_dir`](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/updater.rs#L963-L969) chỉ chép `["zalux.png", "zalux.ico"]` từ gói cập nhật `.zip` sang `install_dir` khi `!dst.is_file()`. Shortcut Windows (trỏ `IconFilename: "{app}\zalux.ico"`) và Registry `IconUri` (`{app}\zalux.png`) trong bản cài đặt sẵn sẽ không được làm mới sau auto-update.

---

## 2. Kế hoạch thay đổi chi tiết

### 2.1. Tạo bộ asset icon mới & loại bỏ icon cũ
1. **Tiền xử lý ảnh gốc (`assets/Icon_App_Zalo_Rust.png` → `assets/zalux.png`):**
   - Crop sát vùng bounding box squircle (~`1231×1233` px, căn vuông `1:1`).
   - Tách nền trắng bên ngoài squircle thành alpha `0` bằng flood-fill từ 4 góc (chỉ xử lý vùng ngoài squircle, bảo toàn tuyệt đối các phần tử trắng bên trong khiên/người/chữ `Z`) kèm làm mịn biên (anti-aliasing) để 4 góc bo tròn mượt.
   - Xuất `assets/zalux.png` chuẩn `512×512` RGBA PNG (thay thế hoàn toàn icon `Zx` cũ).
2. **Tạo `assets/zalux.ico` đa độ phân giải:**
   - Sinh từ ảnh đã tách nền với đầy đủ 7 kích thước `32bpp` PNG-encoded/RGBA chuẩn Windows: `16×16`, `24×24`, `32×32`, `48×48`, `64×64`, `128×128`, `256×256` (thay thế `assets/zalux.ico` cũ).
3. **Dọn dẹp tệp thô / icon cũ:**
   - Xoá `assets/Icon_App_Zalo_Rust.png` sau khi đã sinh xong `assets/zalux.png`, `assets/zalux.ico` và các asset web tương ứng để tránh tồn dư file nhị phân `2.36 MB` không được tham chiếu trong `assets/`.

### 2.2. Cập nhật logic nâng cấp icon trên máy người dùng (Rust)
1. **`src/system/appicon.rs` (Linux XDG hicolor icon):**
   - Giữ nguyên nguyên tắc tôn trọng icon do người dùng tự thay thủ công (đáp ứng test `install_respects_existing_icon`), đồng thời tự động nâng cấp được icon do Zalux từng cài trước đó:
     - Lưu/so khớp chữ ký SHA-256 (hoặc sidecar marker trong thư mục cache hoặc tính SHA-256 của icon đang có) so với: (a) hash của bản 256×256 cũ (`Zx`) đã biết, và (b) hash quản lý gần nhất nếu lưu sidecar/bytes.
     - Cụ thể đơn giản và không tạo file rác trong `hicolor`: ghi nhận hằng số SHA-256 của bản `256×256` từ `zalux.png` cũ (`LEGACY_ICON_SHA256`, tính từ `resize_png` trước khi thay asset) và kiểm tra nếu `!icon_path.exists()` hoặc SHA-256 của file hiện tại bằng `LEGACY_ICON_SHA256` (và khác bytes mới) thì ghi đè bản `256×256` mới. File custom của user (ví dụ `b"user icon bytes"` trong unit test hoặc icon user tự vẽ) có hash khác → được giữ nguyên tuyệt đối.
     - Bổ sung unit test mới trong `src/system/appicon.rs` kiểm chứng nâng cấp khi gặp `LEGACY_ICON_SHA256` nhưng vẫn giữ nguyên icon tùy biến.
2. **`src/system/notification.rs` (Windows Toast `IconUri`):**
   - Tại [`ensure_windows_aumid_registered`](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/notification.rs#L462-L465): so sánh nội dung `std::fs::read(&icon_path)` với `include_bytes!("../../assets/zalux.png")`; chỉ bỏ qua ghi đĩa khi bytes trùng khớp, ngược lại ghi đè để Toast notification luôn cập nhật icon mới.
3. **`src/system/updater.rs` (Windows auto-updater `.zip`):**
   - Tại [`sync_windows_bundle_dir`](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/updater.rs#L963-L969): nếu `src.is_file()` và (`!dst.is_file()` hoặc nội dung `dst` khác `src`), chép đè an toàn qua tệp tạm `.zalux-update.tmp` rồi `fs::rename(&tmp, &dst)` (tương tự cơ chế cho `ffmpeg.exe`, bỏ qua nếu đang bị OS khóa file).
   - Cập nhật/bổ sung unit test tại [`src/system/updater.rs#L1220`](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/updater.rs#L1220) để kiểm chứng trường hợp `zalux.png` / `zalux.ico` cũ đã tồn tại trong `install_dir` được cập nhật theo gói mới.

### 2.3. Kiểm tra tương thích badge tray & tài liệu
- **`src/system/tray.rs`:** Kiểm tra kết quả `base_icon_rgba` + `bake_badge` trên icon mới ở cỡ `32×32` và `64×64` (badge đỏ viền trắng vẽ ở góc trên phải đè lên một phần góc dải băng `RUST` khi có tin chưa đọc; unit test `base_icon_sizes_and_badge_bake` kiểm tra pixel alpha & pixel đỏ vẫn phải đạt).
- **Packaging & CI:** Giữ nguyên đường dẫn chuẩn `assets/zalux.png` và `assets/zalux.ico` nên `Cargo.toml`, `build.rs`, `packaging/windows/zalux-r.rc`, `packaging/windows/zalux.iss`, `packaging/linux/zalux-r.desktop`, `scripts/package-linux.sh`, `.github/workflows/release.yml` tự động sử dụng bộ icon mới mà không cần đổi tên tệp.

---

## 3. Kế hoạch kiểm chứng (Verification Gate)
1. Kiểm tra kích thước, độ trong suốt 4 góc và bảng độ phân giải nhúng của `assets/zalux.png` (`512×512`, RGBA) và `assets/zalux.ico` (7 entries `16..256`).
2. Chạy đầy đủ cổng kiểm chứng bắt buộc theo `.agents/rules/verification.md`:
   - `cargo check`
   - `cargo test`
   - `cargo test -p zalo-app`
   - `cargo clippy --bin zalux-r -- -D clippy::correctness -D clippy::let_underscore_future`
3. Kiểm tra `git status` xác nhận không còn sót `assets/Icon_App_Zalo_Rust.png` hay icon `Zx` cũ.

---

## 4. Rollback Notes
- Toàn bộ asset cũ (`assets/zalux.png`, `assets/zalux.ico`) và mã Rust đang được theo dõi trong Git; có thể khôi phục tức thì bằng `git checkout -- assets/ src/` nếu cần quay lại phiên bản cũ.
