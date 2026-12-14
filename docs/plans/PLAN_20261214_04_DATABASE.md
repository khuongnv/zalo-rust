# Kế hoạch thiết kế Database & Cấu trúc Gói Backup Mã hoá Độc lập (`20261214-04`)

## 1. Dữ liệu thực tế cần Backup (từ Schema hiện tại)
Qua kiểm tra [crates/zalo-app/src/db.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/db.rs#L657-L795) và [crates/zalo-app/src/media.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/media.rs#L166-L173):

1. **Cơ sở dữ liệu SQLCipher (`accounts/<uid>/zalo-lite.db`):**
   - `messages`, `conversations`, `user_names`, `conv_msg_status`, `reaction_actions`, `local_todos`, `deleted_tombstones`, `local_files`, chỉ mục FTS5 tìm kiếm tin nhắn, và các cấu hình phi bí mật trong `settings`.
   - **Lưu ý bảo mật:** Khoá mở `zalo-lite.db` hiện dẫn xuất từ `master_key_v1` trong OS Keyring ([vault.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/vault.rs#L9-L10)). Nếu copy trực tiếp file `zalo-lite.db` sang máy khác hoặc cài lại hệ điều hành, OS Keyring mới không còn `master_key_v1` cũ → **không thể mở lại DB**. Vì vậy gói backup bắt buộc phải dùng **Gói Backup Mã hoá Độc lập** dẫn xuất khoá từ **mật khẩu backup do người dùng đặt**.
2. **Kho ảnh & tệp đính kèm (`accounts/<uid>/files/` & `accounts/<uid>/thumbs/`):**
   - Đường dẫn cục bộ được lập chỉ mục trong bảng `local_files` (`file_key`, `thread_id`, `msg_id`, `kind`, `file_name`, `local_path`, `size_bytes`).
   - Ảnh thuộc tin nhắn cũ chưa từng bấm xem có thể mới chỉ có URL CDN trong `messages.text` / `messages.content`, chưa tải file gốc về `files/`.

---

## 2. Cấu trúc Gói Backup Mã hoá Độc lập (Dùng chung cho Thủ công & Đặt lịch theo ngày)

```text
<backup_root>/
└── ZaloRust_Backup_<uid>_YYYYMMDD_HHMMSS_<manual|daily>/
    ├── manifest.json          # Metadata công khai: version=1, uid, account_name, created_at,
    │                          # mode="manual"|"daily", msg_count, media_count,
    │                          # kdf="argon2id", salt_b64, cipher="aes-256-gcm", sha256_db
    ├── messages.sqlite.enc    # Snapshot DB sạch được mã hoá AES-256-GCM (AAD = "db:<uid>")
    └── media/
        ├── index.json.enc     # Ánh xạ (msg_id, thread_id, file_name, kind, sha256) -> relative_path
        └── <thread_seg>/
            └── <msg_ts>_<short_hash>_<sanitized_name>.enc
```

### 2.1. Nguyên tắc tạo snapshot DB nhất quán (an toàn WAL)
- Không copy file `.db` thô khi đang mở WAL. Tạo bản snapshot qua `rusqlite::backup::Backup` từ `read_conn` sang tệp tạm, kiểm tra `PRAGMA integrity_check`, loại bỏ dữ liệu không phục vụ xem lại (nếu có key hệ thống nhạy cảm trong `settings`), rồi mã hoá thành `messages.sqlite.enc` và xoá ngay tệp SQLite tạm chưa mã hoá trên đĩa.

### 2.2. Bảo vệ mật khẩu cho cả Backup Thủ công lẫn Đặt lịch theo ngày
- **Độc lập khi mở lại:** Toàn bộ gói backup trên đĩa luôn mã hoá bằng khoá 256-bit dẫn xuất từ `Argon2id(passphrase, salt_16B)` (tệp ảnh dùng AES-256-GCM streaming theo chunk 64 KiB kèm nonce tăng dần + AAD gắn với đường dẫn file để chống ngốn RAM và chống hoán đổi file). Không lưu mật khẩu vào `manifest.json` hoặc log.
- **Lưu mật khẩu phục vụ lịch tự động hằng ngày (Zero-plaintext on disk):**
  - Mật khẩu backup dùng cho tác vụ tự động hằng ngày **không** ghi vào `shell-settings.json` hay DB dạng rõ.
  - Lưu được mã hoá qua `vault.rs` (dùng `master_key_v1` từ OS Keyring + HKDF `"backup-pass-v1:<uid>"` → AES-256-GCM lưu ở `<data_dir>/accounts/<uid>/backup-key.enc`, hoặc lưu trực tiếp vào OS Keyring `backup_pass_<uid>`). Khi đến giờ hẹn, scheduler giải mã trong RAM để chạy backup, rồi zeroize biến chứa mật khẩu ngay sau khi xong.
  - **Backup thủ công:** mặc định có thể dùng luôn mật khẩu đã cấu hình hoặc cho phép nhập mật khẩu riêng cho lần backup đó.

### 2.3. Cấu hình lịch lưu trong `ShellSettings` (`shell-settings.json`)
Chỉ lưu các trường cấu hình phi bí mật trong [`ShellSettings`](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/window_state.rs#L94-L141):
- `backup_schedule_enabled: bool` (mặc định `false`)
- `backup_schedule_time: String` (`"HH:MM"`, mặc định `"02:00"` hoặc `"22:00"`)
- `backup_dir: String` (thư mục gốc lưu backup)
- `backup_keep_last: u16` (số bản `daily` tối đa giữ lại khi xoay vòng, mặc định `7`; **không** tự xoá bản `manual`)
- `backup_prefetch_missing_media: bool` (tự tải bù ảnh/video còn thiếu trước khi đóng gói)
- `backup_include_files: bool` (kèm tệp đính kèm ngoài ảnh/video)
- `last_backup_date: String` (`"YYYY-MM-DD"` theo local time để chống chạy lặp trong ngày)
- `last_backup_status: String` (tóm tắt kết quả lần gần nhất)

## 3. Ràng buộc an toàn SQLite & Xoay vòng bản sao lưu
- Giữ nguyên cơ chế không xoá DB chính khi gặp `SQLITE_BUSY` tạm thời.
- Khi dọn xoay vòng theo `backup_keep_last`, chỉ xoá các thư mục mang hậu tố `_daily` cũ nhất **sau khi** bản backup ngày mới đã ghi xong hoàn chỉnh và kiểm tra khớp `sha256_db` thành công.
