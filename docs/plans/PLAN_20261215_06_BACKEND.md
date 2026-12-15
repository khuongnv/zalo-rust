# PLAN_20261215_06_BACKEND — Hiển thị đồng bộ tên theo Danh bạ / Tên gợi nhớ điện thoại cho toàn bộ Bạn bè, Hội thoại & Tin nhắn nhóm

- **Ngày lập:** 2026-12-15
- **Phạm vi:** `crates/zalo-app/src/chat.rs`, `crates/zalo-app/src/db.rs`, `crates/zalo-app/src/live.rs`, `src/api.rs`, `src/app/store.rs`, `src/app/events.rs`, `src/app/social_actions.rs`, `src/app/call_actions.rs`.
- **Trạng thái:** Chờ duyệt thực thi (`/process-log`).

---

## 1. Phân tích nguyên nhân hiện trạng

Qua kiểm tra luồng dữ liệu từ Zalo API -> `crates/zalo-app` -> `SQLite` -> `src/api.rs` -> `AppStore`, có **5 nguyên nhân gốc rễ** khiến sau khi đồng bộ danh bạ với điện thoại, tên bạn bè và người nhắn vẫn hiện tên Zalo gốc thay vì tên lưu trên điện thoại:

1. **`get_aliases()` bị giới hạn 200 liên hệ đầu tiên (`crates/zalo-app/src/chat.rs:3633-3678`):**
   - `get_aliases()` hiện chỉ gọi `GET /api/alias/list/v2` **1 lần duy nhất** với `page: 1, count: 200` (`line 3645`). Khi tài khoản có > 200 bạn bè có tên gợi nhớ / tên đồng bộ từ danh bạ điện thoại, mọi liên hệ sau vị trí 200 đều bị bỏ sót.
   - Các đối tượng trả về từ `/api/social/friend/getfriends` (`chat.rs:56-62, 5610-5617`) cũng chưa đọc trường `alias` / `pbName` / `phonebookName` nếu server đính kèm trực tiếp.
2. **`friends_list_refresh()` hoàn toàn không ghép `aliases` (`crates/zalo-app/src/chat.rs:5594-5669`):**
   - `threads()` có gọi `get_aliases()` (`line 777`) nhưng `friends_list_refresh()` (nguồn cho toàn bộ tab **Danh bạ**, tạo nhóm, mời thành viên, danh sách gọi…) chỉ lấy `displayName || zaloName || username`.
   - Không những vậy, `friends_list_refresh()` (`lines 5640-5666`) còn đẩy tên gốc này vào `batch_persist_friend_identities`, vô tình **ghi đè ngược tên gợi nhớ/điện thoại** vừa đồng bộ khi chạy song song trong `sync_contacts_and_groups()` (`line 5675`).
3. **Thứ tự ghi DB và ghép tên trong `threads()` & `sync_contacts_and_groups()` bị ngược:**
   - Trong `threads()` (`lines 70-120`), `batch_persist_friend_identities` ghi đè `user_names` và `conversations.name` bằng tên chưa có alias ngay ở đầu hàm; đến `line 671` `merge_thread_sources` và `line 831` `latest_sender_meta_batch` dùng `self.db.user_names()` (đã mất alias!) để điền `lastSender` (tên người gửi tin cuối trong nhóm); đến cuối hàm (`line 777`) mới gọi `get_aliases()` và chỉ sửa `t["name"]` của 1-1 trên JSON đầu ra, không cập nhật lại `lastSender` hay DB.
   - Trong `sync_contacts_and_groups()` (`lines 5675-5712`), `friends_list_refresh(true)`, `get_aliases()`, và `threads()` chạy đồng thời qua `tokio::join!`, gây race condition khiến DB có thể bị tên gốc ghi trước/sau `aliases`.
4. **Dữ liệu nhóm, lịch sử tin nhắn & realtime WebSocket ghi đè `user_names` bằng `dName` gốc:**
   - `sync_history` (`chat.rs:1017-1025`) và `live.rs` (`lines 929, 1222`) gọi `core.db.remember_user(&uid, &raw_dname)` với `dName` (tên tài khoản gốc từ server) ghi đè thẳng lên bảng `user_names` (`db.rs:3539-3552` `ON CONFLICT(uid) DO UPDATE SET name = excluded.name`), xóa mất tên danh bạ điện thoại trong DB.
   - `group_info` hydration (`chat.rs:4296-4440, 6664-6673`) cũng chỉ dùng `dName`/`displayName`/`zaloName`, không ghép `aliases`.
