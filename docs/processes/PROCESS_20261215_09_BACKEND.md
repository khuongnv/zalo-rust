# PROCESS_20261215_09_BACKEND — Phát hành Self-Hosted Zalo Rust v1.1.5

Thực thi quy trình `/deploy-app` phát hành phiên bản **Zalo Rust v1.1.5** (`tag: v1.1.5`) trực tiếp lên GitHub Releases (`khuongnv/zalo-rust`) sau khi hoàn tất đồng bộ tên hiển thị theo Danh bạ điện thoại / Tên gợi nhớ.

## Thay đổi phát hành (`v1.1.4` -> `v1.1.5`)
- Nâng `version` trong `Cargo.toml` (và đồng bộ `Cargo.lock`) từ `1.1.4` lên `1.1.5`.
- Toàn bộ thay đổi trong bản phát hành (chi tiết tại [PROCESS_20261215_08_BACKEND.md](file:///d:/VNPT/Source/github.com/zalo-rust/docs/processes/PROCESS_20261215_08_BACKEND.md) và [PROCESS_20261215_08_FRONTEND.md](file:///d:/VNPT/Source/github.com/zalo-rust/docs/processes/PROCESS_20261215_08_FRONTEND.md)):
  - Phân trang đầy đủ `/api/alias/list/v2` (`> 200` liên hệ) kèm `load_aliases_map(force)` và nhận diện `alias` / `pbName` / `phonebookName`.
  - Hợp nhất ưu tiên tên danh bạ ĐT / gợi nhớ cho toàn bộ danh sách Bạn bè (`friends_list_refresh`), Hội thoại (`threads`), `lastSender` trong nhóm, lịch sử tin nhắn nhóm, thành viên nhóm (`group_info`), realtime WebSocket (`live.rs`), bong bóng tin nhắn, trích dẫn trả lời, `@mention` và thẻ hồ sơ (`resolve_person_identity`).
  - Bảo vệ tên alias trong SQLite (`db.rs`, `batch_persist_friend_identities`) không bị `dName`/`zaloName` gốc ghi đè.
  - Sửa cache `ContactsPaneView` theo `friends_rev` để tự render & sắp xếp lại A–Z ngay khi tên thay đổi dù tổng số bạn giữ nguyên.

## Asset phát hành (`dist/release-assets/`)
- `zalo-rust-windows-x64.zip` — `236,981,790` bytes
  - SHA-256: `0d585d3ee10a31b5ed8e1681cb745b3fd6e80bb21aa22a9f1d53eb09e15f302b`
- `latest.json` — `659` bytes (`https://github.com/khuongnv/zalo-rust/releases/download/v1.1.5/zalo-rust-windows-x64.zip`)
- `SHA256SUMS.txt` — `93` bytes

## Kết quả kiểm chứng
- `python -m py_compile scripts/generate-latest-json.py scripts/gen-updater-keys.py`: đạt (exit `0`).
- `cargo check --offline`: đạt (exit `0`).
- `cargo clippy --offline --bin zalo-rust -- -D clippy::correctness -D clippy::let_underscore_future`: đạt (exit `0`).
- `cargo test --offline -p zalo-core`: `70` + `4` + `3` passed (`27` ignored), `0` failed.
- `cargo test --offline -p zalo-media`: `13` passed (`2` ignored), `0` failed.
- `cargo test --offline -p zalo-app`: `319` passed (`9` ignored), `0` failed.
- `cargo test --offline --bin zalo-rust -- --test-threads=1` (trước bump version `1.1.4`): `262` passed, `1` failed (`system::appicon::tests::data_dir_respects_xdg_and_home` lỗi nền tảng có sẵn trên Windows kỳ vọng `/opt/data`).
- `powershell -ExecutionPolicy Bypass -File scripts/publish-release.ps1 -Version "1.1.5"`: đạt (exit `0`, biên dịch `--release` xong trong `8m 35s`).
