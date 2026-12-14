# Zalo Rust (`zalo-rust`)

> **Dự án phát triển cá nhân, phi thương mại** — ứng dụng nhắn tin & gọi điện máy tính viết thuần **Rust** trên **GPUI** (không Electron, không WebView).

> **Ghi nhận mã nguồn gốc (Upstream):**  
> Dự án này được tách ra và phát triển dựa trên mã nguồn gốc **Zalux (`zalux-r`)** tại [github.com/todo-laterx/zalux-r](https://github.com/todo-laterx/zalux-r).  
> Mọi chỉnh sửa trong kho mã nguồn này phục vụ mục đích **nghiên cứu, học tập và sử dụng cá nhân, hoàn toàn không nhằm mục đích thương mại**.

---

## Giới thiệu

Ứng dụng được xây dựng bằng **Rust** và **GPUI** (engine dựng giao diện GPU của Zed), biên dịch trực tiếp xuống API đồ họa gốc của từng hệ điều hành (**DirectX** trên Windows, **Metal** trên macOS, **Vulkan** trên Linux) nhằm tối ưu hiệu năng và bộ nhớ so với các ứng dụng nền Electron/WebView.

### Tính năng kế thừa từ mã nguồn gốc Zalux

- **Gọn nhẹ & đa nền tảng:** Chạy trực tiếp trên Windows (10 1903+ / 11 x64), macOS (Apple Silicon & Intel) và Linux (Wayland & X11).
- **Nhắn tin & làm việc:** Định dạng văn bản, gửi ảnh/video/tệp, Lightbox, sticker động, emoji, bình chọn nhóm (Poll), nhắc hẹn.
- **Nghe gọi 1:1 & họp nhóm:** Engine gọi thoại/video thuần Rust (Opus, H.264, SRTP/Zavi SFU), hỗ trợ chia sẻ màn hình.
- **Quyền riêng tư & dữ liệu cục bộ:** Mã hóa SQLCipher AES-256 kết hợp OS Keyring, tìm kiếm ngoại tuyến FTS5 tiếng Việt không dấu, ẩn hội thoại bằng mã PIN (Argon2id), lưu tin nhắn đã thu hồi.

---

## Cấu trúc dự án

```text
src/                       Giao diện GPUI, AppStore, tích hợp hệ thống & auto-updater
  src/main.rs              Khởi chạy GPUI + Tokio, quản lý cửa sổ chính & cửa sổ gọi
  src/app/                 AppStore, event pump realtime, actions (chat/social/media/call/updater)
  src/ui/                  Thành phần giao diện thuần GPUI (rail, sidebar, chat, composer, settings…)
  src/system/              System tray, dock badge, thông báo, âm thanh, window_state, updater
crates/
  crates/zalo-core/        Giao thức lõi: login QR, mã hóa, HTTP envelope, WS, sync-v2, call
  crates/zalo-app/         AppCore, SQLCipher + FTS5, realtime, sync, call 1:1 & nhóm, media
  crates/zalo-media/       Codec & thiết bị âm thanh/hình ảnh (Opus, H.264, PipeWire/cpal)
scripts/                   Script đóng gói & phát hành
docs/                      Tài liệu đóng gói (PACKAGING.md)
```

---

## Tự biên dịch & kiểm thử

```bash
# Chạy chế độ phát triển
cargo run

# Kiểm tra biên dịch, clippy và toàn bộ unit test
cargo check
cargo test
cargo test -p zalo-app
cargo clippy --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future
```

Xem chi tiết thư viện hệ thống và hướng dẫn đóng gói từng nền tảng tại [docs/PACKAGING.md](docs/PACKAGING.md).

---

## Giấy phép, Nguồn gốc & Miễn trừ trách nhiệm

- **Mã nguồn gốc:** Dựa trên dự án **Zalux (`zalux-r`)** — [https://github.com/todo-laterx/zalux-r](https://github.com/todo-laterx/zalux-r). Xin gửi lời cảm ơn tới tác giả và cộng đồng đã xây dựng mã nguồn gốc.
- **Giấy phép:** Tuân thủ giấy phép **GNU GPL v3.0 (`GPL-3.0-only`)** của dự án gốc — xem chi tiết tại [LICENSE](LICENSE).
- **Nhãn hiệu:** Tôn trọng chính sách nhãn hiệu của dự án gốc tại [TRADEMARK.md](TRADEMARK.md). Dự án cá nhân này không đại diện cho bản phát hành chính thức của Zalux.
- **Tính chất phi thương mại & Miễn trừ liên kết:** Đây là dự án phát triển cá nhân, phi lợi nhuận, **không nhằm mục đích thương mại**, và **không thuộc, không được tài trợ hay liên kết** với Công ty Cổ phần VNG hoặc Zalo. Tên gọi **"Zalo"** là nhãn hiệu đã đăng ký của Công ty Cổ phần VNG.
- **Cung cấp nguyên trạng (AS-IS):** Phần mềm được sử dụng theo điều khoản của GNU GPL v3.0, không kèm bất kỳ cam kết hay bảo đảm nào; người dùng tự chịu trách nhiệm đối với mọi rủi ro trong quá trình sử dụng.