5. **Thiếu trường `alias` & chỉ mục tra cứu nhanh trên `AppStore` (`src/api.rs`, `src/app/`):**
   - `Thread` (`src/api.rs:77`) chưa đọc trường `alias` dù backend đã gán `t["alias"]` (`chat.rs:820`).
   - `AppStore` chưa có `aliases: HashMap<String, String>` và `friends_rev: u64` để làm mới danh sách bạn bè/nhóm tức thì khi danh bạ đồng bộ hoặc người dùng chỉnh biệt danh.

---

## 2. Thiết kế giải pháp Backend & State

### 2.1. Phân trang đầy đủ & Cache hợp nhất `aliases` (`crates/zalo-app/src/chat.rs`)

1. **Phân trang `get_aliases()`:**
   - Lặp `page = 1..=30u32` gọi `/api/alias/list/v2` (`count: 200`).
   - Ở mỗi trang, đếm số mục hợp lệ mới được chèn vào `HashMap<String, String>`; dừng vòng lặp khi `items.is_empty()`, `items.len() < 200`, hoặc trang mới không sinh thêm mục nào mới (chống lặp vô hạn nếu server trả trùng trang).
   - Hỗ trợ đọc linh hoạt `uid` (`userId` | `friendId`) và tên (`alias` | `pbName` | `displayName`).
2. **Cache singleflight + TTL `load_aliases_map(&self, force: bool)`:**
   - Tách `ALIAS_CACHE` dùng chung toàn `Core` theo `(session_gen, me_uid, Instant, HashMap<String, String>)` với TTL `60s` (bypass khi `force = true`).
   - Khi lấy thành công từ server: cập nhật `ALIAS_CACHE`, lưu `settings("user_aliases")` vào SQLite, và phát sự kiện đồng bộ tên về DB (`batch_persist_friend_identities` với `FriendConvMode::ExistingUser` chỉ cập nhật hội thoại 1-1 đã có, không tạo dòng ma).
   - Khi API lỗi tạm thời: fallback theo thứ tự `ALIAS_CACHE` cùng phiên -> `db.setting("user_aliases")`.
   - Khi `set_alias(user_id, alias)` (`chat.rs:3681`) thành công: cập nhật ngay `ALIAS_CACHE`, `settings("user_aliases")` và `user_names` / `conversations` (nếu xoá rỗng `alias`, xoá key khỏi `user_aliases` và khôi phục lại tên từ `friends_raw_cache` / `user_profiles` nếu có).

### 2.2. Hợp nhất ưu tiên tên trên toàn bộ đường dữ liệu (`chat.rs`, `db.rs`, `live.rs`)

Quy tắc ưu tiên tên hiển thị thống nhất toàn hệ thống:
**`alias / tên danh bạ điện thoại` > `displayName` > `zaloName` > `username` > `uid`**

1. **Hàm hỗ trợ thuần `resolve_preferred_contact_name(uid, raw_obj, aliases_map)`:**
   - Trích xuất theo thứ tự: `aliases_map.get(uid)` -> `raw_obj.get("alias")` -> `raw_obj.get("pbName")` / `raw_obj.get("phonebookName")` -> `displayName` -> `zaloName` -> `username`.
2. **`friends_list_refresh(force)` (`chat.rs:5594`):**
   - Tải song song `self.fetch_friends_raw(force)` và `self.load_aliases_map(force)`.
   - Gán `"name"` bằng `resolve_preferred_contact_name`, giữ `"zalo_name"` gốc, bổ sung `"alias": alias_opt.unwrap_or("")`.
   - Ghi `FriendDbEntry` xuống DB bằng đúng `name` ưu tiên alias.
