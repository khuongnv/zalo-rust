# Kế hoạch thiết kế Database & Cô lập dữ liệu — Đa tài khoản theo Hồ sơ (`20261215-02`)

## 1. Hiện trạng lưu trữ & Điểm nghẽn hiện tại
Qua kiểm tra [crates/zalo-app/src/core.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/core.rs#L673-L708), [crates/zalo-app/src/session.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/session.rs#L23-L48) và [crates/zalo-app/src/vault.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/vault.rs#L189-L203):
- `zalo-rust` đã cô lập dữ liệu từng tài khoản theo thư mục `<data_dir>/accounts/<uid>/zalo-lite.db`, `files/`, `thumbs/`, và dùng `HKDF(master_key_v1, "db-v1:<uid>")` cho khoá SQLCipher.
- **Tuy nhiên**, hiện vẫn bị giới hạn "1 tài khoản hoạt động tại một thời điểm" vì:
  1. `<data_dir>/session.json` chỉ lưu duy nhất 1 phiên ở thư mục gốc `default_data_dir()`.
  2. `shell-settings.json`, `window-state.json` và `app.log` dùng chung 1 `default_data_dir()`.

---

## 2. Thiết kế Cô lập Dữ liệu theo Hồ sơ (Multi-Profile)

### 2.1. Bố cục thư mục trên đĩa (tương thích ngược 100%)
Giữ nguyên `base_data_dir()` là `%APPDATA%\me.zalo.lite.unofficial` (Windows), `~/.local/share/me.zalo.lite.unofficial` (Linux), `~/Library/Application Support/me.zalo.lite.unofficial` (macOS):

```text
<base_data_dir>/
├── profiles.json                  # Danh mục hồ sơ phi bí mật (id, label, uid, name, avatar, last_used_ts)
├── updates/                       # Thư mục staging auto-updater dùng chung
├── session.json                   # Giữ nguyên cho hồ sơ "default" (100% tương thích bản cũ)
├── accounts/<uid_1>/              # DB SQLCipher + files + thumbs của hồ sơ "default"
│   └── zalo-lite.db
└── profiles/
    └── <profile_id>/              # Ví dụ: "work", "acc2" (chỉ [a-z0-9_-], ≤ 32 ký tự)
        ├── session.json           # Phiên mã hoá AES-256-GCM riêng của hồ sơ phụ
        ├── shell-settings.json
        ├── window-state.json
        ├── app.log
        └── accounts/<uid_2>/      # DB SQLCipher + files + thumbs tách biệt hoàn toàn
            └── zalo-lite.db
```

### 2.2. Tại sao KHÔNG gộp 2 tài khoản vào chung 1 SQLite / 1 thư mục?
- **An toàn `SQLITE_BUSY` & Chống rò rỉ chéo:** Mỗi tiến trình hồ sơ mở 1 `zalo-lite.db` SQLCipher hoàn toàn độc lập trong thư mục riêng, không tranh chấp write lock WAL giữa 2 tài khoản và tuyệt đối không thể ghi nhầm tin nhắn/media từ tài khoản A sang tài khoản B.
- **Tương thích ngược tuyệt đối:** Người dùng đang dùng bản hiện tại (nhiều tin nhắn, DB, ảnh nhập từ Zalo PC) mặc định là hồ sơ `default`, không cần di trú bất kỳ tệp nào.

### 2.3. Tệp danh mục `profiles.json` (Zero-secret)
- Chỉ lưu metadata công khai để UI hiển thị trình chuyển/mở hồ sơ:
  - `id`: `"default"` hoặc slug `[a-z0-9_-]`
  - `label`: tên hiển thị do người dùng đặt (vd: `"Cá nhân"`, `"Công việc"`)
  - `uid`: UID Zalo gần nhất đã đăng nhập trong hồ sơ (rỗng nếu chưa đăng nhập)
  - `display_name`, `avatar_url`: tên & avatar gần nhất
  - `last_used_ts`: mốc sử dụng cuối
- **Bảo mật:** Tuyệt đối **không** lưu `cookies`, `secret_key`, `imei` hay khoá mã hoá vào `profiles.json`. Cập nhật `profiles.json` bằng ghi atomic (`.tmp` + `rename`).
- **OS Keyring (`vault.rs`):** Tất cả hồ sơ dùng chung `master_key_v1` từ OS Keyring (`Credential Manager` / `Secret Service` / `Keychain`) → dẫn xuất khoá riêng theo `uid` (`db-v1:<uid>` và `session-v1` với `AAD = uid`). Nếu cùng 1 `uid` được đăng nhập ở 2 profile khác nhau, hệ thống cảnh báo người dùng để tránh trùng phiên WebSocket trên máy chủ Zalo.
