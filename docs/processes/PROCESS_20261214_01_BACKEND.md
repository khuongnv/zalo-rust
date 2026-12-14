# Nhật ký thực thi Backend, Asset & Packaging — Đổi App Icon & Đổi tên thành Zalo Rust (`20261214-01`)

## 1. Tóm tắt phạm vi đã thực hiện
- Loại bỏ toàn bộ icon ứng dụng cũ (`Zx`) và chuyển sang bộ icon mới (khiên trắng + silhouette người + chữ `Z` + dải băng `RUST` trên nền xanh dương bo góc), được crop sát squircle `(408,408)–(1640,1640)` và tách nền trắng 4 góc trong suốt với khử răng cưa biên.
- Đổi tên ứng dụng, binary, định danh gói, desktop entry, Windows AUMID/installer, macOS `.app` bundle và CI/CD từ **Zalux / `zalux-r`** sang **Zalo Rust / `zalo-rust`** (giữ nguyên `me.zalo.lite.unofficial` data dir, `HKDF_SALT` vault, và upstream GitHub repo URL `todo-laterx/zalux-r` theo `.agents/rules/security-and-license.md` để không làm mất dữ liệu/phiên đăng nhập hoặc phá vỡ kiểm tra bảo mật).
- Bổ sung cơ chế tự làm mới icon trên máy người dùng khi nâng cấp phiên bản ở Linux (`appicon.rs`), Windows Toast AUMID (`notification.rs`) và Windows Auto-Updater (`updater.rs`).

## 2. Danh sách tệp thay đổi / thêm / xoá

