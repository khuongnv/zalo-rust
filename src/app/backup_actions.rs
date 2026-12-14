//! Điều phối sao lưu mã hoá độc lập (thủ công + lịch hằng ngày) và trình đọc Backup Offline.
//!
//! Mọi thao tác Argon2id, SQLCipher export, tải media còn thiếu, mã hoá AES-256-GCM và giải mã
//! xem lại đều chạy nền qua `spawn_bg` -> đẩy kết quả về `Entity<AppStore>` với `cx.notify()`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{App, AsyncApp, Entity};
use serde_json::json;

use crate::api;
use crate::app::{spawn_bg, AppStore, BackupJobState, BackupViewerState};
use crate::system::window_state::{self, ShellSettings};

const VIEWER_PAGE_SIZE: usize = 200;

/// Ngày & giờ local hiện tại (`("YYYY-MM-DD", "HH:MM")`).
pub fn local_ymd_and_hhmm() -> (String, String) {
    let dt = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    (
        format!("{:04}-{:02}-{:02}", dt.year(), u8::from(dt.month()), dt.day()),
        format!("{:02}:{:02}", dt.hour(), dt.minute()),
    )
}

/// Kiểm tra điều kiện kích hoạt lịch sao lưu hằng ngày tại `(now_ymd, now_hhmm)`:
/// - `backup_daily_enabled == true`
/// - `now_hhmm >= backup_daily_time` (chuẩn 24h `"HH:MM"`)
/// - `backup_last_run_date != now_ymd` (mỗi ngày chỉ chạy 1 lần)
pub fn should_run_daily_backup(now_ymd: &str, now_hhmm: &str, settings: &ShellSettings) -> bool {
    if !settings.backup_daily_enabled || now_ymd.is_empty() || now_hhmm.is_empty() {
        return false;
    }
    let Some(target) = window_state::normalize_hhmm(&settings.backup_daily_time) else {
        return false;
    };
    now_hhmm >= target.as_str() && settings.backup_last_run_date != now_ymd
}

/// Thư mục đích sao lưu hiệu lực (`backup_dir` hoặc `<data_dir>/backups`).
pub fn effective_backup_dir(settings: &ShellSettings) -> PathBuf {
    let custom = settings.backup_dir.trim();
    if !custom.is_empty() {
        PathBuf::from(custom)
    } else {
        api::backup_default_dir()
    }
}

/// Làm mới trạng thái có mật khẩu lịch backup trong OS Keyring & số ảnh/video có thể tải thêm.
pub fn refresh_backup_metadata(store: Entity<AppStore>, cx: &mut App) {
    let include_files = store.read(cx).shell_settings.backup_include_files;
    let gen = store.read(cx).session_gen;
    let handle = spawn_bg(async move {
        tokio::task::spawn_blocking(move || {
            let has_key = api::has_scheduled_backup_passphrase();
            let missing = api::backup_missing_media_count(None, include_files);
            (has_key, missing)
        })
        .await
        .unwrap_or((false, 0))
    });
    cx.spawn(async move |cx: &mut AsyncApp| {
        if let Ok((has_key, missing)) = handle.await {
            let _ = cx.update(|cx| {
                store.update(cx, |s, cx| {
                    if s.session_gen == gen {
                        s.backup_has_scheduled_key = has_key;
                        s.backup_missing_media_count = missing;
                        cx.notify();
                    }
                });
            });
        }
    })
    .detach();
}

