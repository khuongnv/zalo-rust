# PLAN_20261215_06_FRONTEND — Hiển thị đồng bộ tên theo Danh bạ / Tên gợi nhớ điện thoại trên UI (Danh bạ, Hội thoại, Nhóm, Hồ sơ)

- **Ngày lập:** 2026-12-15
- **Phạm vi:** `src/ui/common.rs`, `src/ui/contacts.rs`, `src/ui/sidebar.rs`, `src/ui/bubbles.rs`, `src/ui/chat.rs`, `src/ui/info.rs`, `src/ui/composer.rs`, `src/ui/profile.rs`, `src/ui/modals.rs`.
- **Phụ thuộc:** [PLAN_20261215_06_BACKEND.md](file:///d:/VNPT/Source/github.com/zalo-rust/docs/plans/PLAN_20261215_06_BACKEND.md).
- **Trạng thái:** Chờ duyệt thực thi (`/process-log`).

---

## 1. Phân tích nguyên nhân trên UI

1. **`resolve_person_identity` (`src/ui/common.rs:451-524`) đặt ưu tiên ngược:**
   - Khi tra tên thành viên nhóm, người gửi tin, thẻ hồ sơ cá nhân, gợi ý `@mention` hay chi tiết reaction, hàm `resolve_person_identity` hiện ưu tiên:
     `extra` -> `api::cached_user_mini` -> `store.group_info.members` -> `store.threads` -> `store.friends`.
   - Do `extra`, `cached_user_mini` và `group_info.members` chứa tên tài khoản Zalo gốc từ server nhóm, chúng luôn **thắng** tên danh bạ điện thoại/gợi nhớ có trong `store.threads` / `store.friends`.
2. **Cache danh sách bạn bè ở tab Danh bạ bỏ qua thay đổi tên (`src/ui/contacts.rs:682`):**
   - `ContactsPaneView::render_friends_tab` dùng `let key = (total_friends, query.clone(), only_online, sort_az);`.
   - Khi đồng bộ danh bạ với điện thoại làm tên bạn bè cập nhật (từ tên Zalo gốc sang tên ĐT) nhưng tổng số bạn `total_friends` giữ nguyên, `cached_friends_key` vẫn trùng nên UI **không** dựng lại danh sách và không sắp xếp lại A–Z theo tên mới.
3. **Bóng tin nhắn nhóm & InfoPanel chưa đồng bộ tên alias:**
   - Ở tin nhắn nhóm cũ đã lưu trong SQLite với `msg.sender` là tên gốc, nếu `bubbles.rs` dùng thẳng `msg.sender` mà không kiểm tra `store.aliases`, tin nhắn cũ tiếp tục hiện tên Zalo gốc thay vì tên ĐT.
   - Ở `info.rs` (panel Thông tin hội thoại 1-1), trường nhập biệt danh `alias_input` cần phản ánh sẵn `thread.alias` / `store.aliases` mới nhất sau đồng bộ, đồng thời hiển thị thêm tên Zalo gốc khi người dùng đang xem hồ sơ có tên gợi nhớ.

---

## 2. Thiết kế giải pháp Frontend (Pure Rust + GPUI)

1. **Đưa `store.aliases` lên ưu tiên hàng đầu trong `resolve_person_identity` (`src/ui/common.rs`):**
   - Kiểm tra theo thứ tự mới:
     1. Nếu `key == store.my_uid` -> `store.me.name`.
     2. Nếu có `store.aliases.get(key)` (hoặc `thread.alias` / `friend.alias`) khác rỗng -> gán ngay làm `name` hiển thị; tiếp tục tìm `avatar` từ `extra`, `cached_user_mini`, `group_info.members`, `threads`, `friends`.
     3. Mới fallback sang `extra`, `cached_user_mini`, `group_info.members`, `store.threads`, `store.friends`, `hint_name`.
2. **Cập nhật cache & hiển thị ở tab Danh bạ (`src/ui/contacts.rs`):**
   - Thêm `store.friends_rev` (từ `AppStore`) vào `cached_friends_key`: `(total_friends, friends_rev, query.clone(), only_online, sort_az)` để mọi cập nhật tên sau đồng bộ danh bạ hoặc đặt biệt danh lập tức dựng lại và sắp xếp A–Z đúng tên điện thoại.
   - Giữ điều kiện tìm kiếm khớp theo cả `f.name` (tên trên ĐT), `f.alias`, và `f.zalo_name` (tên gốc).
   - Ở từng dòng bạn bè (`render_friends_tab`) và màn Tạo nhóm / Thêm thành viên: hiển thị nổi bật `f.name` (tên ĐT) và hiển thị tinh tế dòng phụ `Zalo: <zalo_name>` nếu `!f.alias.is_empty() && f.alias != f.zalo_name` (hoặc `f.name != f.zalo_name`).
3. **Đồng bộ hiển thị trong Nhóm, Bóng chat, Sidebar, Composer & Hồ sơ (`bubbles.rs`, `sidebar.rs`, `chat.rs`, `composer.rs`, `info.rs`, `profile.rs`, `modals.rs`):**
   - **Bóng tin nhắn nhóm (`src/ui/bubbles.rs`):** khi dựng tên người gửi và khối trích dẫn trả lời (`render_quote_block`), ưu tiên tên từ `store.aliases.get(&sender_uid)` / `resolve_person_identity` thay vì hiển thị mù quáng chuỗi `msg.sender` cũ lưu trong DB.
   - **Sidebar (`src/ui/sidebar.rs`):** ở dòng xem trước tin cuối trong nhóm (`"{last_sender}: ..."`), ưu tiên tra `aliases` nếu `last_sender` hoặc `uid` tương ứng có tên ĐT; ở tìm kiếm hội thoại (`filter`), tìm khớp được theo cả tên ĐT và tên gốc.
   - **Soạn tin `@mention` (`src/ui/composer.rs`):** gợi ý `@mention` trong nhóm dùng `resolve_person_identity` (hiện tên trên ĐT, vẫn giữ nguyên cơ chế map UID Zalo chính xác).
   - **Panel Thông tin & Thẻ hồ sơ (`src/ui/info.rs`, `src/ui/profile.rs`):**
     - `InfoPanelView` tự đồng bộ giá trị `alias_input` từ `thread.alias` / `store.aliases` khi mở/đồng bộ xong.
     - Thẻ hồ sơ cá nhân (`PersonCard` / `ProfileModal`) hiển thị tên ĐT/gợi nhớ làm tiêu đề chính và hiển thị dòng **"Tên Zalo: …"** khi tên hiển thị khác tên tài khoản gốc.

---

## 3. Kế hoạch kiểm thử Frontend

1. **Unit tests (`cargo test --offline --bin zalo-rust -- --test-threads=1`):**
   - Bổ sung test cho `resolve_person_identity` xác minh khi `store.aliases` có bản ghi cho `uid`, tên trả về luôn là tên ĐT/alias ngay cả khi `group_info.members` / `extra` chứa tên Zalo gốc khác, đồng thời vẫn giữ nguyên `avatar`.
2. **Kiểm tra thủ công sau `/process-log`:**
   - Bấm nút **Đồng bộ danh bạ với điện thoại** ở tab Bạn bè / Cài đặt > Chung:
     - Tên bạn bè trong tab **Danh bạ**, danh sách hội thoại **Tin nhắn** bên trái, header cuộc trò chuyện, tin nhắn & thành viên **trong nhóm**, gợi ý `@mention` và thẻ **Hồ sơ** đồng loạt hiển thị đúng tên như trên điện thoại Zalo.
     - Kiểm tra người dùng có > 200 liên hệ gợi nhớ không còn bị thiếu từ người thứ 201 trở đi.
     - Đặt/xoá biệt danh trong panel Thông tin phản ánh tức thì trên cả Danh bạ lẫn Nhóm chat.
