# PLAN_20261215_04_BACKEND — Fix Crash QR Login, Xử lý Đẩy Logout, Đồng bộ Thủ công (Tin nhắn + Danh bạ) & Vòng đời Profile

## Mục tiêu
Gói thay đổi Backend (`crates/zalo-core`, `crates/zalo-app`, `src/api.rs`, `src/app/`) chuẩn bị cho bản phát hành kế tiếp (`v1.1.4`):
1. Bảo đảm bản vá crash GPUI `FIX_20261215_01_FRONTEND` được đưa vào bản phát hành mới và rà soát toàn bộ đường dẫn gọi sự kiện/lưu trữ.
2. Phát hiện và xử lý triệt để mọi tình huống bị máy chủ/điện thoại đẩy đăng xuất (`session-expired`, HTTP `401/403`, error code `600`, WS kick) khi ứng dụng vẫn đang mở hoặc ẩn khay hệ thống.
3. Tạo luồng **Đồng bộ thủ công hợp nhất với điện thoại (Tin nhắn + Danh bạ/Nhóm/Tên gợi nhớ)** có thể chủ động gọi bất kỳ lúc nào.
4. Bổ sung API Backend để **Xoá hồ sơ an toàn** (kể cả khi cửa sổ phụ đang mở trên Windows), **Đăng nhập lại (Relog)**, **Ẩn/Mở cửa sổ qua IPC (`HIDE` / `SHOW`)** và **chia sẻ bộ đếm thông báo/tin nhắn chưa đọc giữa các hồ sơ**.

---

## 1. Xác minh & đưa bản fix crash QR login vào bản mới
- **Tài liệu liên quan:** `docs/fixes/FIX_20261215_01_FRONTEND.md`
- **Thay đổi đã kiểm chứng trong `src/app/events.rs`:**
  - `handle_qr_done` và `reset_session` không còn gọi `refresh_backup_metadata(store.clone(), cx)` bên trong `store.update(cx, |s, cx| ...)`.
- **Gia cố thêm trong `crates/zalo-app/src/session.rs` (`complete_login` & `session_status`):**
  - Đánh dấu setting `initial_sync_pending = "1"` khi `auto_sync = true` trước khi `spawn_initial_sync`, và xoá cờ này khi `sync` hoàn tất hoặc người dùng huỷ/bỏ qua (`initial_sync_done` được ghi).
  - Nếu lần khởi động kế tiếp khôi phục phiên qua `session_status()` nhưng `initial_sync_pending == "1"` và DB chưa có đồng bộ hoàn tất, phát sự kiện `"sync-pending-reminder"` lên UI để gợi ý/tự mở modal đồng bộ (tránh rơi im lặng nếu app bị đóng/gián đoạn ngay sau khi quét QR).

---

## 2. Xử lý triệt để khi bị đẩy Logout nhưng App chưa bị thoát

### Hiện trạng vấn đề
- Trong `crates/zalo-app/src/live.rs`:
  - `is_session_expired()` hiện mới kiểm tra `v["error_code"] == 600`. Nếu Zalo đẩy frame ngắt/kick phiên từ thiết bị khác qua mã lỗi hoặc `controls` khác, hoặc nếu WS rớt lặp đi lặp lại trong khi mọi HTTP API trả về `ZaloApiError::Coded { code: 600, .. }` / HTTP `401`/`403`, UI không nhận được tín hiệu đăng xuất.
- Trong `crates/zalo-app/src/session.rs` (`force_logout`):
  - Chưa gọi `self.next_qr_generation()`, chưa gọi `self.reset_account_caches()`, chưa dọn `clear_profile_session_meta(...)` trên `profiles.json`, và chưa có cờ chống gọi lặp (`AtomicBool` theo `session_gen`) khi nhiều request cùng lúc trả lỗi 600/401.
- Trong `src/app/events.rs` (`reset_session` & `"session-expired"`):
  - `reset_session` mới đóng 3 modal (`settings_open`, `sync_open`, `logout_confirm`) mà bỏ sót `close_overlay_modals()`, chưa xoá danh sách bạn bè/lời mời trong `AppStore`, chưa reset nhãn khay hệ thống & thông báo (`tray::set_account_label("")`, `notification::set_account_label("")`).

