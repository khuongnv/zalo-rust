# Kế hoạch triển khai Frontend (GPUI) — Giao diện Backup Mã hoá, Đặt lịch Ngày & Viewer (`20261214-04`)

## 1. Luồng UI trong Zalo Rust (`src/ui/storage_modal.rs` & `src/ui/settings.rs`)

### 1.1. Modal / Tab "Sao lưu dữ liệu (Backup & Xem lại)"
Gom gọn thành 3 khu vực rõ ràng trong GPUI (không phụ thuộc HTML/browser ngoài):

1. **Sao lưu thủ công (Manual Backup):**
   - Chọn phạm vi: **Toàn bộ tài khoản** hoặc **Chọn từng hội thoại cụ thể**.
   - Tuỳ chọn:
     - `[x] Tin nhắn & thông tin hội thoại`
     - `[x] Toàn bộ ảnh & video đã tải`
     - `[ ] Tự tải bù ảnh/video cũ còn thiếu từ Zalo trước khi sao lưu` *(kèm ước tính số lượng thiếu)*
     - `[ ] Bao gồm tệp đính kèm (PDF/DOCX/ZIP...)`
   - Chọn thư mục lưu đích qua `rfd::AsyncFileDialog`.
   - Mật khẩu bảo vệ gói mã hoá: nhập + xác nhận mật khẩu (tối thiểu 8 ký tự), hoặc chọn *"Dùng mật khẩu lịch tự động đã lưu"* nếu đã thiết lập; hiện cảnh báo rõ không thể mở lại nếu quên mật khẩu.
   - Nút **Sao lưu ngay** → hiện thanh tiến trình real-time (`Đang tải bù X/Y ảnh`, `Đang mã hoá A/B MB`), nút **Huỷ**, kết quả hoàn tất và nút **Mở thư mục** / **Xem lại ngay**.

2. **Đặt lịch sao lưu tự động theo ngày (Daily Schedule):**
   - Công tắc bật/tắt **Tự động sao lưu mỗi ngày**.
   - Chọn giờ chạy hằng ngày (`HH:MM`, vd `02:00` hoặc `22:00` khi app đang mở/thu gọn tray).
   - Chọn thư mục lưu backup cố định (`backup_dir`).
   - Tuỳ chọn số bản tự động giữ lại (`backup_keep_last`: `3` / `7` / `14` / `30` bản gần nhất; nhấn mạnh bản thủ công không bị xoá).
   - Thiết lập / Đổi **Mật khẩu bảo vệ cho lịch tự động** (lưu mã hoá qua OS Keyring Vault, không hiển thị lại mật khẩu cũ).
   - Hiển thị trạng thái lần chạy gần nhất (`Ngày gần nhất`, `Thành công / Lỗi`, dung lượng gói gần nhất).

3. **Mở bản Backup để xem lại (`BackupViewerView` — Read-Only Offline):**
   - Chọn thư mục gói backup → nhập mật khẩu giải mã → mở giao diện xem lại Offline 100% (banner trên đầu: `Đang xem bản sao lưu ngày DD/MM/YYYY · Chỉ đọc (Offline)` + nút **Đóng & dọn phiên tạm**).
   - Duyệt hội thoại, tìm kiếm FTS5 tiếng Việt không dấu, xem ảnh/Lightbox (giải mã on-demand từng ảnh) và nút **Lưu ảnh ra máy**, ẩn hoàn toàn ô nhập tin nhắn / nút gọi / thao tác mạng.

## 2. Nguyên tắc GPUI & Quản lý RAM
- Giải mã ảnh on-demand theo viewport khi người dùng mở xem trong Viewer và giải phóng texture qua LRU pool `media_cache` + `cx.drop_image()` để tránh đầy VRAM/RAM.
- Toàn bộ trạng thái tiến trình backup thủ công, trạng thái lịch chạy nền hằng ngày và thông báo lỗi cập nhật qua `Entity<AppStore>` + `cx.notify()`, không chặn luồng UI GPUI.
