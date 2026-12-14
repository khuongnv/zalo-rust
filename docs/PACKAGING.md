# Cross-Platform Build & Packaging Guide (Zalo Rust — GPUI)

Zalo Rust (`zalo-rust`) uses **GPUI** (`gpui-pre` + `gpui-component`) with pure Rust native GPU rendering across **Linux** (Wayland/X11 + Vulkan), **Windows** (Win32 + DirectX), and **macOS** (AppKit + Metal), sharing `crates/zalo-core`, `crates/zalo-app`, and `crates/zalo-media` with zero WebView or GTK dependencies.

## Platform Architecture Summary

| Subsystem | Linux | Windows | macOS |
| :--- | :--- | :--- | :--- |
| UI Engine | GPUI (Wayland / X11 + Vulkan) | GPUI (Win32 + DirectX, `windows_subsystem = "windows"`) | GPUI (AppKit + Metal) |
| System Tray | `ksni` (pure DBus StatusNotifierItem + 32px pixel badge) | Pure Win32 `Shell_NotifyIconW` (`windows-sys` + 32px DIB pixel badge) | App window lifecycle (`NSStatusItem` optional) |
| Autostart | `~/.config/autostart/zalo-rust.desktop` | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` | `~/Library/LaunchAgents/io.zalorust.ZaloRust.plist` |
| Keyring | `sync-secret-service` (D-Bus) | `windows-native` (Credential Manager) | `apple-native` (Keychain) |
| Data Dir | `$XDG_DATA_HOME/me.zalo.lite.unofficial` | `%APPDATA%\me.zalo.lite.unofficial` | `~/Library/Application Support/me.zalo.lite.unofficial` |
| Camera Capture | `ffmpeg -f v4l2` (auto IR filter via sysfs/v4l2) | `ffmpeg -f dshow` (auto IR filter + UVC resolution scaling) | `ffmpeg -f avfoundation` |
| Screen Share | `xdg-desktop-portal` ScreenCast (PipeWire/GStreamer) + `x11grab` fallback | `ffmpeg -f gdigrab -i desktop` | `ffmpeg -f avfoundation` (`Capture screen 0`) |
| Sound Playback | `gst-play-1.0` / `pw-play` / `paplay` / `aplay` | `ffplay` (`CREATE_NO_WINDOW`) | `afplay` |
| Auto-Updater | Atomic `rename()` on `.AppImage` / portable binary | Atomic `.old` swap + `.zip` extraction (`CREATE_NO_WINDOW`) | `.app.tar.gz` bundle swap + `open -n` |

---

## Local Builds

### Linux (`.rpm`, `.deb`, `.AppImage`)

#### Fedora / RHEL (`.rpm`)
```bash
sudo dnf install -y vulkan-loader-devel wayland-devel libxkbcommon-devel \
  libxkbcommon-x11-devel libxcb-devel fontconfig-devel alsa-lib-devel opus-devel rpm-build
./scripts/package-linux.sh rpm
```
Note: `build.rs` automatically resolves `/usr/lib64/libxkbcommon-x11.so.0` into `OUT_DIR` if `libxkbcommon-x11-devel` is not installed.

#### Debian / Ubuntu (`.deb`)
```bash
sudo apt install -y libvulkan-dev libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev \
  libxcb1-dev libfontconfig1-dev libasound2-dev libopus-dev pkg-config dpkg-dev
./scripts/package-linux.sh deb
```

#### Universal Linux (`.AppImage`)
```bash
./scripts/package-linux.sh appimage
```

### Windows (`x86_64-pc-windows-msvc`)
1. Install **Visual Studio Build Tools** (Desktop development with C++), **CMake** (for `opus-sys`), **Strawberry Perl** + **NASM** (for `bundled-sqlcipher-vendored-openssl`), and **Inno Setup 6** (for `ZaloRust-Setup-x64.exe`).
2. Install `ffmpeg` (`winget install Gyan.FFmpeg`) at runtime if using video calls / screen sharing.
3. Build (`build.rs` embeds `assets/zalo-rust.ico` into `zalo-rust.exe` automatically via `embed-resource`):
   ```powershell
   cargo build --release --bin zalo-rust
   & "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" "packaging\windows\zalo-rust.iss"
   ```
   CI produces **both** `ZaloRust-Setup-x64.exe` (user-level install into `%LOCALAPPDATA%\Programs\Zalo Rust` with Start Menu/Desktop shortcuts & Uninstaller — zero UAC) **and** `zalo-rust-windows-x64.zip` (Portable + Auto-Updater payload).

### macOS (`aarch64-apple-darwin` / `x86_64-apple-darwin`)
1. Install Xcode Command Line Tools and `brew install opus pkg-config`.
2. Build:
   ```bash
   cargo build --release --bin zalo-rust
   ```
   *(CI automatically converts `assets/zalo-rust.png` into a Retina `ZaloRust.icns`, bundles `libopus.dylib` into `ZaloRust.app/Contents/Frameworks/`, ad-hoc signs the bundle, and produces both `ZaloRust-macos-<arch>.dmg` with an `/Applications` drag-and-drop shortcut and `ZaloRust-macos-<arch>.app.tar.gz` for in-app Auto-Updates).*

---

## Self-Hosted GitHub Releases & Auto-Updater Signing

Zalo Rust phát hành **trực tiếp từ máy build (self-hosted)** lên GitHub Releases, không phụ thuộc GitHub Actions:

1. **(Tuỳ chọn) Tạo khoá ký Ed25519 cục bộ một lần** *(lưu riêng, tuyệt đối không commit private key)*:
   ```bash
   python3 scripts/gen-updater-keys.py
   ```
   Khi muốn ký manifest bằng Ed25519, đặt biến môi trường `ZALUX_UPDATER_PUBKEY` lúc biên dịch và `UPDATER_SIGNING_KEY` lúc chạy `scripts/generate-latest-json.py`.
2. **Đóng gói & phát hành trên Windows (self-host):**
   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts/publish-release.ps1 -Notes "Zalo Rust self-hosted release"
   ```
   Script sẽ tự:
   - Đọc `version` từ `Cargo.toml`, build `cargo build --release --bin zalo-rust` (qua MSVC Developer Environment nếu có).
   - Đóng gói `dist/release-assets/zalo-rust-windows-x64.zip` (kèm `zalo-rust.exe`, icon và `bin/ffmpeg.exe` + `bin/ffprobe.exe` nếu có trên máy) và `ZaloRust-Setup-x64.exe` (nếu cài sẵn Inno Setup 6).
   - Sinh `latest.json` và `SHA256SUMS.txt` bằng `scripts/generate-latest-json.py --repo khuongnv/zalo-rust`.
   - Tạo tag `v<version>` (nếu chưa có), push tag lên `origin` và tải toàn bộ asset lên GitHub Release qua `gh release create` / `gh release upload`.
3. **Đóng gói trên Linux / macOS:** tạo asset bằng `./scripts/package-linux.sh appimage` hoặc bundle `ZaloRust.app`, đặt vào thư mục `dist/release-assets/`, chạy `scripts/generate-latest-json.py --repo khuongnv/zalo-rust --version <ver> --assets-dir dist/release-assets` rồi tải lên cùng GitHub Release qua `gh release upload`.
