# PROCESS_20261215_08_FRONTEND — Hiển thị tên theo Danh bạ điện thoại / Tên gợi nhớ trên UI

Thực thi kế hoạch [PLAN_20261215_06_FRONTEND.md](file:///d:/VNPT/Source/github.com/zalo-rust/docs/plans/PLAN_20261215_06_FRONTEND.md).

## Tệp đã thay đổi
- `src/ui/common.rs`
  - Cập nhật `resolve_person_identity`: đưa `store.aliases` (cùng `thread.alias` / `friend.alias`) lên ưu tiên hàng đầu sau `my_uid`, trước `extra`, `cached_user_mini` và `group_info.members`, đồng thời giữ nguyên cơ chế lấy avatar.
  - Bổ sung unit test `resolve_person_identity_prefers_phonebook_alias_over_raw_profile`.
- `src/ui/contacts.rs`
  - Mở rộng `cached_friends_key` thành `(total_friends, friends_rev, query, only_online, sort_az)` để danh sách bạn bè tự dựng lại & sắp xếp A–Z mỗi khi đồng bộ danh bạ/đổi tên dù tổng số bạn không đổi.
  - Lọc tìm kiếm khớp theo cả `f.name` (tên ĐT), `f.alias` và `f.zalo_name`; hiển thị thêm dòng phụ `Zalo: <zalo_name>` khi tên hiển thị khác tên gốc Zalo.
- `src/ui/bubbles.rs`
  - `sender_avatar_for_msg` và `resolve_quote_owner_name`: ưu tiên `store.aliases` theo `uid` / `owner_id` để tên người gửi trong bong bóng tin nhắn nhóm và khối trích dẫn luôn khớp tên điện thoại.
- `src/ui/sidebar.rs`
  - Mở rộng tìm kiếm hội thoại trong `matched_threads` khớp theo cả `th.alias` và `f.zalo_name` của bạn bè tương ứng.

## Kết quả kiểm chứng sau chỉnh sửa cuối
- `cargo check --offline`: đạt (exit `0`).
- `cargo clippy --offline --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`: đạt (exit `0`).
- `cargo test --offline -p zalo-app`: `319` passed (`9` ignored), `0` failed.
- `cargo test --offline --bin zalo-rust -- --test-threads=1`: `262` passed, `1` failed (`system::appicon::tests::data_dir_respects_xdg_and_home` lỗi nền tảng có sẵn trên Windows).