### Thiết kế Backend
1. **Bộ nhận diện lỗi phiên tập trung trong `crates/zalo-app/src/session.rs`:**
   - Thêm helper `pub(crate) fn is_auth_invalidated_error(err: &zalo_core::error::ZaloApiError) -> bool` và `is_auth_invalidated_code(code: i64) -> bool`:
     - Bắt `ZaloApiError::Coded { code, .. }` với `code == 600` (session hết hạn/thu hồi) và các mã đẩy phiên tương ứng từ Zalo server.
     - Bắt HTTP `401` / `403` từ `ZaloApiError::Http` hoặc `ZaloApiError::Message` chứa `HTTP 401` / `HTTP 403`.
   - Thêm method `AppCore::handle_api_auth_error(&self, err_msg: &str)` / hook tại điểm gọi `pc_get_with_cookies` / `pc_post` cấp `AppCore`: khi phát hiện lỗi xác thực nghiêm trọng ở phiên đang chạy (`!matches!(self.current_uid(), None)`), kiểm tra lại qua `validate_session()` (hoặc kích hoạt ngay nếu là `code == 600` xác thực) rồi gọi `self.force_logout()`.
2. **Hoàn thiện `crates/zalo-app/src/live.rs`:**
   - Mở rộng `is_session_expired(v: &Value)` kiểm tra cả `error_code` ở top-level và bên trong `/data/error_code`, đồng thời bắt các tín hiệu đẩy phiên trên WS (vd. `cmd == 3000` / push kick nếu kèm mã lỗi phiên hoặc `error_code == 600`).
   - Khi `WsPoll::Closed` xảy ra ngay sau handshake với `!received` liên tiếp hoặc `Outcome::Closed`, giảm ngưỡng xác minh nhanh: nếu trước đó chưa từng nhận frame hợp lệ quá 2 lần (hoặc WS đóng ngay lập tức với server auth failure), gọi `validate_session()` ngay thay vì đợi đủ 3 chu kỳ backoff dài.
3. **Chuẩn hoá `AppCore::force_logout(&self)` (`crates/zalo-app/src/session.rs`):**
   - Dùng `AtomicU64` / so sánh `session_gen` để bảo đảm mỗi phiên chỉ bắn `"session-expired"` đúng **1 lần**.
   - Thứ tự nguyên tử: `bump_session_gen()` → `set_cancel(true)` → `call.hangup()` → `group_engine::force_stop` → `sync::reset_state` → `stop_live()` → `next_qr_generation()` → `reset_account_caches()` → `clear_session_state()` → `db.switch_to_empty()` → xoá `session.json` + `clear_legacy_secret()` → `profiles::clear_profile_session_meta(...)` → phát `"session-expired"` kèm `{ "reason": "remote_or_expired" }`.
4. **Dọn sạch trạng thái tầng App (`src/app/events.rs` & `src/api.rs`):**
   - Trong `reset_session(store, cx)`: gọi `s.close_overlay_modals()`, dọn sạch `s.friends`, `s.incoming_reqs`, `s.sent_reqs`, `s.threads`, `s.messages`, `s.notifications`, reset `tray::set_account_label("")` và `notification::set_account_label("")`, dừng audio preview.
   - Trong nhánh `"session-expired"`: đảm bảo gọi `reset_session(store.clone(), cx)` rồi hiển thị thông báo rõ ràng, đồng thời đánh thức/thông báo cho người dùng (kể cả khi cửa sổ đang thu gọn dưới tray) và chuyển thẳng sang `start_qr(...)`.

---

## 3. Chủ động gọi Đồng bộ thủ công với điện thoại & Đồng bộ cả Danh bạ

### Thiết kế Backend (`crates/zalo-app/src/sync.rs`, `crates/zalo-app/src/chat.rs`, `src/api.rs`, `src/app/call_actions.rs`)
1. **Hợp nhất luồng đồng bộ Danh bạ & Nhóm (`AppCore::sync_contacts_and_groups(&self)`):**
   - Chạy nền trong Tokio (`spawn_bg`):
     1. Ép làm mới bạn bè từ máy chủ (bỏ qua cache 30s): `self.friends_list_refresh(true).await` → giải mã `displayName`, `zaloName`, `avatar`, `sdob`, trạng thái online, và lưu xuống SQLite (`batch_persist_friend_identities`).
     2. Làm mới đồng thời:
        - `self.get_aliases().await` (`/api/alias/list/v2`) → ghi nhận tên gợi nhớ vào DB cục bộ để tên liên hệ khớp với điện thoại.
        - `self.friend_requests_incoming().await` & `self.friend_requests_sent().await`.
        - `self.threads().await` (bao gồm đồng bộ lại danh sách nhóm `/api/group/getlg/v4` và `/api/group/getlg/v3` + cập nhật `migrate_global_ids`).
     3. Xoá cache RAM `invalidate_friends_cache()` sau khi hoàn tất hoặc cập nhật `friends_raw_cache` mới nhất, trả về thống kê `{ friends_count, groups_count, aliases_count, incoming_count }`.
     4. Phát sự kiện `"contacts-synced"` kèm payload thống kê để `AppStore` tự động nạp lại `s.friends`, `s.incoming_reqs`, `s.sent_reqs`, `s.threads` trên UI tức thì.