/// Khởi chạy bộ lập lịch sao lưu hằng ngày ở nền + dọn file tạm Viewer từ phiên crash trước.
pub fn start_daily_backup_scheduler(store: Entity<AppStore>, cx: &mut App) {
    spawn_bg(async {
        api::cleanup_stale_backup_viewer_temps();
    });

    cx.spawn(async move |cx: &mut AsyncApp| {
        cx.background_executor()
            .timer(Duration::from_secs(15))
            .await;

        let mut warned_missing_key_date = String::new();
        loop {
            let (ymd, hhmm) = local_ymd_and_hhmm();
            let check = cx.update(|cx| {
                let s = store.read(cx);
                if !s.logged_in || s.backup_job.running {
                    return None;
                }
                if should_run_daily_backup(&ymd, &hhmm, &s.shell_settings) {
                    Some((s.session_gen, s.shell_settings.clone()))
                } else {
                    None
                }
            });

            if let Some((gen, settings)) = check {
                let pass_res = spawn_bg(async {
                    tokio::task::spawn_blocking(api::load_scheduled_backup_passphrase)
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()))
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));

                match pass_res {
                    Ok(Some(passphrase)) => {
                        let opts = api::BackupOptions {
                            thread_ids: None,
                            include_media: true,
                            prefetch_missing_media: settings.backup_prefetch_missing_media,
                            include_files: settings.backup_include_files,
                            mode: api::BackupMode::Daily,
                            keep_last: settings.backup_keep_last.clamp(1, 90) as u16,
                        };
                        let _ = cx.update(|cx| {
                            if store.read(cx).session_gen == gen {
                                start_backup_internal(
                                    store.clone(),
                                    effective_backup_dir(&settings),
                                    passphrase,
                                    opts,
                                    cx,
                                );
                            }
                        });
                    }
                    Ok(None) | Err(_) => {
                        if warned_missing_key_date != ymd {
                            warned_missing_key_date = ymd.clone();
                            let msg = "Chưa có mật khẩu sao lưu lịch trong Keyring";
                            let next = window_state::update_settings(&json!({
                                "backup_last_status": msg,
                            }));
                            let _ = cx.update(|cx| {
                                store.update(cx, |s, cx| {
                                    s.shell_settings = next;
                                    s.backup_has_scheduled_key = false;
                                    cx.notify();
                                });
                            });
                        }
                    }
                }
            }

            cx.background_executor()
                .timer(Duration::from_secs(60))
                .await;
        }
    })
    .detach();
}

/// Chạy sao lưu thủ công theo cấu hình từ UI.
pub fn start_manual_backup(
    store: Entity<AppStore>,
    passphrase: String,
    thread_ids: Option<Vec<String>>,
    include_files: bool,
    prefetch_missing_media: bool,
    cx: &mut App,
) {
    let settings = store.read(cx).shell_settings.clone();
    let dest = effective_backup_dir(&settings);
    let opts = api::BackupOptions {
        thread_ids,
        include_media: true,
        prefetch_missing_media,
        include_files,
        mode: api::BackupMode::Manual,
        keep_last: settings.backup_keep_last.clamp(1, 90) as u16,
    };
    start_backup_internal(store, dest, passphrase, opts, cx);
}

/// Huỷ tác vụ sao lưu đang chạy (chỉ đánh dấu cờ cancel; không chạm dữ liệu gốc).
pub fn cancel_running_backup(store: Entity<AppStore>, cx: &mut App) {
    store.update(cx, |s, cx| {
        if let Some(flag) = &s.backup_cancel {
            flag.store(true, Ordering::Relaxed);
            s.backup_job.phase = "Đang dừng…".into();
            cx.notify();
        }
    });
}

