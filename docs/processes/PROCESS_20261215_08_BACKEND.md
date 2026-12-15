# PROCESS_20261215_08_BACKEND — Đồng bộ tên hiển thị theo Danh bạ / Tên gợi nhớ điện thoại toàn hệ thống

Thực thi kế hoạch [PLAN_20261215_06_BACKEND.md](file:///d:/VNPT/Source/github.com/zalo-rust/docs/plans/PLAN_20261215_06_BACKEND.md).

## Tệp đã thay đổi
- `crates/zalo-app/src/chat.rs`
  - `get_aliases`: bổ sung phân trang `page = 1..=30` (`count = 200`) để lấy đủ toàn bộ tên gợi nhớ/danh bạ ĐT vượt ngưỡng 200 người, kèm hỗ trợ đọc linh hoạt `alias` / `pbName` / `displayName`.
  - Bổ sung `load_aliases_map(force)` với RAM TTL cache 60s + fallback `settings('user_aliases')` và đẩy đồng bộ tên xuống SQLite; tách helper `resolve_preferred_contact_name(uid, obj, aliases)` ưu tiên `alias / pbName / phonebookName > displayName > zaloName > username > uid`.
  - `friends_list_refresh(force)`: tải song song `fetch_friends_raw(force)` và `load_aliases_map(force)`, áp dụng tên ĐT lên `name`, giữ `zalo_name` gốc, thêm trường `alias` vào JSON.
  - `threads()`: nạp `load_aliases_map(false)` ngay từ đầu để `friend_db_ops`, `merge_thread_sources`, `latest_sender_meta_batch` (`lastSender` trong nhóm) và từng thẻ hội thoại 1-1 đều nhất quán dùng tên ĐT.
  - `sync_contacts_and_groups()`: đồng bộ `fetch_friends_raw(true)` & `load_aliases_map(true)` trước khi dựng `friends_list_refresh(false)` và `threads()` nhằm loại bỏ race condition ghi DB.
  - `sync_history`, `group_info`, `set_alias`: ưu tiên tên alias/ĐT cho người gửi lịch sử nhóm và thành viên nhóm; `set_alias` cập nhật ngay `alias_ram_cache`, `settings('user_aliases')`, `user_names`/`conversations` và phát `friends-changed`.
  - `batch_persist_friend_identities`: bảo vệ tên trong `user_aliases`, không để `dName`/`zaloName` thô ghi đè ngược lên tên ĐT đã đồng bộ.
  - Bổ sung test `resolve_preferred_contact_name_prioritizes_phonebook_alias`.
- `crates/zalo-app/src/db.rs`
  - Bổ sung `user_aliases_from_conn`, `user_aliases_map()`, `user_alias_for()`.
  - `user_names_from_conn`: overlay `user_aliases_from_conn` lên `user_names`.
  - `remember_user` & `remember_users_batch`: không ghi đè tên gốc lên `uid` đã có tên gợi nhớ/ĐT.
  - Bổ sung test `remember_user_does_not_overwrite_phonebook_alias`.
- `crates/zalo-app/src/live.rs`
  - Reaction push và tin nhắn WebSocket realtime đến đều ưu tiên `core.db.user_alias_for(&person)` trước `raw_dname` và không ghi đè tên gốc lên alias trong DB.
- `src/api.rs` & `src/app/{store.rs, chat_actions.rs, events.rs, social_actions.rs}`
  - Bổ sung `alias: String` vào `Thread` (`thread_from_value` + `threads_local_instant`) và `FriendItem`; thêm `api::cached_user_aliases()`.
  - `AppStore` bổ sung `aliases: HashMap<String, String>`, `friends_rev: u64`, `rebuild_aliases_from_lists()`, và overlay `aliases` trong `set_group_info()`.
  - `handle_contacts_synced`, `alias_now`, `refresh_friends_silent`, `load_threads` đồng bộ tức thì `s.aliases`, `s.friends_rev` và tự refresh nhóm đang mở nếu có.

## Kết quả kiểm chứng sau chỉnh sửa cuối
- `cargo check --offline`: đạt (exit `0`).
- `cargo clippy --offline --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`: đạt (exit `0`).
- `cargo test --offline -p zalo-core`: `70` + `4` + `3` passed (`27` ignored), `0` failed.
- `cargo test --offline -p zalo-media`: `13` passed (`2` ignored), `0` failed.
- `cargo test --offline -p zalo-app`: `319` passed (`9` ignored), `0` failed.
- `cargo test --offline --bin zalo-rust -- --test-threads=1`: `262` passed, `1` failed (`system::appicon::tests::data_dir_respects_xdg_and_home` lỗi có sẵn trên Windows do test kỳ vọng `/opt/data`).
