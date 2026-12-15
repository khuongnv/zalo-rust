# Nhật ký thực thi Database & Cô lập dữ liệu — Đa tài khoản theo Hồ sơ (`20261215-02`)

## 1. Tệp đã tạo / thay đổi
- [crates/zalo-app/src/profiles.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/profiles.rs)
- [crates/zalo-app/src/core.rs](file:///d:/VNPT/Source/github.com/zalo-rust/crates/zalo-app/src/core.rs)

## 2. Chi tiết cô lập dữ liệu & Schema `profiles.json`
1. **Tách `base_data_dir()` và `default_data_dir()` (`core.rs`):**
   - Hồ sơ `"default"` giữ nguyên dùng trực tiếp `base_data_dir()` (`session.json`, `accounts/<uid>/zalo-lite.db`, `files/`, `thumbs/`), đảm bảo tương thích ngược 100% với dữ liệu hiện hữu của người dùng.
   - Các hồ sơ phụ (`--profile <id>` hoặc `ZALO_PROFILE=<id>`) dùng `<base_data_dir>/profiles/<id>/`, tách riêng hoàn toàn SQLCipher DB, `session.json`, `shell-settings.json` và `window-state.json` — tránh hoàn toàn xung đột `SQLITE_BUSY` hay rò rỉ dữ liệu giữa các tiến trình chạy song song.
2. **Danh mục hồ sơ `<base_data_dir>/profiles.json` (`profiles.rs`):**
   - Lưu mảng `ProfileEntry` (`id`, `label`, `uid`, `display_name`, `avatar_url`, `last_used_ts`), chỉ chứa metadata hiển thị, **tuyệt đối không lưu cookie/secret/khoá mã hoá**.
   - Ghi bằng cơ chế atomic (`.tmp.<pid>.<ts>` + `sync_all()` + `rename`, quyền `0600` trên Unix).
3. **Rollback:** Xoá một hồ sơ phụ qua `delete_profile` chỉ gỡ mục trong `profiles.json` và xoá thư mục `<base_dir>/profiles/<id>/`, không bao giờ chạm tới hồ sơ `"default"` hay dữ liệu tài khoản chính.
