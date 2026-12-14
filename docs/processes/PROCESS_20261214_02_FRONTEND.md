# Nhật ký thực thi Frontend & Landing Page (`20261214-02`)

## 1. Tóm tắt phạm vi đã thực hiện
- Cập nhật toàn bộ liên kết GitHub và endpoint lấy bản phát hành mới nhất trên landing page [docs/site/](file:///d:/VNPT/Source/github.com/zalo-rust/docs/site/index.html) về `https://github.com/khuongnv/zalo-rust`.
- Các liên kết footer và nút hành động cập nhật trong giao diện Cài đặt GPUI ([src/ui/settings.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/ui/settings.rs#L2920-L2934)) tự động sử dụng các hằng số `GITHUB_URL`, `RELEASES_URL`, `ISSUES_URL` và luồng `UpdatePhase::Available` mới từ [src/system/updater.rs](file:///d:/VNPT/Source/github.com/zalo-rust/src/system/updater.rs).

## 2. Danh sách tệp thay đổi
- [docs/site/app.js](file:///d:/VNPT/Source/github.com/zalo-rust/docs/site/app.js#L4-L8): cập nhật `REPO_LATEST_JSON`, `GITHUB_API_LATEST`, `RELEASES_PAGE` sang `khuongnv/zalo-rust`.
- [docs/site/index.html](file:///d:/VNPT/Source/github.com/zalo-rust/docs/site/index.html#L31,L84,L599,L603,L611-L612,L635-L638): cập nhật toàn bộ 10 liên kết header/hero/download/footer sang `https://github.com/khuongnv/zalo-rust`.

## 3. Kết quả kiểm chứng
- Quét `Select-String` kiểm tra toàn repo cho `todo-laterx|zalux\.pages`: không còn bất kỳ liên kết nào trỏ nhầm về repo cũ trong `docs/site/`, `src/`, `packaging/`, `scripts/` hay `.agents/`.
- Biên dịch release binary `--bin zalo-rust` (`v1.1.1`) hoàn tất sạch sẽ (mã thoát `0`).