3. **`threads()` (`chat.rs:22-850`):**
   - Nạp `aliases_map = self.load_aliases_map(false).await` (hoặc song song với `fetch_friends_raw(false)`).
   - Dùng `resolve_preferred_contact_name` ngay từ bước dựng `friend_db_ops` & `build_friend_thread_row`.
   - Sau khi lấy `names = self.db.user_names()`, trộn đè `aliases_map` lên `names` trước khi gọi `merge_thread_sources` (`line 672`) và `latest_sender_meta_batch` (`line 831`), đảm bảo cả **tên hội thoại** lẫn **`lastSender` trong nhóm** đều hiện tên trên điện thoại.
   - Đảm bảo cả `t["name"]` lẫn `t["alias"]` được gắn nhất quán cho mọi hội thoại 1-1 có alias.
4. **`sync_contacts_and_groups()` (`chat.rs:5673`):**
   - Chạy `tokio::join!(self.fetch_friends_raw(true), self.load_aliases_map(true), self.friend_requests_incoming(), self.friend_requests_sent())` -> hợp nhất & lưu `aliases` + `friends` xuống DB trước -> sau đó mới gọi `self.threads()` để đọc dữ liệu mới nhất, triệt tiêu hoàn toàn race condition.
5. **Bảo vệ tên alias trong `db.rs`, `sync_history` & `live.rs`:**
   - Thêm helper `Db::user_aliases_map(&self) -> HashMap<String, String>` đọc nhanh `settings("user_aliases")` (hoặc đọc một lần trong transaction).
   - Trong `Db::remember_user` (`db.rs:3539`), `Db::remember_users_batch` (`db.rs:3555`): nếu `uid` đang có tên trong `user_aliases` (không rỗng), **không ghi đè tên gốc (`dName`)** lên `user_names`.
   - Trong `sync_history` (`chat.rs:1017-1039`), `live.rs` (`lines 929, 1218-1240`), `group_info` (`chat.rs:4296-4440, 6664-6673`): ưu tiên `aliases_map` làm `sender` / `member.name` trước khi fallback về `dName`/`displayName`/`zaloName`.

### 2.3. Mở rộng model `src/api.rs` & trạng thái `src/app/`

1. **`src/api.rs`:**
   - `Thread` (`line 77`) và `thread_from_value` (`line 4914`): thêm `pub alias: String` đọc từ `v["alias"]`.
   - `FriendItem` (`line 5009`) và `friends_list_refresh` (`line 5075`): thêm `pub alias: String` đọc từ `v["alias"]`.
2. **`src/app/store.rs`:**
   - Thêm `pub aliases: HashMap<String, String>` và `pub friends_rev: u64`.
   - Bổ sung `AppStore::rebuild_aliases_from_lists(&mut self)` (hoặc cập nhật đồng bộ mỗi khi gán `s.threads` / `s.friends` / `s.aliases`).
3. **`src/app/events.rs` & `src/app/social_actions.rs`:**
   - Trong `handle_contacts_synced` (`events.rs:1481`): ngoài `refresh_friends_silent` và `load_threads`, nếu đang mở nhóm (`s.active` là group) thì refresh lại `group_info` / `load_history` hiện hành để tên thành viên & tên người gửi trong khung chat đổi theo ngay.
   - Trong `social_actions::alias_now` (`social_actions.rs:2344`): cập nhật ngay `s.aliases`, `s.friends_rev`, đồng thời gọi cả `refresh_threads_async` lẫn `refresh_friends_silent`.

---

## 3. Kế hoạch kiểm thử Backend

1. **Unit tests (`crates/zalo-app` & `src/`):**
   - Test `resolve_preferred_contact_name`: kiểm tra thứ tự ưu tiên `aliases_map` -> `alias`/`pbName` -> `displayName` -> `zaloName`.
   - Test `Db::remember_user` / `remember_users_batch` không ghi đè tên khi `uid` đã có trong `settings("user_aliases")`, nhưng vẫn cập nhật bình thường cho người lạ chưa có alias.
   - Test `thread_from_value` và `FriendItem` parse đúng `alias` + `zalo_name`.
2. **Kiểm chứng Cargo/Clippy:**
   - `cargo check --offline`
   - `cargo test --offline -p zalo-app`
   - `cargo test --offline -p zalo-core`
   - `cargo test --offline --bin zalo-rust -- --test-threads=1`
   - `cargo clippy --offline --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`