fn start_backup_internal(
    store: Entity<AppStore>,
    dest_root: PathBuf,
    passphrase: String,
    opts: api::BackupOptions,
    cx: &mut App,
) {
    let (already_running, gen, account_name) = {
        let s = store.read(cx);
        let name = if !s.me.name.trim().is_empty() {
            s.me.name.clone()
        } else {
            s.account.clone()
        };
        (s.backup_job.running, s.session_gen, name)
    };
    if already_running {
        return;
    }

    let is_daily = opts.mode == api::BackupMode::Daily;
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_bg = cancel.clone();
    let shared_prog = Arc::new(Mutex::new(api::BackupProgress {
        phase: "Đang chuẩn bị…".into(),
        ..Default::default()
    }));
    let prog_cb = shared_prog.clone();

    store.update(cx, |s, cx| {
        s.backup_cancel = Some(cancel.clone());
        s.backup_job = BackupJobState {
            running: true,
            is_daily,
            phase: "Đang chuẩn bị…".into(),
            ..Default::default()
        };
        cx.notify();
    });

    let mut handle = spawn_bg(async move {
        api::create_encrypted_backup(
            account_name,
            dest_root,
            passphrase,
            opts,
            move |p| {
                if let Ok(mut g) = prog_cb.lock() {
                    *g = p;
                }
            },
            cancel_bg,
        )
        .await
    });

    cx.spawn(async move |cx: &mut AsyncApp| {
        loop {
            match futures_lite::future::poll_once(&mut handle).await {
                Some(join_res) => {
                    let result = join_res.unwrap_or_else(|e| Err(format!("Lỗi tác vụ sao lưu: {e}")));
                    let (ymd, hhmm) = local_ymd_and_hhmm();
                    match result {
                        Ok(report) => {
                            let summary = format!(
                                "{} {} ({} tin, {} media{})",
                                if is_daily { "Lịch" } else { "Thủ công" },
                                hhmm,
                                report.manifest.msg_count,
                                report.manifest.media_count,
                                if report.manifest.skipped_urls > 0 {
                                    format!(", {} ảnh cũ hết hạn", report.manifest.skipped_urls)
                                } else {
                                    String::new()
                                }
                            );
                            let patch = if is_daily {
                                json!({
                                    "backup_last_run_date": ymd,
                                    "backup_last_status": summary,
                                })
                            } else {
                                json!({
                                    "backup_last_status": summary,
                                })
                            };
                            let next_settings = window_state::update_settings(&patch);
                            let report_dir = report.backup_dir.to_string_lossy().into_owned();
                            let _ = cx.update(|cx| {
                                store.update(cx, |s, cx| {
                                    if s.session_gen == gen {
                                        s.shell_settings = next_settings;
                                        s.backup_cancel = None;
                                        s.backup_job = BackupJobState {
                                            running: false,
                                            is_daily,
                                            phase: "Hoàn tất".into(),
                                            done_items: report.manifest.media_count as usize,
                                            total_items: report.manifest.media_count as usize,
                                            done_bytes: report.manifest.media_bytes,
                                            skipped_urls: report.manifest.skipped_urls,
                                            last_error: String::new(),
                                            last_report_dir: Some(report_dir),
                                            last_report_summary: summary.clone(),
                                        };
                                        if !is_daily {
                                            s.show_toast(
                                                format!("Sao lưu hoàn tất: {summary}"),
                                                false,
                                                cx,
                                            );
                                        }
                                        cx.notify();
                                    }
                                });
                            });
                        }
                        Err(err) => {
                            let status = format!(
                                "{} {} lỗi: {}",
                                if is_daily { "Lịch" } else { "Thủ công" },
                                hhmm,
                                err
                            );
                            let next_settings = window_state::update_settings(&json!({
                                "backup_last_status": status,
                            }));
                            let _ = cx.update(|cx| {
                                store.update(cx, |s, cx| {
                                    if s.session_gen == gen {
                                        s.shell_settings = next_settings;
                                        s.backup_cancel = None;
                                        s.backup_job.running = false;
                                        s.backup_job.phase.clear();
                                        s.backup_job.last_error = err.clone();
                                        if !is_daily {
                                            s.show_toast(err, true, cx);
                                        }
                                        cx.notify();
                                    }
                                });
                            });
                        }
                    }
                    break;
                }
                None => {
                    if let Ok(p) = shared_prog.lock().map(|g| g.clone()) {
                        let _ = cx.update(|cx| {
                            store.update(cx, |s, cx| {
                                if s.session_gen == gen && s.backup_job.running {
                                    s.backup_job.phase = p.phase;
                                    s.backup_job.done_items = p.done_items;
                                    s.backup_job.total_items = p.total_items;
                                    s.backup_job.done_bytes = p.done_bytes;
                                    s.backup_job.skipped_urls = p.skipped_urls;
                                    cx.notify();
                                }
                            });
                        });
                    }
                    cx.background_executor()
                        .timer(Duration::from_millis(160))
                        .await;
                }
            }
        }
    })
    .detach();
}

