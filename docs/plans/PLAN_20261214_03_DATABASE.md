# Kế hoạch thiết kế Database & Lưu trữ Phiên Đa Tài khoản (`20261214-03`)

## 1. Hiện trạng lưu trữ & Điểm nghẽn 1 tài khoản
Qua kiểm tra thực tế mã nguồn trong `crates/zalo-app`:

1. **Những phần ĐÃ cô lập sẵn theo `uid`:**
   - **SQLCipher DB & kho tệp:** [`db::account_dir`](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/db.rs#L334-L345) và `Db::open_for_account(&data_dir, &uid)` lưu tách biệt theo `<data_dir>/accounts/<uid>/zalo-lite.db` (cùng `files/` theo `uid`).
   - **Envelope Encryption (`vault.rs`):** 1 `master_key_v1` (32 byte) trong OS Keyring dùng `HKDF-SHA256` dẫn xuất khoá SQLCipher riêng cho từng tài khoản (`info = "db-v1:<uid>"`) và mã hoá `{secret_key, cookies}` AES-256-GCM với `AAD = uid` ([vault.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/vault.rs#L6-L11)).
2. **Điểm ĐANG khoá cứng ở 1 tài khoản:**
   - [session.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/session.rs#L23,L46-L48) chỉ dùng duy nhất **1 tệp `session.json`** nằm ngay tại root `<data_dir>/session.json`. Khi đăng nhập tài khoản mới, `session.json` cũ bị ghi đè nên không giữ được phiên tài khoản trước đó.
   - [`default_data_dir()`](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/core.rs#L673-L708) luôn trả về 1 thư mục cố định (`<APPDATA|XDG_DATA_HOME>/me.zalo.lite.unofficial`), chưa hỗ trợ chọn profile/tài khoản qua CLI hoặc chỉ mục.

---

## 2. Thiết kế lưu trữ đề xuất (Bảo toàn tương thích ngược 100%)

### 2.1. Bố cục cho chế độ In-App Account Switcher (cùng `<data_dir>`)
```text
<data_dir>/
├── session.json                      # (Legacy / con trỏ hoặc fallback tương thích ngược)
├── accounts/
│   ├── index.json                    # Metadata KHÔNG nhạy cảm: active_uid + [{ uid, name, avatar, last_active }]
│   └── <uid>/
│       ├── session.json              # Phiên mã hoá AES-256-GCM (AAD = <uid>) của riêng tài khoản <uid>
│       ├── zalo-lite.db              # SQLCipher AES-256 (khoá db-v1:<uid>) — đã có sẵn
│       └── files/                    # Kho tệp/media riêng — đã có sẵn
```

- **Di trú tự động (Zero-loss migration):** Khi khởi động, nếu `<data_dir>/session.json` tồn tại ở root mà `accounts/<uid>/session.json` chưa có, tự động chép sang `accounts/<uid>/session.json` và ghi nhận `active_uid = <uid>` trong `accounts/index.json`.
- **Không lộ bí mật:** `accounts/index.json` tuyệt đối không chứa `cookies`, `secret_key`, `imei` hay khoá giải mã — chỉ lưu `uid`, tên hiển thị, đường dẫn avatar cục bộ/URL và timestamp hoạt động gần nhất. Mọi secret vẫn nằm trong `accounts/<uid>/session.json` được mã hoá qua OS Keyring `master_key_v1`.

### 2.2. Bố cục khi chạy song song nhiều cửa sổ (`--profile <profile_id>`)
- Profile mặc định tiếp tục dùng `<base_data_dir>` (không ảnh hưởng người dùng hiện tại).
- Profile phụ dùng `<base_data_dir>/profiles/<profile_id>/` (chứa `session.json`, `accounts/`, `thumbs/`, `shell-settings.json`, `window-state.json`, `app.log` tách biệt hoàn toàn — tránh mọi xung đột khoá ghi `SQLITE_BUSY` hay `app.log` lock giữa các tiến trình Windows).
- Tạo danh sách profile tối đa (giới hạn an toàn **tối đa 5 tài khoản/profile** theo chính sách chống lạm dụng tại `.agents/rules/security-and-license.md`).

## 3. Ràng buộc an toàn SQLite & Rollback
- Không bao giờ mở cùng lúc 1 file `zalo-lite.db` ở chế độ ghi từ 2 tiến trình khác nhau; profile phụ phải nằm trong thư mục tách biệt hoàn toàn (`profiles/<id>/`) hoặc tài khoản khác `uid` (`accounts/<uid>/`).
- Giữ nguyên cơ chế không xoá DB khi gặp `SQLITE_BUSY` tạm thời.
- Nếu hạ cấp về phiên bản cũ, giữ đồng bộ `session.json` ở root trỏ tới tài khoản active gần nhất (khi dùng chế độ Switcher) để bản cũ vẫn khôi phục được phiên đang mở.