### Assets
- **Tạo mới / thay thế:**
  - [assets/zalo-rust.png](file:///d:/VNPT/Source/github.com/zalo-rust/assets/zalo-rust.png) (`512×512` RGBA PNG, 4 góc trong suốt `(0,0,0,0)`).
  - [assets/zalo-rust.ico](file:///d:/VNPT/Source/github.com/zalo-rust/assets/zalo-rust.ico) (`116,143` bytes, 7 độ phân giải `32bpp`: `16`, `24`, `32`, `48`, `64`, `128`, `256`).
- **Đã xoá:** `assets/zalux.png`, `assets/zalux.ico`, `assets/Icon_App_Zalo_Rust.png`.

### Cargo, Build & Packaging / CI
- [Cargo.toml](file:///d:/VNPT/Source/github.com/zalo-rust/Cargo.toml), [Cargo.lock](file:///d:/VNPT/Source/github.com/zalo-rust/Cargo.lock), [build.rs](file:///d:/VNPT/Source/github.com/zalo-rust/build.rs): đổi package & binary `zalux-r` → `zalo-rust`, cập nhật metadata `.deb`/`.rpm` trỏ tới `assets/zalo-rust.png`, `zalo-rust.desktop`, `io.zalorust.ZaloRust.metainfo.xml`, `packaging/windows/zalo-rust.rc`, `assets/zalo-rust.ico`.
- [crates/zalo-core/Cargo.toml](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-core/Cargo.toml), [crates/zalo-app/Cargo.toml](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/Cargo.toml): cập nhật mô tả sang `Zalo Rust`.
- [packaging/linux/zalo-rust.desktop](file:///d:/VNPT/Source/github.com/zalo-rust/packaging/linux/zalo-rust.desktop) (thay `zalux-r.desktop`): `Name=Zalo Rust`, `Exec=zalo-rust %U`, `Icon=zalo-rust`, `StartupWMClass=zalo-rust`.
- [packaging/linux/io.zalorust.ZaloRust.metainfo.xml](file:///d:/VNPT/Source/github.com/zalo-rust/packaging/linux/io.zalorust.ZaloRust.metainfo.xml) (thay `io.zalux.ZaluxR.metainfo.xml`): `<id>io.zalorust.ZaloRust</id>`, `<name>Zalo Rust</name>`, `<launchable>zalo-rust.desktop</launchable>`, `<binary>zalo-rust</binary>`.
- [packaging/windows/zalo-rust.rc](file:///d:/VNPT/Source/github.com/zalo-rust/packaging/windows/zalo-rust.rc) (thay `zalux-r.rc`): trỏ `../../assets/zalo-rust.ico`.
- [packaging/windows/zalo-rust.iss](file:///d:/VNPT/Source/github.com/zalo-rust/packaging/windows/zalo-rust.iss) (thay `zalux.iss`): `AppName=Zalo Rust`, `DefaultDirName={autopf}\Zalo Rust`, `OutputBaseFilename=ZaloRust-Setup-x64`, `AppUserModelID: "me.zalorust.desktop"`, `zalo-rust.exe` / `.ico` / `.png`.
- [scripts/package-linux.sh](file:///d:/VNPT/Source/github.com/zalo-rust/scripts/package-linux.sh), [.github/workflows/release.yml](file:///d:/VNPT/Source/github.com/zalo-rust/.github/workflows/release.yml), [scripts/gen-updater-keys.py](file:///d:/VNPT/Source/github.com/zalo-rust/scripts/gen-updater-keys.py), [scripts/generate-latest-json.py](file:///d:/VNPT/Source/github.com/zalo-rust/scripts/generate-latest-json.py): cập nhật tên binary `zalo-rust`, `ZaloRust.app`, `ZaloRust.icns`, `ZaloRust-Setup-x64.exe`, `zalo-rust-windows-x64.zip`, `ZaloRust-macos-*.dmg/.app.tar.gz`, `ZaloRust-*.AppImage`.

### Rust Runtime, System Shell & Crates
- [src/main.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/main.rs): `include_bytes!("../assets/zalo-rust.png")`, `app_id: Some("zalo-rust")`, title `"Zalo Rust"`, macOS menu `"Zalo Rust"` / `"Quit Zalo Rust"`.
- [src/system/appicon.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/appicon.rs): `APP_ID = "zalo-rust"`, `MANAGED_MARKER = "# Managed by Zalo Rust"`, `Name=Zalo Rust`; bổ sung tracking SHA-256 (`.managed-appicon.sha256` + `LEGACY_ICON_SHA256`) để tự nâng cấp icon do app quản lý nhưng vẫn bảo toàn icon người dùng tự đổi; dọn `zalux-r.desktop` cũ nếu có marker quản lý; bổ sung test `install_updates_managed_icon_when_marker_matches`.
- [src/system/dock_badge.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/dock_badge.rs): `DESKTOP_ID = "zalo-rust.desktop"`.
- [src/system/notification.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/notification.rs): `WINDOWS_AUMID = "me.zalorust.desktop"`, `appname("Zalo Rust")`, `DesktopEntry("zalo-rust")`, ghi `zalo-rust.png` từ `assets/zalo-rust.png` mỗi khi bytes trên đĩa khác bản nhúng.
- [src/system/single_instance.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/single_instance.rs): socket `zalo-rust.sock`, mutex `Local\ZaloRustSingleInstanceMutex_v1`, event `Local\ZaloRustShowMainEvent_v1`.
- [src/system/sound.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/sound.rs): ưu tiên `<data>/zalo-rust/sounds`, giữ fallback `<data>/zalux/sounds` nếu thư mục cũ đang tồn tại.
- [src/system/tray.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/tray.rs): `TRAY_TITLE = "Zalo Rust"`, `id() = "zalo-rust"`, menu `"Mở Zalo Rust"` / `"Open Zalo Rust"`, Win32 class `"ZaloRustTrayMessageWindow"`, nhúng `assets/zalo-rust.png`.
- [src/system/updater.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/updater.rs): `user_agent("zalo-rust/...")`, `zalo-rust.exe`, `ZaloRust.app`, đồng bộ `["zalo-rust.png", "zalo-rust.ico"]` trong `sync_windows_bundle_dir` khi file thiếu hoặc khác nội dung (qua `.zalux-update.tmp` atomic rename), cập nhật unit test `sync_windows_bundle_dir_copies_ffmpeg_tools_and_missing_assets`.
- [src/system/window_state.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/window_state.rs): autostart `zalo-rust.desktop` (dọn `zalux-r.desktop` cũ), Registry Run `"Zalo Rust"`, macOS `io.zalorust.ZaloRust.plist`.
- [src/system/zalo_emoji_font.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/zalo_emoji_font.rs), [src/api.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/api.rs), [src/selftest.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/selftest.rs), [src/app/updater_actions.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/app/updater_actions.rs), [src/app/video_player.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/app/video_player.rs).
- [crates/zalo-core/src/qr.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-core/src/qr.rs), [crates/zalo-app/src/sync.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/sync.rs), [crates/zalo-app/src/chat.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/chat.rs), [crates/zalo-media/src/audio.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-media/src/audio.rs).

### Tài liệu & Quy ước
- [AGENTS.md](file:///d:/VNPT/Source/github.com/zalo-rust/AGENTS.md), [.agents/rules/architecture.md](file:///d:/VNPT/Source/github.com/zalo-rust/.agents/rules/architecture.md), [.agents/rules/verification.md](file:///d:/VNPT/Source/github.com/zalo-rust/.agents/rules/verification.md), [README.md](file:///d:/VNPT/Source/github.com/zalo-rust/README.md), [CONTRIBUTING.md](file:///d:/VNPT/Source/github.com/zalo-rust/CONTRIBUTING.md), [SECURITY.md](file:///d:/VNPT/Source/github.com/zalo-rust/SECURITY.md), [docs/PACKAGING.md](file:///d:/VNPT/Source/github.com/zalo-rust/docs/PACKAGING.md).

## 3. Kết quả kiểm chứng
- **Pass:**
  - Kiểm tra toàn vẹn tài nguyên & tệp đóng gói: 8/8 tệp mới tồn tại, 8/8 tệp icon/đóng gói cũ đã xoá, không còn tham chiếu lỗi thời.
  - `python -m py_compile scripts/generate-latest-json.py scripts/gen-updater-keys.py`: exit code `0`.
  - `cargo metadata --offline --no-deps --format-version 1`: exit code `0` (cấu trúc `Cargo.toml` & `Cargo.lock` hợp lệ).
  - `cargo check --offline -p zalo-core`: exit code `0`.
- **Blocked bởi môi trường Windows host hiện tại (không liên quan thay đổi code):**
  - `cargo check --offline --bin zalux-r` (chạy trước khi đổi tên): thất bại ở `gpui-pre-macros v0.3.16` (`error[E0658]: use of unstable library feature 'trim_prefix_suffix'`) do `rustc` trên máy là `1.96.0 (2026-05-25)`.
  - `cargo check --offline -p zalo-app`: thất bại ở `openssl-sys v0.9.118` (`Command 'perl' not found`).
  - `cargo test --offline -p zalo-core --lib` & `cargo check --offline -p zalo-media`: thất bại ở `opusic-sys v0.7.7` (`program not found: cmake`).
  - Do đó `cargo test`, `cargo test -p zalo-app` và `cargo clippy --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future` chưa thể hoàn tất trên máy Windows này nếu chưa cài `perl`, `cmake` và toolchain Rust mới hơn `1.96.0` (hoặc chạy trên CI / Linux dev box).
