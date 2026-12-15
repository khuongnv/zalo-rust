//! Giao diện Sao lưu Mã hoá Độc lập (thủ công + lịch hằng ngày) & Trình xem Backup Offline
//! tích hợp trong `StorageModalView` (Tab 1: Sao lưu & Lịch, Tab 2: Xem lại Backup).

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    AnyElement, AsyncApp, Context, ElementId, Entity, FontWeight, ImageSource, ObjectFit,
    RenderImage, SharedString, Subscription, Window, div, img, px,
};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::tooltip::Tooltip;
use serde_json::json;

use crate::api;
use crate::app::{backup_actions, media_cache, spawn_bg, AppStore};
use crate::i18n::{Lang, t};
use crate::system::window_state;
use crate::ui::common::{fmt_size, fmt_time, modal_backdrop};
use crate::ui::icons::{IconKind, icon};
use crate::ui::theme::{Palette, hex, hexa, ui_px};

const VIEWER_IMG_CACHE_CAP: usize = 32;

pub struct BackupPanelState {
    store: Entity<AppStore>,
    manual_pass_input: Entity<InputState>,
    daily_time_input: Entity<InputState>,
    daily_pass_input: Entity<InputState>,
    viewer_dir_input: Entity<InputState>,
    viewer_pass_input: Entity<InputState>,
    viewer_search_input: Entity<InputState>,
    use_saved_key_for_manual: bool,
    backup_only_selected: bool,
    image_cache: HashMap<String, Option<Arc<RenderImage>>>,
    image_lru: Vec<String>,
    image_inflight: HashSet<String>,
    preview_image: Option<(String, Arc<RenderImage>)>,
    viewer_key_tag: String,
    _subs: Vec<Subscription>,
}

