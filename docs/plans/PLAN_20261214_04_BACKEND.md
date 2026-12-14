# Kế hoạch triển khai Backend, Scheduler & Tool Xem lại (`20261214-04`)

## 1. Phạm vi chức năng (Chỉ Gói Backup Mã hoá Độc lập · Thủ công + Đặt lịch ngày)
1. **Xuất Gói Backup Mã hoá Độc lập** gồm toàn bộ tin nhắn (`messages.sqlite.enc`) + toàn bộ ảnh/media (`media/*.enc`) + `manifest.json`.
2. **Chạy được theo 2 cơ chế:**
   - **Thủ công (Manual):** người dùng bấm **Sao lưu ngay**, chọn thư mục đích + mật khẩu (hoặc dùng mật khẩu lịch đã lưu), tuỳ chọn tải bù ảnh cũ chưa về máy.
   - **Đặt lịch tự động theo ngày (Daily Scheduler):** tự động chạy mỗi ngày 1 lần tại giờ hẹn `HH:MM` (có cơ chế catch-up nếu máy ngủ qua giờ hẹn rồi mở lại trong ngày), xoay vòng giữ `N` bản `daily` gần nhất, giữ nguyên mọi bản `manual`.
3. **Tool riêng & Chế độ xem lại bản Backup đã mã hoá (`Offline Read-Only Viewer`).**

---

## 2. Thiết kế Backend Chi tiết

### 2.1. Module lõi Backup & Mã hoá (`crates/zalo-app/src/backup.rs`)
1. **Pha 1 — Tải bù ảnh/media còn thiếu (`prefetch_missing_media`, tuỳ chọn):**
   - Quét `messages` có `msg_type IN ('chat.photo','chat.doodle','chat.video.msg','chat.video','chat.file','share.file')` chưa có file hợp lệ trong `local_files` / trên đĩa.
   - Chạy nền qua `spawn_bg` với đồng thời tối đa thấp (2–3 luồng) + throttle nhẹ qua `save_for_thread` ([media.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/media.rs#L515-L596)), ghi nhận các URL đã hết hạn (HTTP 403/404/410) vào báo cáo cuối thay vì huỷ gói backup.
2. **Pha 2 — Snapshot SQLite & Mã hoá Streaming AES-256-GCM:**
   - Snapshot an toàn từ `read_conn` qua `rusqlite::backup::Backup` + `PRAGMA integrity_check` → mã hoá bằng `Argon2id` + `AES-256-GCM` thành `messages.sqlite.enc` → xoá sạch tệp DB tạm.
   - Stream từng tệp ảnh/video từ `accounts/<uid>/files/` (fallback `thumbs/` nếu thiếu bản gốc) theo block 64 KiB + AES-256-GCM thành `media/<thread>/<ts>_<hash>_<name>.enc` để không chiếm RAM khi gặp video lớn.
   - Sinh `manifest.json` kèm `sha256_db` và ghi `index.json.enc`.
   - Hỗ trợ `AtomicBool` huỷ giữa chừng (nếu huỷ hoặc lỗi, dọn thư mục dở dang, tuyệt đối không làm mất dữ liệu hay chạm vào các bản backup cũ).
3. **Lưu/đọc mật khẩu cho lịch tự động (`crates/zalo-app/src/vault.rs`):**
   - Bổ sung cặp hàm `store_scheduled_backup_passphrase(data_dir, uid, passphrase)` và `load_scheduled_backup_passphrase(data_dir, uid)` dùng `master_key_v1` từ OS Keyring + `HKDF(master_key, "backup-pass-v1:<uid>")` + AES-256-GCM (lưu ở `accounts/<uid>/backup-key.enc`, zeroize buffer sau khi dùng). Nếu người dùng xoá/tắt lịch hoặc đăng xuất wipe, xoá sạch `backup-key.enc`.

### 2.2. Bộ lập lịch Backup hằng ngày (`src/app/backup_actions.rs`)
- **Hàm `start_daily_backup_scheduler(store: Entity<AppStore>, cx: &mut App)`** gọi khi khởi động trong [src/main.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/main.rs#L588-L591) (cùng tầng với `start_periodic_refresh` và `start_background_update_check`):
  - Kiểm tra định kỳ mỗi 60 giây trên luồng nền (không chạm CPU khi idle):
    1. Đang đăng nhập (`logged_in == true`), có `uid` hợp lệ (`!uid.is_empty()`).
    2. `shell_settings.backup_schedule_enabled == true`, `backup_dir` không rỗng, có mật khẩu backup đã bọc cho `uid`.
    3. Không có tiến trình backup thủ công/tự động nào khác đang chạy (`backup_in_progress == false`).
    4. Giờ địa phương hiện tại `>= backup_schedule_time` và `last_backup_date != today (YYYY-MM-DD)` (bao gồm tự chạy bù nếu máy bật lại sau giờ hẹn trong cùng ngày).
  - Khi kích hoạt: gọi `run_backup_job(..., BackupMode::Daily)` qua `spawn_bg`, cập nhật `last_backup_date = today` & `last_backup_status` vào `shell-settings.json`, chạy rotation giữ `backup_keep_last` bản `daily` mới nhất, và hiển thị toast/thông báo nhẹ khi xong (hoặc cảnh báo nếu lỗi ghi đĩa/thiếu dung lượng).
- **Bảo vệ đổi tài khoản:** Truyền kèm `session_gen` & `owner_uid` khi chạy backup; nếu người dùng logout hoặc switch tài khoản giữa chừng, huỷ an toàn tác vụ backup của tài khoản cũ.

### 2.3. Tool xem lại riêng & Chế độ Viewer Offline (`zalo-rust-viewer` / `--open-backup`)
- **Binary GUI riêng (`src/bin/backup_viewer.rs` hoặc mode `zalo-rust --open-backup <path>`):**
  - Nhập mật khẩu backup → `Argon2id` + kiểm tra `manifest.json` (`sha256_db`) → giải mã `messages.sqlite.enc` thành DB tạm được bảo vệ (`0600` trên Unix, tự xoá khi đóng).
  - Giao diện GPUI Read-Only Offline tái sử dụng renderer tin nhắn (`src/ui/bubbles.rs`), tìm kiếm FTS5 tiếng Việt không dấu, và Lightbox xem ảnh (giải mã từng ảnh on-demand vào memory cache theo LRU, kèm nút **Xuất ảnh / Xuất tệp** ra ngoài).
- **CLI Tool độc lập (`src/bin/backup_tool.rs` — `zalo-rust-backup-tool`):**
  - Hỗ trợ `verify`, `list-threads`, `export-media`, `decrypt-db` qua dòng lệnh không cần GPU để kiểm tra toàn vẹn hoặc khôi phục dữ liệu trên mọi máy.

## 3. Kiểm chứng dự kiến
- Unit tests round-trip: tạo DB + ảnh giả → `create_encrypted_backup` → `open_encrypted_backup` khớp 100% tin nhắn & bytes ảnh; sai mật khẩu fail closed.
- Unit tests scheduler & rotation: kiểm tra logic so sánh `HH:MM` + `last_backup_date`, catch-up trong ngày, chỉ xoay vòng các bản `_daily` và giữ nguyên bản `_manual`.
- Chạy đầy đủ verification gate: `cargo check`, `cargo test`, `cargo test -p zalo-app`, `cargo clippy --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`.
