# Kế hoạch triển khai Frontend (GPUI) — Giao diện Nhập ảnh từ Zalo PC (`20261215-01`)

## 1. Vị trí tích hợp trên giao diện GPUI
Tích hợp trực tiếp vào `StorageModalView` ([src/ui/storage_modal.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/storage_modal.rs)) — nơi đã gom Quản lý dung lượng (`tab = 0`), Sao lưu & Lịch (`tab = 1`), Xem lại Backup (`tab = 2`):
- Bổ sung khu vực **"Nhập từ Zalo PC"** (tab `3` trong thanh chuyển tab của modal, hoặc thẻ hành động nổi bật ở `StorageModalView` dẫn sang panel nhập dữ liệu).
- Dùng 100% component GPUI + theme `Palette` hiện có ([src/ui/theme.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/theme.rs), [src/ui/icons.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/icons.rs)), không thêm WebView/HTML ngoài.

---

## 2. Luồng trải nghiệm người dùng (UX)

### 2.1. Thẻ minh bạch phạm vi hỗ trợ (hiển thị ngay đầu panel)
Hiển thị ngắn gọn, rõ ràng để người dùng nắm đúng dữ liệu nào chuyển được:
1. **Chuyển được ngay:** Ảnh, video, tệp đã lưu trong thư mục tải về của Zalo PC (`Zalo Received Files` hoặc thư mục ảnh bạn tự chọn). Các ảnh khớp với tin nhắn đã đồng bộ sẽ gắn trực tiếp vào hội thoại (kể cả khi link CDN cũ hết hạn); ảnh chưa khớp được gom vào mục riêng *"Ảnh nhập từ Zalo PC"* để quản lý & sao lưu mã hoá.
2. **Không đọc trực tiếp được:** Kho DB/cache bị mã hoá nội bộ của Zalo PC (`ZaloData\Database`). Lịch sử tin nhắn & ảnh vẫn còn trên máy chủ Zalo sẽ được `zalo-rust` tự đồng bộ lại khi đăng nhập.

### 2.2. Bước chọn thư mục & Quét trước khi nhập
- Khi mở panel: tự gọi `detect_zalopc_sources()` trên `spawn_bg`.
  - Nếu tìm thấy `Zalo Received Files` mặc định trên Windows → điền sẵn đường dẫn gợi ý + chip chọn nhanh.
  - Nút **Chọn thư mục khác…** mở hộp thoại chọn thư mục hệ thống qua `rfd::AsyncFileDialog`.
- Nút **Quét thư mục** → hiện spinner nhẹ, chạy nền `scan_zalopc_folder` rồi hiển thị bảng tóm tắt:
  - Số lượng **Ảnh** · **Video** · **Tệp đính kèm** + tổng dung lượng.
  - Phân tách rõ:
    - `X` mục **khớp hội thoại** (sẽ gắn vào tin nhắn tương ứng).
    - `Y` mục **ảnh/tệp cũ chưa khớp** (lưu vào *"Ảnh nhập từ Zalo PC"*).
    - `Z` mục **đã có sẵn trong Zalo Rust** (tự động bỏ qua).

### 2.3. Tuỳ chọn & Tiến trình nhập
- Checkbox:
  - `[x] Nhập Ảnh` · `[x] Nhập Video` · `[ ] Nhập Tệp tài liệu`
  - `[x] Giữ lại ảnh chưa khớp hội thoại vào kho "Ảnh nhập từ Zalo PC"`
  - Radio chọn chế độ: **Sao chép (An toàn — giữ nguyên file gốc ở Zalo PC)** *(mặc định)* hoặc **Di chuyển (Giải phóng dung lượng Zalo PC)**.
- Nút **Bắt đầu nhập** → thanh tiến trình real-time (`Đang nhập X/Y tệp · A MB`) + nút **Huỷ** (gắn `Arc<AtomicBool>`).
- Khi hoàn tất:
  - Hiện báo cáo tóm tắt + toast thông báo.
  - Tự động gọi `reload_summary(cx)` để cập nhật dung lượng trong `StorageModalView`.
  - Hiển thị hội thoại ảo `_imported_zalopc` với tên tiếng Việt/Anh chuẩn `"Ảnh nhập từ Zalo PC"` (`"Imported from Zalo PC"`), kèm nút **Mở thư mục** như các hội thoại khác.

---

## 3. Quản lý RAM, Texture Atlas & Trạng thái AppStore
- **Không giải mã ảnh hàng loạt lên GPU:** Quá trình quét & nhập chỉ xử lý byte tệp trên background thread (`spawn_bg` + `spawn_blocking`), tuyệt đối không đẩy hàng nghìn ảnh vào `media_cache` trong lúc import để tránh tràn VRAM/RAM hoặc texture atlas GPUI.
- **Trạng thái nền đồng bộ qua `Entity<AppStore>` (`src/app/store.rs`):**
  - Thêm trạng thái gọn `zalopc_import: ZaloPcImportState` (hoặc giữ state trong `StorageModalView` + cờ `import_cancel` trên `AppStore` để tự huỷ khi logout/đổi tài khoản).
  - Mọi cập nhật tiến độ gọi qua `cx.update(...)` + `cx.notify()`, không chặn luồng UI GPUI.
- **Làm mới ảnh chat sau khi nhập:** Sau khi nhập xong ảnh khớp tin nhắn, gọi `media_cache::clear_failed_cache()` (hoặc xoá các URL từng lỗi 403/404 trong `failed` map của `media_cache`) để các bong bóng ảnh đang mở trong chat tự tải lại ngay từ đĩa cục bộ.