impl BackupPanelState {
    pub fn new(store: Entity<AppStore>, window: &mut Window, cx: &mut Context<crate::ui::storage_modal::StorageModalView>) -> Self {
        let (lang, init_time) = {
            let s = store.read(cx);
            (s.lang(), s.shell_settings.backup_daily_time.clone())
        };
        let manual_pass_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t(lang, "Mật khẩu gói backup (≥ 8 ký tự)…", "Backup passphrase (≥ 8 chars)…"))
                .masked(true)
        });
        let daily_time_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx).placeholder("23:00");
            st.set_value(init_time, window, cx);
            st
        });
        let daily_pass_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t(lang, "Mật khẩu riêng cho lịch tự động…", "Passphrase for scheduled backups…"))
                .masked(true)
        });
        let viewer_dir_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t(lang, "Chọn thư mục gói ZaloRust_Backup_…", "Select ZaloRust_Backup_… folder"))
        });
        let viewer_pass_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t(lang, "Nhập mật khẩu để giải mã…", "Enter passphrase to unlock…"))
                .masked(true)
        });
        let viewer_search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t(lang, "Tìm nội dung trong hội thoại (Enter)…", "Search inside conversation (Enter)…"))
        });

        let sub_dir = cx.subscribe(&viewer_dir_input, |_, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                cx.notify();
            }
        });
        let sub_search = cx.subscribe(&viewer_search_input, |this, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                this.backup.run_viewer_search(cx);
            }
        });

        Self {
            store,
            manual_pass_input,
            daily_time_input,
            daily_pass_input,
            viewer_dir_input,
            viewer_pass_input,
            viewer_search_input,
            use_saved_key_for_manual: false,
            backup_only_selected: false,
            image_cache: HashMap::new(),
            image_lru: Vec::new(),
            image_inflight: HashSet::new(),
            preview_image: None,
            viewer_key_tag: String::new(),
            _subs: vec![sub_dir, sub_search],
        }
    }

    pub fn sync_on_open(&mut self, window: &mut Window, cx: &mut Context<crate::ui::storage_modal::StorageModalView>) {
        let time_val = self.store.read(cx).shell_settings.backup_daily_time.clone();
        self.daily_time_input
            .update(cx, |inp, cx| inp.set_value(time_val, window, cx));
    }

    pub fn clear_viewer_image_cache(&mut self) {
        self.image_inflight.clear();
        self.image_lru.clear();
        self.preview_image = None;
        for (_, item) in self.image_cache.drain() {
            if let Some(img) = item {
                media_cache::queue_drop_image(img);
            }
        }
    }

    pub fn set_viewer_dir(
        &mut self,
        dir: String,
        window: &mut Window,
        cx: &mut Context<crate::ui::storage_modal::StorageModalView>,
    ) {
        self.viewer_dir_input
            .update(cx, |inp, cx| inp.set_value(dir, window, cx));
        cx.notify();
    }

    fn ensure_viewer_cache_matches(&mut self, cx: &Context<crate::ui::storage_modal::StorageModalView>) {
        let tag = self
            .store
            .read(cx)
            .backup_viewer
            .as_ref()
            .map(|v| format!("{}@{}", v.dir, v.manifest.created_at))
            .unwrap_or_default();
        if tag != self.viewer_key_tag {
            self.clear_viewer_image_cache();
            self.viewer_key_tag = tag;
        }
    }

    fn pick_backup_root_folder(&mut self, cx: &mut Context<crate::ui::storage_modal::StorageModalView>) {
        let store = self.store.clone();
        let (lang, cur_dir) = {
            let s = store.read(cx);
            (
                s.lang(),
                backup_actions::effective_backup_dir(&s.shell_settings),
            )
        };
        let title = t(lang, "Chọn thư mục lưu các gói backup", "Choose backup destination folder").to_string();
        cx.spawn(async move |_, cx: &mut AsyncApp| {
            let picked = spawn_bg(async move {
                crate::app::pick_folder_native(&title, Some(&cur_dir)).await
            })
            .await
            .ok()
            .flatten();
            if let Some(dir) = picked {
                let _ = cx.update(|cx| {
                    let next = window_state::update_settings(&json!({ "backup_dir": dir }));
                    store.update(cx, |s, cx| {
                        s.shell_settings = next;
                        s.show_toast(
                            t(s.lang(), "Đã cập nhật thư mục lưu backup", "Backup folder updated"),
                            false,
                            cx,
                        );
                    });
                });
            }
        })
        .detach();
    }

    fn pick_viewer_package_folder(
        &mut self,
        cx: &mut Context<crate::ui::storage_modal::StorageModalView>,
    ) {
        let (lang, init_dir) = {
            let s = self.store.read(cx);
            (
                s.lang(),
                backup_actions::effective_backup_dir(&s.shell_settings),
            )
        };
        let title = t(lang, "Chọn thư mục gói Backup (ZaloRust_Backup_…)", "Select Backup package folder").to_string();
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let picked = spawn_bg(async move {
                crate::app::pick_folder_native(&title, Some(&init_dir)).await
            })
            .await
            .ok()
            .flatten();
            if let Some(dir) = picked {
                let _ = this.update_in(cx, |view, window, cx| {
                    view.backup.viewer_dir_input.update(cx, |inp, cx| {
                        inp.set_value(dir, window, cx);
                    });
                    view.store.update(cx, |s, cx| {
                        s.backup_viewer_err.clear();
                        cx.notify();
                    });
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn save_schedule_config(
        &mut self,
        enabled: bool,
        keep_last: usize,
        cx: &mut Context<crate::ui::storage_modal::StorageModalView>,
    ) {
        let time_raw = self.daily_time_input.read(cx).text().to_string();
        let Some(norm_hhmm) = window_state::normalize_hhmm(&time_raw) else {
            self.store.update(cx, |s, cx| {
                s.show_toast(
                    t(s.lang(), "Giờ chạy phải theo dạng HH:MM (vd 23:00)", "Time must use HH:MM format (e.g. 23:00)"),
                    true,
                    cx,
                );
            });
            return;
        };
        let next = window_state::update_settings(&json!({
            "backup_daily_enabled": enabled,
            "backup_daily_time": norm_hhmm,
            "backup_keep_last": keep_last.clamp(1, 90),
        }));
        self.store.update(cx, |s, cx| {
            s.shell_settings = next;
            s.show_toast(
                t(s.lang(), "Đã lưu cấu hình lịch sao lưu", "Backup schedule settings saved"),
                false,
                cx,
            );
        });
    }

    fn save_daily_passphrase(
        &mut self,
        window: &mut Window,
        cx: &mut Context<crate::ui::storage_modal::StorageModalView>,
    ) {
        let pass = self.daily_pass_input.read(cx).text().to_string();
        if pass.chars().count() < 8 {
            self.store.update(cx, |s, cx| {
                s.show_toast(
                    t(s.lang(), "Mật khẩu sao lưu phải có ít nhất 8 ký tự", "Passphrase must be at least 8 characters"),
                    true,
                    cx,
                );
            });
            return;
        }
        let store = self.store.clone();
        self.daily_pass_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        cx.spawn(async move |_, cx: &mut AsyncApp| {
            let res = spawn_bg(async move {
                tokio::task::spawn_blocking(move || api::store_scheduled_backup_passphrase(&pass))
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()))
            })
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
            let _ = cx.update(|cx| {
                store.update(cx, |s, cx| {
                    match res {
                        Ok(()) => {
                            s.backup_has_scheduled_key = true;
                            s.show_toast(
                                t(s.lang(), "Đã mã hoá & lưu mật khẩu lịch vào OS Keyring", "Scheduled backup passphrase saved in Keyring"),
                                false,
                                cx,
                            );
                        }
                        Err(e) => s.show_toast(e, true, cx),
                    }
                });
            });
        })
        .detach();
    }

    fn clear_daily_passphrase(&mut self, cx: &mut Context<crate::ui::storage_modal::StorageModalView>) {
        let store = self.store.clone();
        cx.spawn(async move |_, cx: &mut AsyncApp| {
            let _ = spawn_bg(async {
                tokio::task::spawn_blocking(api::clear_scheduled_backup_passphrase).await
            })
            .await;
            let _ = cx.update(|cx| {
                store.update(cx, |s, cx| {
                    s.backup_has_scheduled_key = false;
                    s.show_toast(
                        t(s.lang(), "Đã xoá mật khẩu lịch khỏi máy", "Scheduled passphrase removed"),
                        false,
                        cx,
                    );
                });
            });
        })
        .detach();
    }

    fn trigger_manual_backup(
        &mut self,
        selected_threads: &HashSet<String>,
        window: &mut Window,
        cx: &mut Context<crate::ui::storage_modal::StorageModalView>,
    ) {
        let (logged_in, include_files, prefetch, has_sched, running) = {
            let s = self.store.read(cx);
            (
                s.logged_in,
                s.shell_settings.backup_include_files,
                s.shell_settings.backup_prefetch_missing_media,
                s.backup_has_scheduled_key,
                s.backup_job.running,
            )
        };
        if running || !logged_in {
            return;
        }
        let thread_ids = if self.backup_only_selected && !selected_threads.is_empty() {
            Some(selected_threads.iter().cloned().collect::<Vec<_>>())
        } else {
            None
        };
        let raw_pass = self.manual_pass_input.read(cx).text().to_string();
        if self.use_saved_key_for_manual && has_sched && raw_pass.is_empty() {
            let store = self.store.clone();
            cx.spawn(async move |_, cx: &mut AsyncApp| {
                let pass_res = spawn_bg(async {
                    tokio::task::spawn_blocking(api::load_scheduled_backup_passphrase)
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()))
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
                let _ = cx.update(|cx| match pass_res {
                    Ok(Some(p)) => {
                        backup_actions::start_manual_backup(store, p, thread_ids, include_files, prefetch, cx);
                    }
                    Ok(None) | Err(_) => {
                        store.update(cx, |s, cx| {
                            s.show_toast(
                                t(s.lang(), "Không đọc được mật khẩu lịch trong Keyring", "Could not read scheduled passphrase"),
                                true,
                                cx,
                            );
                        });
                    }
                });
            })
            .detach();
            return;
        }
        if raw_pass.chars().count() < 8 {
            self.store.update(cx, |s, cx| {
                s.show_toast(
                    t(s.lang(), "Vui lòng nhập mật khẩu gói backup ≥ 8 ký tự", "Please enter a passphrase ≥ 8 chars"),
                    true,
                    cx,
                );
            });
            return;
        }
        self.manual_pass_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        let store = self.store.clone();
        cx.defer(move |cx| {
            backup_actions::start_manual_backup(store, raw_pass, thread_ids, include_files, prefetch, cx);
        });
    }

    fn trigger_open_viewer(&mut self, cx: &mut Context<crate::ui::storage_modal::StorageModalView>) {
        let dir_str = self.viewer_dir_input.read(cx).text().to_string();
        let dir_str = dir_str.trim().to_string();
        let pass = self.viewer_pass_input.read(cx).text().to_string();
        if dir_str.is_empty() {
            self.store.update(cx, |s, cx| {
                s.backup_viewer_err = t(
                    s.lang(),
                    "Hãy chọn thư mục gói Backup trước.",
                    "Select a backup package folder first.",
                )
                .into();
                cx.notify();
            });
            return;
        }
        if pass.is_empty() {
            self.store.update(cx, |s, cx| {
                s.backup_viewer_err = t(
                    s.lang(),
                    "Hãy nhập mật khẩu giải mã gói backup.",
                    "Enter passphrase to decrypt backup.",
                )
                .into();
                cx.notify();
            });
            return;
        }
        self.clear_viewer_image_cache();
        let store = self.store.clone();
        let dir = PathBuf::from(dir_str);
        cx.defer(move |cx| {
            backup_actions::open_backup_viewer(store, dir, pass, cx);
        });
    }

    fn trigger_open_viewer_with_saved_key(
        &mut self,
        cx: &mut Context<crate::ui::storage_modal::StorageModalView>,
    ) {
        let dir_str = self.viewer_dir_input.read(cx).text().to_string();
        let dir_str = dir_str.trim().to_string();
        if dir_str.is_empty() {
            return;
        }
        let store = self.store.clone();
        self.clear_viewer_image_cache();
        cx.spawn(async move |_, cx: &mut AsyncApp| {
            let pass_res = spawn_bg(async {
                tokio::task::spawn_blocking(api::load_scheduled_backup_passphrase)
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()))
            })
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
            let _ = cx.update(|cx| match pass_res {
                Ok(Some(p)) => {
                    backup_actions::open_backup_viewer(store, PathBuf::from(dir_str), p, cx);
                }
                _ => {
                    store.update(cx, |s, cx| {
                        s.backup_viewer_err = t(
                            s.lang(),
                            "Không tìm thấy mật khẩu lịch trong OS Keyring.",
                            "No scheduled passphrase stored in Keyring.",
                        )
                        .into();
                        cx.notify();
                    });
                }
            });
        })
        .detach();
    }

    fn run_viewer_search(&mut self, cx: &mut Context<crate::ui::storage_modal::StorageModalView>) {
        let q = self.viewer_search_input.read(cx).text().to_string();
        let tid_opt = self
            .store
            .read(cx)
            .backup_viewer
            .as_ref()
            .and_then(|v| v.selected_thread_id.clone());
        let Some(tid) = tid_opt else { return };
        let store = self.store.clone();
        cx.defer(move |cx| {
            backup_actions::viewer_query_thread(store, tid, q, cx);
        });
    }

    fn ensure_viewer_image(
        &mut self,
        rel_path: &str,
        target_w: u32,
        cx: &mut Context<crate::ui::storage_modal::StorageModalView>,
    ) -> Option<Arc<RenderImage>> {
        self.ensure_viewer_cache_matches(cx);
        let key = format!("{rel_path}@{target_w}");
        if let Some(cached) = self.image_cache.get(&key) {
            return cached.clone();
        }
        if self.image_inflight.contains(&key) {
            return None;
        }
        let arc_opt = self
            .store
            .read(cx)
            .backup_viewer
            .as_ref()
            .map(|v| v.archive.clone());
        let Some(arc) = arc_opt else { return None };
        let tag_expected = self.viewer_key_tag.clone();
        self.image_inflight.insert(key.clone());
        let rel = rel_path.to_string();
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let decoded = spawn_bg(async move {
                tokio::task::spawn_blocking(move || {
                    let bytes = {
                        let g = arc.lock().ok()?;
                        g.read_media_bytes(&rel).ok()?
                    };
                    media_cache::decode_bytes_to_render_image_sized(&bytes, target_w, 0)
                })
                .await
                .ok()
                .flatten()
            })
            .await
            .ok()
            .flatten();

            let _ = this.update(cx, |view, cx| {
                view.backup.image_inflight.remove(&key);
                view.backup.ensure_viewer_cache_matches(cx);
                if view.backup.viewer_key_tag != tag_expected {
                    if let Some(img) = decoded {
                        media_cache::queue_drop_image(img);
                    }
                    return;
                }
                if view.backup.image_cache.len() >= VIEWER_IMG_CACHE_CAP {
                    if let Some(oldest) = view.backup.image_lru.first().cloned() {
                        view.backup.image_lru.remove(0);
                        if let Some(Some(old_img)) = view.backup.image_cache.remove(&oldest) {
                            media_cache::queue_drop_image(old_img);
                        }
                    }
                }
                view.backup.image_lru.push(key.clone());
                view.backup.image_cache.insert(key, decoded);
                cx.notify();
            });
        })
        .detach();
        None
    }

    fn export_viewer_media(
        &mut self,
        rel_path: String,
        suggested_name: String,
        cx: &mut Context<crate::ui::storage_modal::StorageModalView>,
    ) {
        let (lang, arc_opt, dl_dir) = {
            let s = self.store.read(cx);
            (
                s.lang(),
                s.backup_viewer.as_ref().map(|v| v.archive.clone()),
                window_state::effective_download_dir(),
            )
        };
        let Some(arc) = arc_opt else { return };
        let store = self.store.clone();
        let title = t(lang, "Lưu tệp từ bản sao lưu", "Save file from backup").to_string();
        cx.spawn(async move |_, cx: &mut AsyncApp| {
            let res = spawn_bg(async move {
                let Some(dest) =
                    crate::app::save_file_dialog_native(&title, &dl_dir, &suggested_name).await
                else {
                    return Ok(false);
                };
                tokio::task::spawn_blocking(move || {
                    let g = arc.lock().map_err(|_| "Archive đang bận".to_string())?;
                    g.export_media_file(&rel_path, &dest)?;
                    Ok::<bool, String>(true)
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()))
            })
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
            let _ = cx.update(|cx| {
                store.update(cx, |s, cx| match res {
                    Ok(true) => s.show_toast(
                        t(s.lang(), "Đã giải mã và lưu tệp thành công", "File decrypted and saved"),
                        false,
                        cx,
                    ),
                    Ok(false) => {}
                    Err(e) => s.show_toast(e, true, cx),
                });
            });
        })
        .detach();
    }

    fn export_viewer_sqlite(&mut self, cx: &mut Context<crate::ui::storage_modal::StorageModalView>) {
        let (lang, arc_opt, dl_dir, uid) = {
            let s = self.store.read(cx);
            let Some(v) = s.backup_viewer.as_ref() else {
                return;
            };
            (
                s.lang(),
                Some(v.archive.clone()),
                window_state::effective_download_dir(),
                v.manifest.uid.clone(),
            )
        };
        let Some(arc) = arc_opt else { return };
        let store = self.store.clone();
        let title = t(lang, "Xuất CSDL SQLite đã giải mã", "Export decrypted SQLite DB").to_string();
        let suggested = format!("zalo_backup_{uid}.sqlite");
        cx.spawn(async move |_, cx: &mut AsyncApp| {
            let res = spawn_bg(async move {
                let Some(dest) =
                    crate::app::save_file_dialog_native(&title, &dl_dir, &suggested).await
                else {
                    return Ok(false);
                };
                tokio::task::spawn_blocking(move || {
                    let g = arc.lock().map_err(|_| "Archive đang bận".to_string())?;
                    g.decrypt_sqlite_to(&dest)?;
                    Ok::<bool, String>(true)
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()))
            })
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
            let _ = cx.update(|cx| {
                store.update(cx, |s, cx| match res {
                    Ok(true) => s.show_toast(
                        t(s.lang(), "Đã xuất SQLite đã giải mã", "Decrypted SQLite exported"),
                        false,
                        cx,
                    ),
                    Ok(false) => {}
                    Err(e) => s.show_toast(e, true, cx),
                });
            });
        })
        .detach();
    }

    pub fn render_backup_tab(
        &mut self,
        selected_threads: &HashSet<String>,
        lang: Lang,
        pal: Palette,
        cx: &mut Context<crate::ui::storage_modal::StorageModalView>,
    ) -> AnyElement {
        let (
            logged_in,
            settings,
            job,
            has_sched_key,
            missing_cnt,
        ) = {
            let s = self.store.read(cx);
            (
                s.logged_in,
                s.shell_settings.clone(),
                s.backup_job.clone(),
                s.backup_has_scheduled_key,
                s.backup_missing_media_count,
            )
        };
        let eff_dir = backup_actions::effective_backup_dir(&settings);
        let eff_dir_str = eff_dir.to_string_lossy().into_owned();
        let include_files = settings.backup_include_files;
        let prefetch = settings.backup_prefetch_missing_media;
        let daily_enabled = settings.backup_daily_enabled;
        let keep_last = settings.backup_keep_last.clamp(1, 90);
        let sel_count = selected_threads.len();

        let accent_bg = hexa(0x0ea5e9, if pal.is_dark { 0.16 } else { 0.09 });
        let accent_bd = hexa(0x0ea5e9, 0.34);
        let accent_fg = if pal.is_dark { hex(0x38bdf8) } else { hex(0x0284c7) };

        let store_t1 = self.store.clone();
        let store_t2 = self.store.clone();
        let store_t3 = self.store.clone();

        // Card 1: Thư mục & Tuỳ chọn gói Backup Độc lập
        let dir_card = div()
            .w_full()
            .p(px(12.0))
            .rounded(px(12.0))
            .bg(pal.surface2)
            .border_1()
            .border_color(pal.border)
            .flex()
            .flex_col()
            .gap(px(9.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.0))
                            .child(icon(IconKind::Shield, 14.0, pal.green))
                            .child(
                                div()
                                    .text_size(ui_px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(pal.text)
                                    .child(t(
                                        lang,
                                        "Gói Backup Mã hoá Độc lập (Argon2id + AES-256-GCM)",
                                        "Standalone Encrypted Backup (Argon2id + AES-256-GCM)",
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("bk-pick-dir")
                                    .px(px(9.0))
                                    .py(px(4.5))
                                    .rounded(px(7.0))
                                    .bg(pal.surface)
                                    .border_1()
                                    .border_color(pal.border)
                                    .text_size(ui_px(11.0))
                                    .text_color(pal.text)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(pal.surface3))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.backup.pick_backup_root_folder(cx);
                                    }))
                                    .child(t(lang, "Chọn thư mục…", "Choose folder…")),
                            )
                            .child({
                                let open_d = eff_dir_str.clone();
                                div()
                                    .id("bk-open-dir")
                                    .size(px(26.0))
                                    .rounded(px(7.0))
                                    .bg(pal.surface)
                                    .border_1()
                                    .border_color(pal.border)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(pal.surface3))
                                    .tooltip(move |w, cx| {
                                        Tooltip::new(t(lang, "Mở thư mục backup", "Open backup folder"))
                                            .build(w, cx)
                                    })
                                    .on_click(move |_, _, cx| {
                                        cx.stop_propagation();
                                        let _ = std::fs::create_dir_all(&open_d);
                                        crate::app::open_local(&open_d);
                                    })
                                    .child(icon(IconKind::Folder, 12.5, pal.muted))
                            }),
                    ),
            )
            .child(
                div()
                    .text_size(ui_px(11.0))
                    .text_color(pal.muted)
                    .truncate()
                    .child(format!(
                        "{}: {eff_dir_str}",
                        t(lang, "Thư mục lưu", "Destination")
                    )),
            )
            .child(
                div()
                    .id("bk-opt-files")
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        let next = window_state::update_settings(&json!({
                            "backup_include_files": !include_files
                        }));
                        store_t1.update(cx, |s, cx| {
                            s.shell_settings = next;
                            cx.notify();
                        });
                    })
                    .child(checkbox_small(include_files, pal))
                    .child(
                        div()
                            .text_size(ui_px(11.5))
                            .text_color(pal.text2)
                            .child(t(
                                lang,
                                "Sao lưu thêm tệp đính kèm khác (PDF, DOCX, ZIP… đã tải về)",
                                "Include downloaded non-media files (PDF, DOCX, ZIP…)",
                            )),
                    ),
            )
            .child(
                div()
                    .id("bk-opt-prefetch")
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        let next = window_state::update_settings(&json!({
                            "backup_prefetch_missing_media": !prefetch
                        }));
                        store_t2.update(cx, |s, cx| {
                            s.shell_settings = next;
                            cx.notify();
                        });
                    })
                    .child(checkbox_small(prefetch, pal))
                    .child(
                        div()
                            .text_size(ui_px(11.5))
                            .text_color(pal.text2)
                            .child(if missing_cnt > 0 {
                                if lang.is_en() {
                                    format!("Prefetch missing photos/videos from Zalo ({missing_cnt} pending)")
                                } else {
                                    format!("Tải bổ sung ảnh/video còn thiếu từ CDN Zalo ({missing_cnt} mục có thể tải)")
                                }
                            } else {
                                t(
                                    lang,
                                    "Tải bổ sung ảnh/video còn thiếu từ CDN Zalo trước khi đóng gói",
                                    "Prefetch missing photos/videos from Zalo before archiving",
                                )
                                .to_string()
                            }),
                    ),
            );

        // Card 2: Sao lưu thủ công
        let pct = if job.total_items > 0 {
            ((job.done_items as f32 / job.total_items as f32) * 100.0).clamp(4.0, 100.0)
        } else if job.running {
            22.0
        } else {
            0.0
        };

        let mut manual_card = div()
            .w_full()
            .p(px(12.0))
            .rounded(px(12.0))
            .bg(pal.surface2)
            .border_1()
            .border_color(pal.border)
            .flex()
            .flex_col()
            .gap(px(9.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.0))
                            .child(icon(IconKind::Lock, 14.0, accent_fg))
                            .child(
                                div()
                                    .text_size(ui_px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(pal.text)
                                    .child(t(lang, "Sao lưu thủ công ngay", "Manual Encrypted Backup")),
                            ),
                    )
                    .when(!logged_in, |el| {
                        el.child(
                            div()
                                .text_size(ui_px(11.0))
                                .text_color(pal.danger)
                                .child(t(lang, "Cần đăng nhập", "Sign in required")),
                        )
                    }),
            );

        if sel_count > 0 {
            let only_sel = self.backup_only_selected;
            manual_card = manual_card.child(
                div()
                    .id("bk-only-selected")
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.backup.backup_only_selected = !this.backup.backup_only_selected;
                        cx.notify();
                    }))
                    .child(checkbox_small(only_sel, pal))
                    .child(
                        div()
                            .text_size(ui_px(11.5))
                            .text_color(pal.text2)
                            .child(if lang.is_en() {
                                format!("Only backup {sel_count} conversations checked in Storage tab")
                            } else {
                                format!("Chỉ sao lưu {sel_count} hội thoại đang tích ở tab Dung lượng")
                            }),
                    ),
            );
        }

        if has_sched_key {
            let use_saved = self.use_saved_key_for_manual;
            manual_card = manual_card.child(
                div()
                    .id("bk-use-saved-key")
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.backup.use_saved_key_for_manual = !this.backup.use_saved_key_for_manual;
                        cx.notify();
                    }))
                    .child(checkbox_small(use_saved, pal))
                    .child(
                        div()
                            .text_size(ui_px(11.5))
                            .text_color(pal.text2)
                            .child(t(
                                lang,
                                "Dùng lại mật khẩu lịch đã lưu trong OS Keyring (không cần gõ lại)",
                                "Reuse scheduled passphrase stored in OS Keyring",
                            )),
                    ),
            );
        }

        let disable_pass_input = has_sched_key && self.use_saved_key_for_manual;
        if !disable_pass_input {
            manual_card = manual_card.child(
                div()
                    .w_full()
                    .px(px(8.0))
                    .py(px(3.0))
                    .rounded(px(8.0))
                    .bg(pal.surface)
                    .border_1()
                    .border_color(pal.border)
                    .child(Input::new(&self.manual_pass_input).cleanable(true)),
            );
        }

        if job.running {
            manual_card = manual_card.child(
                div()
                    .w_full()
                    .p(px(9.0))
                    .rounded(px(8.0))
                    .bg(pal.surface)
                    .border_1()
                    .border_color(accent_bd)
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(ui_px(11.5))
                            .text_color(pal.text)
                            .child(job.phase.clone())
                            .child(format!(
                                "{}/{} ({})",
                                job.done_items,
                                job.total_items.max(1),
                                fmt_size(job.done_bytes as i64)
                            )),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(6.0))
                            .rounded_full()
                            .bg(pal.surface3)
                            .overflow_hidden()
                            .child(div().h_full().w(gpui::relative(pct / 100.0)).bg(accent_fg)),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .child(
                                div()
                                    .id("bk-cancel")
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded(px(7.0))
                                    .bg(pal.surface2)
                                    .border_1()
                                    .border_color(pal.border)
                                    .text_size(ui_px(11.0))
                                    .text_color(pal.danger)
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        let store = this.store.clone();
                                        cx.defer(move |cx| backup_actions::cancel_running_backup(store, cx));
                                    }))
                                    .child(t(lang, "Dừng sao lưu", "Cancel")),
                            ),
                    ),
            );
        } else {
            let can_start = logged_in;
            manual_card = manual_card.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_1()
                            .text_size(ui_px(11.0))
                            .text_color(pal.muted)
                            .child(t(
                                lang,
                                "Gói backup tách khỏi Keyring máy hiện tại — nhớ giữ kỹ mật khẩu để mở lại trên máy mới.",
                                "Portable package — keep your passphrase safe to decrypt on any machine.",
                            )),
                    )
                    .child(
                        div()
                            .id("bk-start-manual")
                            .px(px(12.0))
                            .py(px(6.5))
                            .rounded(px(8.0))
                            .bg(if can_start { pal.accent } else { pal.surface3 })
                            .text_size(ui_px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if can_start { pal.accent_ink } else { pal.faint })
                            .when(can_start, |el| {
                                el.cursor_pointer()
                                    .hover(|s| s.opacity(0.9))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        cx.stop_propagation();
                                        let sel = this.selected_threads.clone();
                                        this.backup.trigger_manual_backup(&sel, window, cx);
                                    }))
                            })
                            .child(t(lang, "Sao lưu ngay", "Backup Now")),
                    ),
            );
        }

        if let Some(ref rep_dir) = job.last_report_dir {
            let open_rep = rep_dir.clone();
            let view_rep = rep_dir.clone();
            let store_tab = self.store.clone();
            manual_card = manual_card.child(
                div()
                    .w_full()
                    .p(px(9.0))
                    .rounded(px(8.0))
                    .bg(hexa(0x22c55e, if pal.is_dark { 0.14 } else { 0.08 }))
                    .border_1()
                    .border_color(hexa(0x22c55e, 0.35))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(ui_px(11.5))
                            .text_color(pal.text)
                            .truncate()
                            .child(job.last_report_summary.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("bk-open-rep")
                                    .px(px(8.0))
                                    .py(px(4.0))
                                    .rounded(px(6.0))
                                    .bg(pal.surface)
                                    .border_1()
                                    .border_color(pal.border)
                                    .text_size(ui_px(11.0))
                                    .text_color(pal.text)
                                    .cursor_pointer()
                                    .on_click(move |_, _, cx| {
                                        cx.stop_propagation();
                                        crate::app::open_local(&open_rep);
                                    })
                                    .child(t(lang, "Mở thư mục", "Open folder")),
                            )
                            .child(
                                div()
                                    .id("bk-view-rep")
                                    .px(px(8.0))
                                    .py(px(4.0))
                                    .rounded(px(6.0))
                                    .bg(accent_bg)
                                    .border_1()
                                    .border_color(accent_bd)
                                    .text_size(ui_px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(accent_fg)
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.backup.set_viewer_dir(view_rep.clone(), window, cx);
                                        store_tab.update(cx, |s, cx| {
                                            s.storage_modal_tab = 2;
                                            cx.notify();
                                        });
                                    }))
                                    .child(t(lang, "Xem lại ngay", "Open Viewer")),
                            ),
                    ),
            );
        }

        // Card 3: Lịch sao lưu tự động hằng ngày
        let sched_card = div()
            .w_full()
            .p(px(12.0))
            .rounded(px(12.0))
            .bg(pal.surface2)
            .border_1()
            .border_color(pal.border)
            .flex()
            .flex_col()
            .gap(px(9.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.0))
                            .child(icon(IconKind::Clock, 14.0, accent_fg))
                            .child(
                                div()
                                    .text_size(ui_px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(pal.text)
                                    .child(t(lang, "Lịch sao lưu tự động hằng ngày", "Daily Automatic Backup")),
                            ),
                    )
                    .child(
                        div()
                            .id("bk-daily-toggle")
                            .px(px(10.0))
                            .py(px(4.0))
                            .rounded_full()
                            .bg(if daily_enabled {
                                hexa(0x22c55e, if pal.is_dark { 0.22 } else { 0.14 })
                            } else {
                                pal.surface
                            })
                            .border_1()
                            .border_color(if daily_enabled { pal.green } else { pal.border })
                            .text_size(ui_px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if daily_enabled { pal.green } else { pal.muted })
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.backup.save_schedule_config(!daily_enabled, keep_last, cx);
                            }))
                            .child(if daily_enabled {
                                t(lang, "Đang bật", "Enabled")
                            } else {
                                t(lang, "Đang tắt", "Disabled")
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(ui_px(11.5))
                                    .text_color(pal.text2)
                                    .child(t(lang, "Giờ chạy (24h):", "Run at (24h):")),
                            )
                            .child(
                                div()
                                    .w(px(76.0))
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(7.0))
                                    .bg(pal.surface)
                                    .border_1()
                                    .border_color(pal.border)
                                    .child(Input::new(&self.daily_time_input)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(ui_px(11.5))
                                    .text_color(pal.text2)
                                    .child(t(lang, "Giữ bản ngày gần nhất:", "Keep daily copies:")),
                            )
                            .child(
                                div()
                                    .id("bk-keep-minus")
                                    .size(px(24.0))
                                    .rounded(px(6.0))
                                    .bg(pal.surface)
                                    .border_1()
                                    .border_color(pal.border)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.backup.save_schedule_config(
                                            daily_enabled,
                                            keep_last.saturating_sub(1).max(1),
                                            cx,
                                        );
                                    }))
                                    .child(icon(IconKind::Minus, 11.0, pal.text)),
                            )
                            .child(
                                div()
                                    .min_w(px(26.0))
                                    .text_center()
                                    .text_size(ui_px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(pal.text)
                                    .child(format!("{keep_last}")),
                            )
                            .child(
                                div()
                                    .id("bk-keep-plus")
                                    .size(px(24.0))
                                    .rounded(px(6.0))
                                    .bg(pal.surface)
                                    .border_1()
                                    .border_color(pal.border)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.backup.save_schedule_config(
                                            daily_enabled,
                                            (keep_last + 1).min(90),
                                            cx,
                                        );
                                    }))
                                    .child(icon(IconKind::Plus, 11.0, pal.text)),
                            ),
                    )
                    .child(
                        div()
                            .id("bk-save-sched")
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded(px(7.0))
                            .bg(accent_bg)
                            .border_1()
                            .border_color(accent_bd)
                            .text_size(ui_px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(accent_fg)
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.backup.save_schedule_config(daily_enabled, keep_last, cx);
                            }))
                            .child(t(lang, "Áp dụng giờ", "Apply time")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_1()
                            .px(px(8.0))
                            .py(px(2.0))
                            .rounded(px(8.0))
                            .bg(pal.surface)
                            .border_1()
                            .border_color(pal.border)
                            .child(Input::new(&self.daily_pass_input).cleanable(true)),
                    )
                    .child(
                        div()
                            .id("bk-save-key")
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(8.0))
                            .bg(pal.surface)
                            .border_1()
                            .border_color(pal.border)
                            .text_size(ui_px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(pal.text)
                            .cursor_pointer()
                            .hover(move |s| s.bg(pal.surface3))
                            .on_click(cx.listener(|this, _, window, cx| {
                                cx.stop_propagation();
                                this.backup.save_daily_passphrase(window, cx);
                            }))
                            .child(t(lang, "Lưu mật khẩu lịch", "Save schedule key")),
                    )
                    .when(has_sched_key, |el| {
                        el.child(
                            div()
                                .id("bk-clear-key")
                                .px(px(8.0))
                                .py(px(6.0))
                                .rounded(px(8.0))
                                .bg(pal.surface)
                                .border_1()
                                .border_color(pal.border)
                                .text_size(ui_px(11.0))
                                .text_color(pal.danger)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.backup.clear_daily_passphrase(cx);
                                }))
                                .child(t(lang, "Xoá khoá", "Clear key")),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .text_size(ui_px(11.0))
                    .child(
                        div()
                            .text_color(if has_sched_key { pal.green } else { pal.muted })
                            .child(if has_sched_key {
                                t(
                                    lang,
                                    "✓ Đã bọc & lưu mật khẩu lịch trong OS Keyring (xoay vòng chỉ xoá bản _daily cũ, luôn giữ bản _manual).",
                                    "✓ Passphrase securely wrapped in OS Keyring (_manual backups are never rotated).",
                                )
                            } else {
                                t(
                                    lang,
                                    "Cần lưu mật khẩu lịch vào OS Keyring để chạy tự động (bản _manual không bị xoá khi xoay vòng).",
                                    "Store a scheduled passphrase in OS Keyring so daily backups can run unattended.",
                                )
                            }),
                    ),
            )
            .when(!settings.backup_last_status.is_empty(), |el| {
                let d_txt = if settings.backup_last_run_date.is_empty() {
                    settings.backup_last_status.clone()
                } else {
                    format!(
                        "{} · {}",
                        settings.backup_last_run_date, settings.backup_last_status
                    )
                };
                el.child(
                    div()
                        .text_size(ui_px(11.0))
                        .text_color(pal.text2)
                        .child(format!(
                            "{}: {d_txt}",
                            t(lang, "Lần gần nhất", "Last backup")
                        )),
                )
            });

        let _ = store_t3;

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(dir_card)
            .child(manual_card)
            .child(sched_card)
            .into_any_element()
    }

    pub fn render_viewer_tab(
        &mut self,
        lang: Lang,
        pal: Palette,
        cx: &mut Context<crate::ui::storage_modal::StorageModalView>,
    ) -> AnyElement {
        self.ensure_viewer_cache_matches(cx);
        let (viewer_opt, loading, err, has_sched_key) = {
            let s = self.store.read(cx);
            (
                s.backup_viewer.clone(),
                s.backup_viewer_loading,
                s.backup_viewer_err.clone(),
                s.backup_has_scheduled_key,
            )
        };

        let accent_bg = hexa(0x0ea5e9, if pal.is_dark { 0.16 } else { 0.09 });
        let accent_bd = hexa(0x0ea5e9, 0.34);
        let accent_fg = if pal.is_dark { hex(0x38bdf8) } else { hex(0x0284c7) };

        let Some(viewer) = viewer_opt else {
            let mut card = div()
                .w_full()
                .p(px(14.0))
                .rounded(px(12.0))
                .bg(pal.surface2)
                .border_1()
                .border_color(pal.border)
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .child(icon(IconKind::Unlock, 15.0, accent_fg))
                        .child(
                            div()
                                .text_size(ui_px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(pal.text)
                                .child(t(
                                    lang,
                                    "Mở khoá gói Backup Mã hoá Độc lập (Chế độ chỉ đọc Offline)",
                                    "Unlock Standalone Encrypted Backup (Offline Read-Only Viewer)",
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex_1()
                                .px(px(8.0))
                                .py(px(2.0))
                                .rounded(px(8.0))
                                .bg(pal.surface)
                                .border_1()
                                .border_color(pal.border)
                                .child(Input::new(&self.viewer_dir_input).cleanable(true)),
                        )
                        .child(
                            div()
                                .id("bk-vw-pick")
                                .px(px(10.0))
                                .py(px(6.5))
                                .rounded(px(8.0))
                                .bg(pal.surface)
                                .border_1()
                                .border_color(pal.border)
                                .text_size(ui_px(11.5))
                                .text_color(pal.text)
                                .cursor_pointer()
                                .hover(move |s| s.bg(pal.surface3))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.backup.pick_viewer_package_folder(cx);
                                }))
                                .child(t(lang, "Chọn gói…", "Browse…")),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex_1()
                                .px(px(8.0))
                                .py(px(2.0))
                                .rounded(px(8.0))
                                .bg(pal.surface)
                                .border_1()
                                .border_color(pal.border)
                                .child(Input::new(&self.viewer_pass_input).cleanable(true)),
                        )
                        .child(
                            div()
                                .id("bk-vw-unlock")
                                .px(px(12.0))
                                .py(px(6.5))
                                .rounded(px(8.0))
                                .bg(pal.accent)
                                .text_size(ui_px(12.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(pal.accent_ink)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    if !this.store.read(cx).backup_viewer_loading {
                                        this.backup.trigger_open_viewer(cx);
                                    }
                                }))
                                .child(if loading {
                                    t(lang, "Đang giải mã…", "Unlocking…")
                                } else {
                                    t(lang, "Mở xem Offline", "Unlock Viewer")
                                }),
                        )
                        .when(has_sched_key, |el| {
                            el.child(
                                div()
                                    .id("bk-vw-unlock-saved")
                                    .px(px(10.0))
                                    .py(px(6.5))
                                    .rounded(px(8.0))
                                    .bg(accent_bg)
                                    .border_1()
                                    .border_color(accent_bd)
                                    .text_size(ui_px(11.5))
                                    .text_color(accent_fg)
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.backup.trigger_open_viewer_with_saved_key(cx);
                                    }))
                                    .child(t(lang, "Dùng khoá lịch", "Use saved key")),
                            )
                        }),
                );

            if !err.is_empty() {
                card = card.child(
                    div()
                        .p(px(9.0))
                        .rounded(px(8.0))
                        .bg(hexa(0xf05d67, 0.14))
                        .border_1()
                        .border_color(hexa(0xf05d67, 0.35))
                        .text_size(ui_px(11.5))
                        .text_color(pal.danger)
                        .child(err),
                );
            }

            card = card.child(
                div()
                    .text_size(ui_px(11.0))
                    .text_color(pal.muted)
                    .child(t(
                        lang,
                        "Mẹo: Bạn cũng có thể xem hoặc xuất dữ liệu bằng công cụ dòng lệnh độc lập `zalo-rust-backup-tool`.",
                        "Tip: You can also inspect or export archives offline with the standalone `zalo-rust-backup-tool` CLI.",
                    )),
            );

            return card.into_any_element();
        };

        // Đã giải mã và mở gói: hiển thị Viewer 2 cột (danh sách hội thoại + timeline + ảnh)
        let mut conv_col = div()
            .id("bk-vw-convs")
            .w(px(230.0))
            .h_full()
            .overflow_y_scroll()
            .bg(pal.surface2)
            .border_r_1()
            .border_color(pal.border)
            .p(px(6.0))
            .flex()
            .flex_col()
            .gap(px(4.0));

        for conv in &viewer.convs {
            let tid = conv.id.clone();
            let active = viewer.selected_thread_id.as_deref() == Some(tid.as_str());
            let title_str = if conv.name.trim().is_empty() {
                tid.clone()
            } else {
                conv.name.clone()
            };
            conv_col = conv_col.child(
                div()
                    .id(ElementId::Name(SharedString::from(format!("bk-c-{tid}"))))
                    .w_full()
                    .px(px(8.0))
                    .py(px(7.0))
                    .rounded(px(8.0))
                    .bg(if active { pal.accent_soft } else { gpui::transparent_black() })
                    .cursor_pointer()
                    .hover(move |s| if active { s } else { s.bg(pal.surface3) })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        let q = this.backup.viewer_search_input.read(cx).text().to_string();
                        let st = this.store.clone();
                        let t_id = tid.clone();
                        cx.defer(move |cx| backup_actions::viewer_query_thread(st, t_id, q, cx));
                    }))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .text_size(ui_px(12.0))
                                    .font_weight(if active {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .text_color(pal.text)
                                    .truncate()
                                    .child(title_str),
                            )
                            .child(
                                div()
                                    .text_size(ui_px(10.0))
                                    .text_color(pal.muted)
                                    .child(format!("{}", conv.msg_count)),
                            ),
                    )
                    .when(!conv.last_text.trim().is_empty(), |el| {
                        el.child(
                            div()
                                .text_size(ui_px(10.5))
                                .text_color(pal.muted)
                                .truncate()
                                .child(conv.last_text.clone()),
                        )
                    }),
            );
        }

        let mut msg_col = div()
            .id("bk-vw-msgs")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .p(px(10.0))
            .flex()
            .flex_col()
            .gap(px(8.0));

        if viewer.has_more {
            msg_col = msg_col.child(
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .id("bk-vw-more")
                            .px(px(10.0))
                            .py(px(4.5))
                            .rounded(px(7.0))
                            .bg(pal.surface2)
                            .border_1()
                            .border_color(pal.border)
                            .text_size(ui_px(11.0))
                            .text_color(pal.text2)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                let st = this.store.clone();
                                cx.defer(move |cx| backup_actions::viewer_load_more(st, cx));
                            }))
                            .child(t(lang, "Tải tin cũ hơn", "Load older messages")),
                    ),
            );
        }

        if viewer.msgs.is_empty() {
            msg_col = msg_col.child(
                div()
                    .py(px(30.0))
                    .text_center()
                    .text_size(ui_px(12.0))
                    .text_color(pal.muted)
                    .child(if viewer.loading_msgs {
                        t(lang, "Đang tải tin nhắn…", "Loading messages…")
                    } else {
                        t(lang, "Không có tin nhắn khớp điều kiện.", "No matching messages.")
                    }),
            );
        } else {
            for msg in &viewer.msgs {
                let is_out = msg.direction == "out" || msg.direction == "me";
                let ts_label = fmt_time(msg.ts);
                let media_entry = if !msg.msg_id.is_empty() {
                    viewer
                        .media_by_msg
                        .get(&format!("{}::{}", msg.thread_id, msg.msg_id))
                        .cloned()
                } else {
                    None
                };

                let mut bubble = div()
                    .max_w(px(430.0))
                    .px(px(10.0))
                    .py(px(7.0))
                    .rounded(px(10.0))
                    .bg(if is_out { pal.accent_soft } else { pal.surface2 })
                    .border_1()
                    .border_color(if is_out { accent_bd } else { pal.border })
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(ui_px(10.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(pal.text2)
                                    .child(if msg.sender.trim().is_empty() {
                                        if is_out { "Tôi".to_string() } else { "Khách".to_string() }
                                    } else {
                                        msg.sender.clone()
                                    }),
                            )
                            .child(div().text_size(ui_px(10.0)).text_color(pal.muted).child(ts_label)),
                    );

                if !msg.text.trim().is_empty() {
                    bubble = bubble.child(
                        div()
                            .text_size(ui_px(12.5))
                            .text_color(pal.text)
                            .child(msg.text.clone()),
                    );
                } else if media_entry.is_none() && !msg.msg_type.is_empty() {
                    bubble = bubble.child(
                        div()
                            .text_size(ui_px(11.5))
                            .text_color(pal.muted)
                            .child(format!("[{}]", msg.msg_type)),
                    );
                }

                if let Some(entry) = media_entry {
                    let is_img = entry.kind == "photo" || entry.kind == "thumb";
                    let rel = entry.rel_path.clone();
                    let fname = entry.file_name.clone();
                    if is_img {
                        if let Some(thumb) = self.ensure_viewer_image(&rel, 360, cx) {
                            let rel_zoom = rel.clone();
                            let name_zoom = fname.clone();
                            let zoom_img = thumb.clone();
                            bubble = bubble.child(
                                div()
                                    .id(ElementId::Name(SharedString::from(format!("bk-img-{}", msg.id))))
                                    .max_w(px(260.0))
                                    .max_h(px(190.0))
                                    .rounded(px(8.0))
                                    .overflow_hidden()
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        let full = this.backup.ensure_viewer_image(&rel_zoom, 0, cx);
                                        this.backup.preview_image = Some((
                                            name_zoom.clone(),
                                            full.unwrap_or_else(|| zoom_img.clone()),
                                        ));
                                        cx.notify();
                                    }))
                                    .child(
                                        img(ImageSource::Render(thumb))
                                            .max_w(px(260.0))
                                            .max_h(px(190.0))
                                            .object_fit(ObjectFit::Contain),
                                    ),
                            );
                        } else {
                            bubble = bubble.child(
                                div()
                                    .px(px(8.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .bg(pal.surface)
                                    .text_size(ui_px(11.0))
                                    .text_color(pal.muted)
                                    .child(format!("🖼 {fname}…")),
                            );
                        }
                    }

                    let rel_save = rel.clone();
                    let fname_save = fname.clone();
                    bubble = bubble.child(
                        div()
                            .id(ElementId::Name(SharedString::from(format!("bk-save-{}", msg.id))))
                            .px(px(8.0))
                            .py(px(3.5))
                            .rounded(px(6.0))
                            .bg(pal.surface)
                            .border_1()
                            .border_color(pal.border)
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .text_size(ui_px(11.0))
                            .text_color(accent_fg)
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.backup.export_viewer_media(
                                    rel_save.clone(),
                                    fname_save.clone(),
                                    cx,
                                );
                            }))
                            .child(icon(IconKind::Download, 11.5, accent_fg))
                            .child(format!("Lưu {fname} ({})", fmt_size(entry.size_bytes as i64))),
                    );
                }

                msg_col = msg_col.child(
                    div()
                        .w_full()
                        .flex()
                        .when(is_out, |el| el.justify_end())
                        .child(bubble),
                );
            }
        }

        let mut root = div()
            .w_full()
            .h(px(480.0))
            .rounded(px(12.0))
            .bg(pal.surface)
            .border_1()
            .border_color(pal.border)
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(
                div()
                    .w_full()
                    .px(px(10.0))
                    .py(px(7.0))
                    .bg(pal.surface2)
                    .border_b_1()
                    .border_color(pal.border)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(ui_px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(pal.text)
                            .truncate()
                            .child(format!(
                                "{} · {} · {} tin · {} media",
                                viewer.manifest.account_name,
                                viewer.manifest.created_at,
                                viewer.manifest.msg_count,
                                viewer.manifest.media_count
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("bk-vw-export-db")
                                    .px(px(8.0))
                                    .py(px(4.0))
                                    .rounded(px(6.0))
                                    .bg(pal.surface)
                                    .border_1()
                                    .border_color(pal.border)
                                    .text_size(ui_px(11.0))
                                    .text_color(pal.text2)
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.backup.export_viewer_sqlite(cx);
                                    }))
                                    .child(t(lang, "Xuất SQLite…", "Export SQLite…")),
                            )
                            .child(
                                div()
                                    .id("bk-vw-close-arc")
                                    .px(px(8.0))
                                    .py(px(4.0))
                                    .rounded(px(6.0))
                                    .bg(pal.surface)
                                    .border_1()
                                    .border_color(pal.border)
                                    .text_size(ui_px(11.0))
                                    .text_color(pal.danger)
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.backup.clear_viewer_image_cache();
                                        let st = this.store.clone();
                                        cx.defer(move |cx| backup_actions::close_backup_viewer(st, cx));
                                    }))
                                    .child(t(lang, "Đóng gói", "Close")),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .child(conv_col)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .h_full()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .w_full()
                                    .px(px(8.0))
                                    .py(px(6.0))
                                    .border_b_1()
                                    .border_color(pal.border)
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .flex_1()
                                            .px(px(7.0))
                                            .py(px(1.5))
                                            .rounded(px(7.0))
                                            .bg(pal.surface2)
                                            .border_1()
                                            .border_color(pal.border)
                                            .child(Input::new(&self.viewer_search_input).cleanable(true)),
                                    )
                                    .child(
                                        div()
                                            .id("bk-vw-search-btn")
                                            .px(px(9.0))
                                            .py(px(5.0))
                                            .rounded(px(7.0))
                                            .bg(accent_bg)
                                            .border_1()
                                            .border_color(accent_bd)
                                            .text_size(ui_px(11.0))
                                            .text_color(accent_fg)
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.backup.run_viewer_search(cx);
                                            }))
                                            .child(t(lang, "Tìm", "Search")),
                                    ),
                            )
                            .child(msg_col),
                    ),
            );

        if let Some((title, full_img)) = self.preview_image.clone() {
            let preview_card = div()
                .max_w(px(680.0))
                .max_h(px(540.0))
                .p(px(10.0))
                .rounded(px(12.0))
                .bg(pal.surface)
                .border_1()
                .border_color(pal.border_strong)
                .shadow_lg()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_size(ui_px(12.0)).text_color(pal.text).child(title))
                        .child(
                            div()
                                .id("bk-vw-close-prev")
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded(px(6.0))
                                .bg(pal.surface2)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.backup.preview_image = None;
                                    cx.notify();
                                }))
                                .child(icon(IconKind::Close, 13.0, pal.text)),
                        ),
                )
                .child(
                    img(ImageSource::Render(full_img))
                        .max_w(px(650.0))
                        .max_h(px(470.0))
                        .object_fit(ObjectFit::Contain),
                );
            let view_close_prev = cx.entity().clone();
            root = root.child(modal_backdrop(
                "bk-vw-img-modal",
                pal,
                move |_, cx| {
                    view_close_prev.update(cx, |this, cx| {
                        this.backup.preview_image = None;
                        cx.notify();
                    });
                },
                preview_card,
            ));
        }

        root.into_any_element()
    }
}

fn checkbox_small(checked: bool, pal: Palette) -> AnyElement {
    div()
        .size(px(15.0))
        .rounded(px(4.0))
        .bg(if checked { pal.accent } else { gpui::transparent_black() })
        .border_1()
        .border_color(if checked { pal.accent } else { pal.border_strong })
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .when(checked, |el| el.child(icon(IconKind::Check, 10.5, pal.accent_ink)))
        .into_any_element()
}