/// Mở kho lưu trữ backup mã hoá độc lập để xem lại offline (chỉ đọc).
pub fn open_backup_viewer(
    store: Entity<AppStore>,
    dir: PathBuf,
    passphrase: String,
    cx: &mut App,
) {
    let gen = store.read(cx).session_gen;
    let dir_str = dir.to_string_lossy().into_owned();
    store.update(cx, |s, cx| {
        s.backup_viewer_loading = true;
        s.backup_viewer_err.clear();
        cx.notify();
    });

    let handle = spawn_bg(async move {
        tokio::task::spawn_blocking(move || -> Result<BackupViewerState, String> {
            let arc = api::backup_open_archive(&dir, &passphrase)?;
            let manifest = arc.manifest().clone();
            let convs = arc.conversations();
            let selected_thread_id = convs.first().map(|c| c.id.clone());
            let msgs = if let Some(ref tid) = selected_thread_id {
                arc.messages(tid, None, VIEWER_PAGE_SIZE, 0)
            } else {
                Vec::new()
            };
            let has_more = msgs.len() >= VIEWER_PAGE_SIZE;
            let mut media_by_msg = HashMap::new();
            for entry in arc.media_entries() {
                if !entry.msg_id.is_empty() {
                    media_by_msg
                        .entry(format!("{}::{}", entry.thread_id, entry.msg_id))
                        .or_insert_with(|| entry.clone());
                }
            }
            Ok(BackupViewerState {
                dir: dir_str,
                manifest,
                convs,
                selected_thread_id,
                msgs,
                has_more,
                search: String::new(),
                loading_msgs: false,
                media_by_msg,
                archive: Arc::new(Mutex::new(arc)),
            })
        })
        .await
        .unwrap_or_else(|e| Err(format!("Lỗi giải mã gói backup: {e}")))
    });

    cx.spawn(async move |cx: &mut AsyncApp| {
        let res = handle
            .await
            .unwrap_or_else(|e| Err(format!("Tác vụ mở backup bị gián đoạn: {e}")));
        let _ = cx.update(|cx| {
            store.update(cx, |s, cx| {
                if s.session_gen != gen {
                    return;
                }
                s.backup_viewer_loading = false;
                match res {
                    Ok(viewer) => {
                        s.backup_viewer_err.clear();
                        s.backup_viewer = Some(viewer);
                    }
                    Err(err) => {
                        s.backup_viewer_err = err;
                    }
                }
                cx.notify();
            });
        });
    })
    .detach();
}

/// Đổi hội thoại hoặc tìm kiếm FTS5 trong trình xem Backup Offline.
pub fn viewer_query_thread(
    store: Entity<AppStore>,
    thread_id: String,
    search: String,
    cx: &mut App,
) {
    let (arc_opt, gen) = {
        let s = store.read(cx);
        (
            s.backup_viewer.as_ref().map(|v| v.archive.clone()),
            s.session_gen,
        )
    };
    let Some(arc) = arc_opt else { return };
    store.update(cx, |s, cx| {
        if let Some(v) = s.backup_viewer.as_mut() {
            v.selected_thread_id = Some(thread_id.clone());
            v.search = search.clone();
            v.loading_msgs = true;
            cx.notify();
        }
    });

    let tid_q = thread_id.clone();
    let search_q = search.clone();
    let handle = spawn_bg(async move {
        tokio::task::spawn_blocking(move || {
            let guard = arc.lock().ok()?;
            let q = search_q.trim();
            let q_opt = if q.is_empty() { None } else { Some(q) };
            Some(guard.messages(&tid_q, q_opt, VIEWER_PAGE_SIZE, 0))
        })
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
    });

    cx.spawn(async move |cx: &mut AsyncApp| {
        if let Ok(msgs) = handle.await {
            let _ = cx.update(|cx| {
                store.update(cx, |s, cx| {
                    if s.session_gen != gen {
                        return;
                    }
                    if let Some(v) = s.backup_viewer.as_mut() {
                        if v.selected_thread_id.as_deref() == Some(thread_id.as_str())
                            && v.search == search
                        {
                            v.has_more = msgs.len() >= VIEWER_PAGE_SIZE;
                            v.msgs = msgs;
                            v.loading_msgs = false;
                            cx.notify();
                        }
                    }
                });
            });
        }
    })
    .detach();
}