2. **Mở rộng tiến trình đồng bộ với điện thoại (`sync::start_with_mode` & `src/api.rs`):**
   - Thêm tuỳ chọn đồng bộ 2 chiều trong `src/api.rs`:
     - `api::sync_contacts_now()` → gọi `core().sync_contacts_and_groups().await` (chạy độc lập chỉ làm mới danh bạ/nhóm/tên gợi nhớ từ điện thoại/máy chủ, không cần đợi xác nhận chuyển tin nhắn).
     - `api::sync_start()` / `api::sync_start_full()` → chạy bước đồng bộ danh bạ/nhóm/tên gợi nhớ trước khi (hoặc song song lúc) gửi `CMD_SYNC_REQUEST` tới điện thoại; khi hoàn tất cả tin nhắn lẫn danh bạ, phát thêm `"contacts-synced"` và cập nhật số liệu danh bạ trong `sync-progress` JSON (`friends_synced`, `aliases_synced`).
3. **Action tầng App (`src/app/call_actions.rs` / `src/app/social_actions.rs`):**
   - Bổ sung `sync_contacts_with_phone(store, cx)` và mở rộng `sync_start_mode(store, full, cx)` cập nhật trạng thái đồng bộ danh bạ + tin nhắn lên `AppStore.sync_progress` và toast thông báo kết quả cụ thể (vd. *"Đã đồng bộ 142 bạn bè, 28 nhóm và tin nhắn mới nhất"*).

---

## 4. API & Cơ chế IPC cho Xoá Profile và Đăng nhập lại (Relog)

### Thiết kế Backend (`crates/zalo-app/src/profiles.rs`, `src/system/single_instance.rs`, `src/api.rs`, `src/app/events.rs`)
1. **Thêm hàm `relog_profile` và chia sẻ trạng thái badge chưa đọc trong `crates/zalo-app/src/profiles.rs`:**
   - `clear_profile_session_only(base_dir, id)`: xoá `session.json` trong thư mục dữ liệu hồ sơ `profile_data_dir(base_dir, id)` và xoá `uid`/`display_name`/`avatar_url` trong `profiles.json` (giữ nguyên tên nhãn hồ sơ và kho DB cũ nếu không yêu cầu xoá sạch).
   - `delete_profile` đã có sẵn (từ chối `"default"`), bổ sung dọn thêm file badge `<base_dir>/profile-badges/<id>.json` và file lệnh IPC tạm nếu có.
   - **Đồng bộ bộ đếm thông báo/tin nhắn chưa đọc liên tiến trình (`profile-badges/<id>.json`):**
     - Struct `ProfileRuntimeBadge { unread_count: u64, notif_count: u64, window_visible: bool, updated_ts: i64 }` lưu riêng theo từng `profile_id` tại `<base_data_dir>/profile-badges/<id>.json` (chỉ chứa số đếm + trạng thái ẩn/hiện cửa sổ, **không** chứa nội dung tin/cookie/secret; mỗi hồ sơ chỉ ghi tệp của chính mình để không xung đột khoá tệp trên Windows).
     - Khi `AppStore::sync_unread_badge()`, danh sách thông báo (`notifications`), hoặc trạng thái ẩn/hiện cửa sổ thay đổi (và khi thoát app), gọi `api::update_current_profile_runtime_badge(unread, notif, visible)` ghi nguyên tử (temp + rename).
     - Hàm `list_profile_runtime_badges(base_dir)` đọc toàn bộ tệp dưới `profile-badges/` kèm kiểm tra `updated_ts` còn mới hay hồ sơ đã đóng để hiển thị chính xác huy hiệu số lượng thông báo lên avatar profile ở thanh bên của các cửa sổ còn lại.
2. **Hỗ trợ gửi lệnh điều khiển tới tiến trình hồ sơ phụ đang chạy (`src/system/single_instance.rs`):**
   - Trên **Unix (Linux/macOS)**: qua `unix_socket_path_for(profile_id)` đã có `SHOW`/`PING`, bổ sung lệnh `HIDE\n`, `QUIT\n` và `RELOG\n`.
   - Trên **Windows**: giữ nguyên Named Mutex + `ShowMainEvent` cho mở trùng bình thường, và thêm cơ chế lệnh nhẹ theo hồ sơ (ghi lệnh có kiểm soát trong `<profile_data_dir>/.profile-cmd` kết hợp đánh thức Named Event `Local\ZaloRustProfileCmdEvent_v1_<id>` hoặc dùng chung `ShowMainEvent` kiểm tra `.profile-cmd` trước khi mặc định nổi cửa sổ) để listener nền của hồ sơ đích thực thi:
     - `SHOW`: bật/nổi lại cửa sổ chính (`AppEvent::FocusMainWindow`) kể cả khi cửa sổ đang ở trạng thái ẩn.
     - `HIDE`: ẩn cửa sổ chính của hồ sơ đó xuống nền (`AppEvent::HideMainWindow`) mà vẫn giữ WS, thông báo và cập nhật `profile-badges/<id>.json` hoạt động.
     - `QUIT`: thoát êm (`mark_quitting()` + `AppEvent::QuitApp`), giúp thao tác **Xoá hồ sơ đang mở** ở cửa sổ khác có thể đóng sạch tiến trình phụ, chờ PID kết thúc (tối đa 5s) rồi xoá thư mục an toàn không dính lock SQLite/exe trên Windows.
     - `RELOG`: gọi `api::logout(false)` + `reset_session()` + `start_qr()` ngay trong cửa sổ hồ sơ đó và nổi cửa sổ lên trước.
3. **API mức cao trong `src/api.rs` & cấu hình ẩn cửa sổ trong `src/system/window_state.rs`:**
   - Thêm tuỳ chọn `auto_hide_on_profile_switch: bool` (mặc định `false`) vào `ShellSettings` để người dùng có thể chọn tự động ẩn cửa sổ hiện tại khi bấm chuyển sang hồ sơ khác trên thanh left sidebar.
   - `api::hide_profile_window(id: &str)` / `api::relog_profile(id: &str, wipe_data: bool)` / `api::delete_profile_closing_if_running(id: &str)`:
     - `relog_profile`: nếu `id == active_profile_id()`, tầng app chạy `logout_now` + `start_qr`; nếu hồ sơ khác đang chạy, gửi `RELOG` (hoặc `QUIT` → xoá dữ liệu → `launch_profile`); nếu đang đóng, `clear_profile_session_only` (+ wipe nếu chọn) rồi `launch_profile(id)`.
     - `delete_profile_closing_if_running`: từ chối `"default"` và `active_profile_id()`; nếu đang chạy thì gửi `QUIT`, đợi tối đa 5s cho `!is_profile_running(id)` rồi gọi `zalo_app::profiles::delete_profile(&base, id)`.
   - `api::rail_profile_summaries()`: gộp `list_profiles(&base)` + `list_profile_runtime_badges(&base)` + trạng thái `running` của từng hồ sơ để UI thanh bên đọc nhanh không chặn luồng chính.

---

## Kế hoạch kiểm chứng (Verification Plan)
1. **Unit tests mới:**
   - `crates/zalo-app/src/session.rs`: test `is_auth_invalidated_error` bắt đúng code `600`, HTTP `401/403`, không nhầm lỗi mạng thông thường; test `force_logout` dọn `session.json`, DB `switch_to_empty`, và idempotent.
   - `crates/zalo-app/src/live.rs`: test `is_session_expired` với các payload `error_code: 600` top-level / nested.
   - `crates/zalo-app/src/profiles.rs`: test `clear_profile_session_only`, `write_profile_runtime_badge` / `list_profile_runtime_badges`, và `delete_profile` dọn cả file badge.
   - `src/system/single_instance.rs`: test parse lệnh IPC `SHOW` / `HIDE` / `RELOG` / `QUIT`.
2. **Cổng kiểm chứng bắt buộc:**
   - `cargo check`
   - `cargo test`
   - `cargo test -p zalo-app`
   - `cargo clippy --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`