/// Tải thêm tin nhắn cũ hơn trong trình xem Backup Offline.
pub fn viewer_load_more(store: Entity<AppStore>, cx: &mut App) {
    let (arc_opt, tid_opt, search, offset, gen) = {
        let s = store.read(cx);
        let Some(v) = s.backup_viewer.as_ref() else {
            return;
        };
        if v.loading_msgs || !v.has_more {
            return;
        }
        (
            Some(v.archive.clone()),
            v.selected_thread_id.clone(),
            v.search.clone(),
            v.msgs.len(),
            s.session_gen,
        )
    };
    let (Some(arc), Some(tid)) = (arc_opt, tid_opt) else {
        return;
    };
    store.update(cx, |s, cx| {
        if let Some(v) = s.backup_viewer.as_mut() {
            v.loading_msgs = true;
            cx.notify();
        }
    });

    let tid_q = tid.clone();
    let search_q = search.clone();
    let handle = spawn_bg(async move {
        tokio::task::spawn_blocking(move || {
            let guard = arc.lock().ok()?;
            let q = search_q.trim();
            let q_opt = if q.is_empty() { None } else { Some(q) };
            Some(guard.messages(&tid_q, q_opt, VIEWER_PAGE_SIZE, offset))
        })
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
    });

    cx.spawn(async move |cx: &mut AsyncApp| {
        if let Ok(older) = handle.await {
            let _ = cx.update(|cx| {
                store.update(cx, |s, cx| {
                    if s.session_gen != gen {
                        return;
                    }
                    if let Some(v) = s.backup_viewer.as_mut() {
                        if v.selected_thread_id.as_deref() == Some(tid.as_str())
                            && v.search == search
                        {
                            v.has_more = older.len() >= VIEWER_PAGE_SIZE;
                            if !older.is_empty() {
                                let mut combined = older;
                                combined.extend(std::mem::take(&mut v.msgs));
                                v.msgs = combined;
                            }
                            v.loading_msgs = false;
                            cx.notify();
                        }
                    }
                });
            });
        }
    })
    .detach();
}

/// Đóng trình xem Backup Offline (tự giải phóng khoá AES và xoá file SQLite tạm).
pub fn close_backup_viewer(store: Entity<AppStore>, cx: &mut App) {
    store.update(cx, |s, cx| {
        s.backup_viewer = None;
        s.backup_viewer_loading = false;
        s.backup_viewer_err.clear();
        cx.notify();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daily_scheduler_gate_triggers_once_per_day_after_target_time() {
        let mut s = ShellSettings::default();
        assert!(!should_run_daily_backup("2026-12-14", "23:30", &s));

        s.backup_daily_enabled = true;
        s.backup_daily_time = "23:00".into();

        // Chưa tới giờ hẹn.
        assert!(!should_run_daily_backup("2026-12-14", "22:59", &s));
        // Đúng giờ / quá giờ hẹn trong ngày & chưa chạy hôm nay -> chạy.
        assert!(should_run_daily_backup("2026-12-14", "23:00", &s));
        assert!(should_run_daily_backup("2026-12-14", "23:45", &s));

        // Đã chạy hôm nay -> không chạy lặp.
        s.backup_last_run_date = "2026-12-14".into();
        assert!(!should_run_daily_backup("2026-12-14", "23:45", &s));

        // Sang ngày mới & tới giờ hẹn -> chạy lại bình thường.
        assert!(!should_run_daily_backup("2026-12-15", "08:00", &s));
        assert!(should_run_daily_backup("2026-12-15", "23:01", &s));
    }

    #[test]
    fn effective_backup_dir_uses_custom_or_default() {
        let mut s = ShellSettings::default();
        assert_eq!(effective_backup_dir(&s), api::backup_default_dir());

        s.backup_dir = "  D:\\ZaloBackups  ".into();
        assert_eq!(effective_backup_dir(&s), PathBuf::from("D:\\ZaloBackups"));
    }
}
