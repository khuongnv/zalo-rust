//! Giao diện Nhập ảnh/video/tệp rõ từ Zalo PC chính thống (`Zalo Received Files`)
//! tích hợp trong `StorageModalView` (Tab 3: Nhập từ Zalo PC).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    AnyElement, AsyncApp, Context, ElementId, Entity, FontWeight, MouseButton, SharedString,
    Subscription, Window, div, px,
};
use gpui_component::input::{Input, InputEvent, InputState};
use zalo_app::media_import::{
    ImportProgress, ImportReport, ImportZaloPcOptions, ZaloPcDetectInfo, ZaloPcScanSummary,
};

use crate::api;
use crate::app::{media_cache, spawn_bg, AppStore};
use crate::i18n::{Lang, t};
use crate::ui::icons::{IconKind, icon};
use crate::ui::storage_modal::{StorageModalView, checkbox_box, fmt_bytes_nonempty};
use crate::ui::theme::{Palette, hex, hexa, ui_px};

pub struct ZaloPcImportPanelState {
    store: Entity<AppStore>,
    source_input: Entity<InputState>,
    detected: Option<ZaloPcDetectInfo>,
    scanning: bool,
    scan_summary: Option<ZaloPcScanSummary>,
    scan_err: String,
    importing: bool,
    progress: ImportProgress,
    last_report: Option<ImportReport>,
    import_err: String,
    include_images: bool,
    include_videos: bool,
    include_files: bool,
    import_unmatched: bool,
    move_files: bool,
    cancel_flag: Option<Arc<AtomicBool>>,
    _subs: Vec<Subscription>,
}

impl ZaloPcImportPanelState {
    pub fn new(
        store: Entity<AppStore>,
        window: &mut Window,
        cx: &mut Context<StorageModalView>,
    ) -> Self {
        let lang = store.read(cx).lang();
        let source_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(t(
                lang,
                "Chọn thư mục Zalo Received Files hoặc thư mục chứa ảnh…",
                "Select Zalo Received Files or photo folder…",
            ))
        });
        let sub = cx.subscribe(&source_input, |this, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                this.zalopc_import.scan_summary = None;
                this.zalopc_import.scan_err.clear();
                cx.notify();
            }
        });
        Self {
            store,
            source_input,
            detected: None,
            scanning: false,
            scan_summary: None,
            scan_err: String::new(),
            importing: false,
            progress: ImportProgress::default(),
            last_report: None,
            import_err: String::new(),
            include_images: true,
            include_videos: true,
            include_files: false,
            import_unmatched: true,
            move_files: false,
            cancel_flag: None,
            _subs: vec![sub],
        }
    }

    pub fn sync_on_open(&mut self, window: &mut Window, cx: &mut Context<StorageModalView>) {
        if self.detected.is_some() {
            return;
        }
        let current_val = self.source_input.read(cx).value().trim().to_string();
        let inp = self.source_input.clone();
        let win_handle = window.window_handle();
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let info = spawn_bg(async move {
                tokio::task::spawn_blocking(api::detect_zalopc_sources)
                    .await
                    .unwrap_or_default()
            })
            .await
            .unwrap_or_default();

            let first_dir = info
                .suggested_dirs
                .first()
                .map(|p| p.to_string_lossy().to_string());
            let _ = this.update(cx, |view, cx| {
                view.zalopc_import.detected = Some(info);
                if current_val.is_empty() {
                    if let Some(dir_str) = first_dir {
                        let _ = win_handle.update(cx, |_, window, cx| {
                            inp.update(cx, |st, cx| st.set_value(dir_str, window, cx));
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn pick_folder(&mut self, window: &mut Window, cx: &mut Context<StorageModalView>) {
        let lang = self.store.read(cx).lang();
        let title = t(
            lang,
            "Chọn thư mục ảnh/tệp của Zalo PC",
            "Choose Zalo PC media folder",
        )
        .to_string();
        let inp = self.source_input.clone();
        let win_handle = window.window_handle();
        let start_dir = {
            let cur = self.source_input.read(cx).value().trim().to_string();
            let p = PathBuf::from(&cur);
            if p.is_dir() { Some(p) } else { None }
        };
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let mut dlg = rfd::AsyncFileDialog::new().set_title(title);
            if let Some(d) = start_dir {
                dlg = dlg.set_directory(d);
            }
            if let Some(folder) = dlg.pick_folder().await {
                let p_str = folder.path().to_string_lossy().to_string();
                let _ = this.update(cx, |view, cx| {
                    view.zalopc_import.scan_summary = None;
                    view.zalopc_import.scan_err.clear();
                    view.zalopc_import.last_report = None;
                    let _ = win_handle.update(cx, |_, window, cx| {
                        inp.update(cx, |st, cx| st.set_value(p_str, window, cx));
                    });
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn scan_now(&mut self, cx: &mut Context<StorageModalView>) {
        if self.scanning || self.importing {
            return;
        }
        let dir_str = self.source_input.read(cx).value().trim().to_string();
        let lang = self.store.read(cx).lang();
        if dir_str.is_empty() {
            self.scan_err = t(
                lang,
                "Hãy chọn hoặc nhập đường dẫn thư mục trước khi quét",
                "Please choose or enter a folder path first",
            )
            .to_string();
            cx.notify();
            return;
        }
        let dir = PathBuf::from(dir_str);
        self.scanning = true;
        self.scan_err.clear();
        self.scan_summary = None;
        self.last_report = None;
        self.import_err.clear();
        cx.notify();

        let start_gen = self.store.read(cx).session_gen;
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let res = spawn_bg(async move {
                tokio::task::spawn_blocking(move || api::scan_zalopc_folder(dir))
                    .await
                    .map_err(|e| e.to_string())?
            })
            .await;

            let _ = this.update(cx, |view, cx| {
                if view.store.read(cx).session_gen != start_gen {
                    return;
                }
                view.zalopc_import.scanning = false;
                match res {
                    Ok(Ok(sum)) => view.zalopc_import.scan_summary = Some(sum),
                    Ok(Err(e)) => view.zalopc_import.scan_err = e,
                    Err(e) => view.zalopc_import.scan_err = e.to_string(),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn start_import(&mut self, cx: &mut Context<StorageModalView>) {
        if self.importing || self.scanning {
            return;
        }
        let lang = self.store.read(cx).lang();
        let dir_str = self.source_input.read(cx).value().trim().to_string();
        if dir_str.is_empty() {
            self.import_err = t(
                lang,
                "Chưa chọn thư mục nguồn để nhập",
                "No source folder selected",
            )
            .to_string();
            cx.notify();
            return;
        }
        if !self.include_images && !self.include_videos && !self.include_files {
            self.import_err = t(
                lang,
                "Hãy chọn ít nhất 1 loại dữ liệu (Ảnh, Video hoặc Tệp)",
                "Select at least one type (Images, Videos or Files)",
            )
            .to_string();
            cx.notify();
            return;
        }

        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel_flag = Some(cancel.clone());
        self.importing = true;
        self.import_err.clear();
        self.last_report = None;
        self.progress = ImportProgress {
            phase: t(lang, "Đang chuẩn bị…", "Preparing…").to_string(),
            done_items: 0,
            total_items: 0,
            done_bytes: 0,
        };

        let start_gen = self.store.update(cx, |s, _| {
            if let Some(prev) = s.zalopc_import_cancel.replace(cancel.clone()) {
                prev.store(true, Ordering::Relaxed);
            }
            s.zalopc_import_running = true;
            s.session_gen
        });
        cx.notify();

        let opts = ImportZaloPcOptions {
            source_dir: PathBuf::from(dir_str),
            include_images: self.include_images,
            include_videos: self.include_videos,
            include_files: self.include_files,
            import_unmatched: self.import_unmatched,
            move_files: self.move_files,
            populate_thumb_cache: true,
        };

        let (prog_tx, mut prog_rx) = tokio::sync::mpsc::unbounded_channel::<ImportProgress>();
        let store = self.store.clone();
        let bg_handle = spawn_bg(async move {
            tokio::task::spawn_blocking(move || {
                api::import_zalopc_folder(opts, cancel, |p| {
                    let _ = prog_tx.send(p);
                })
            })
            .await
            .map_err(|e| e.to_string())?
        });

        // Task lắng nghe tiến độ không chặn UI.
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            while let Some(p) = prog_rx.recv().await {
                let cont = this
                    .update(cx, |view, cx| {
                        if view.store.read(cx).session_gen != start_gen {
                            return false;
                        }
                        view.zalopc_import.progress = p;
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !cont {
                    break;
                }
            }
        })
        .detach();

        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let res = bg_handle.await;
            cx.update(|cx| {
                store.update(cx, |s, cx| {
                    if s.session_gen == start_gen {
                        s.zalopc_import_running = false;
                        s.zalopc_import_cancel = None;
                        cx.notify();
                    }
                });
            });

            let _ = this.update(cx, |view, cx| {
                if view.store.read(cx).session_gen != start_gen {
                    return;
                }
                view.zalopc_import.importing = false;
                view.zalopc_import.cancel_flag = None;
                match res {
                    Ok(Ok(rep)) => {
                        let total_new = rep.imported_matched + rep.imported_unmatched;
                        if total_new > 0 {
                            media_cache::clear_failed_cache();
                            view.reload_summary(cx);
                        }
                        let msg = if rep.cancelled {
                            t(lang, "Đã huỷ quá trình nhập từ Zalo PC", "Cancelled Zalo PC import")
                                .to_string()
                        } else if lang.is_en() {
                            format!(
                                "Imported {} items ({} matched, {} archived), skipped {} duplicates",
                                total_new,
                                rep.imported_matched,
                                rep.imported_unmatched,
                                rep.skipped_duplicates
                            )
                        } else {
                            format!(
                                "Đã nhập {} mục ({} khớp hội thoại, {} lưu kho nhập), bỏ qua {} trùng lặp",
                                total_new,
                                rep.imported_matched,
                                rep.imported_unmatched,
                                rep.skipped_duplicates
                            )
                        };
                        view.zalopc_import.last_report = Some(rep);
                        view.store.update(cx, |s, cx| s.show_toast(msg, false, cx));
                    }
                    Ok(Err(e)) => {
                        view.zalopc_import.import_err = e.clone();
                        view.store.update(cx, |s, cx| s.show_toast(e, true, cx));
                    }
                    Err(e) => {
                        let msg = e.to_string();
                        view.zalopc_import.import_err = msg.clone();
                        view.store.update(cx, |s, cx| s.show_toast(msg, true, cx));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn cancel_import(&mut self, cx: &mut Context<StorageModalView>) {
        if let Some(ref c) = self.cancel_flag {
            c.store(true, Ordering::Relaxed);
        }
        if let Some(ref c) = self.store.read(cx).zalopc_import_cancel {
            c.store(true, Ordering::Relaxed);
        }
    }

    pub fn render_import_tab(
        &self,
        lang: Lang,
        pal: Palette,
        cx: &mut Context<StorageModalView>,
    ) -> AnyElement {
        let busy = self.scanning || self.importing;
        let has_encrypted_store = self
            .detected
            .as_ref()
            .is_some_and(|d| d.has_encrypted_zalopc_store);
        let suggested = self
            .detected
            .as_ref()
            .map(|d| d.suggested_dirs.clone())
            .unwrap_or_default();

        let v_pick = cx.entity().clone();
        let v_scan = cx.entity().clone();
        let v_import = cx.entity().clone();
        let v_cancel = cx.entity().clone();

        let info_banner = div()
            .w_full()
            .p(px(12.0))
            .rounded(px(12.0))
            .bg(hexa(0x0ea5e9, if pal.is_dark { 0.12 } else { 0.08 }))
            .border_1()
            .border_color(hexa(0x0ea5e9, 0.30))
            .flex()
            .flex_col()
            .gap(px(5.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(icon(IconKind::Info, 14.0, pal.accent))
                    .child(
                        div()
                            .text_size(ui_px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(pal.text)
                            .child(t(
                                lang,
                                "Phạm vi dữ liệu chuyển được từ Zalo PC",
                                "What can be migrated from official Zalo PC",
                            )),
                    ),
            )
            .child(
                div()
                    .text_size(ui_px(11.5))
                    .text_color(pal.text2)
                    .child(t(
                        lang,
                        "• Chuyển được ngay: Ảnh, video và tệp trong thư mục \"Zalo Received Files\" (hoặc thư mục ảnh rõ do bạn chọn). Ảnh khớp với tin nhắn đã đồng bộ sẽ gắn lại vào hội thoại (xem được cả khi link cũ hết hạn).",
                        "• Migrates directly: Photos, videos & files in \"Zalo Received Files\" (or any plain media folder). Matched photos attach back to synced conversations even if old CDN links expired.",
                    )),
            )
            .child(
                div()
                    .text_size(ui_px(11.5))
                    .text_color(pal.muted)
                    .child(if has_encrypted_store {
                        t(
                            lang,
                            "• Không đọc trực tiếp: Phát hiện kho dữ liệu nội bộ Zalo PC (ZaloData/Database) đang mã hoá riêng — Zalo Rust tôn trọng bảo mật nên không giải mã file này; lịch sử chat & ảnh còn trên máy chủ sẽ tự đồng bộ khi đăng nhập.",
                            "• Not read directly: Detected encrypted Zalo PC local store (ZaloData/Database) — Zalo Rust does not decrypt third-party DBs; server-retained chats & photos sync automatically on login.",
                        )
                    } else {
                        t(
                            lang,
                            "• Không đọc trực tiếp: DB & cache blob mã hoá nội bộ của Zalo PC; tin nhắn và ảnh còn trên máy chủ Zalo sẽ tự đồng bộ lại sau khi đăng nhập.",
                            "• Not read directly: Encrypted internal Zalo PC DB/cache blobs; server-retained messages and photos sync automatically after login.",
                        )
                    }),
            );

        let mut source_card = div()
            .w_full()
            .p(px(12.0))
            .rounded(px(12.0))
            .bg(pal.surface2)
            .border_1()
            .border_color(pal.border)
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .text_size(ui_px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(pal.text)
                    .child(t(
                        lang,
                        "1. Chọn thư mục nguồn từ Zalo PC",
                        "1. Select Zalo PC source folder",
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .h(px(32.0))
                            .px(px(10.0))
                            .rounded(px(8.0))
                            .bg(pal.surface)
                            .border_1()
                            .border_color(pal.border)
                            .flex()
                            .items_center()
                            .child(Input::new(&self.source_input).appearance(false)),
                    )
                    .child(
                        div()
                            .id("zpc-pick-dir")
                            .px(px(10.0))
                            .py(px(6.5))
                            .rounded(px(8.0))
                            .bg(pal.surface)
                            .border_1()
                            .border_color(pal.border)
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .text_size(ui_px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(pal.text)
                            .when(!busy, |el| {
                                el.cursor_pointer()
                                    .hover(move |s| s.bg(pal.surface3))
                                    .on_click(move |_, window, cx| {
                                        cx.stop_propagation();
                                        v_pick.update(cx, |this, cx| {
                                            this.zalopc_import.pick_folder(window, cx);
                                        });
                                    })
                            })
                            .child(icon(IconKind::Folder, 13.0, pal.text2))
                            .child(t(lang, "Chọn thư mục…", "Browse…")),
                    )
                    .child(
                        div()
                            .id("zpc-scan-btn")
                            .px(px(11.0))
                            .py(px(6.5))
                            .rounded(px(8.0))
                            .bg(if busy { pal.surface3 } else { pal.accent })
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .text_size(ui_px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if busy { pal.muted } else { hex(0xffffff) })
                            .when(!busy, |el| {
                                el.cursor_pointer()
                                    .hover(|s| s.opacity(0.9))
                                    .on_click(move |_, _, cx| {
                                        cx.stop_propagation();
                                        v_scan.update(cx, |this, cx| {
                                            this.zalopc_import.scan_now(cx);
                                        });
                                    })
                            })
                            .child(icon(
                                IconKind::Search,
                                13.0,
                                if busy { pal.muted } else { hex(0xffffff) },
                            ))
                            .child(if self.scanning {
                                t(lang, "Đang quét…", "Scanning…")
                            } else {
                                t(lang, "Quét trước", "Scan")
                            }),
                    ),
            );

        if !suggested.is_empty() {
            let mut chips = div().flex().flex_wrap().items_center().gap(px(6.0));
            for (i, dir) in suggested.iter().enumerate() {
                let p_str = dir.to_string_lossy().to_string();
                let inp = self.source_input.clone();
                let v_chip = cx.entity().clone();
                chips = chips.child(
                    div()
                        .id(ElementId::Name(SharedString::from(format!("zpc-sug-{i}"))))
                        .px(px(8.0))
                        .py(px(3.5))
                        .rounded_full()
                        .bg(pal.surface)
                        .border_1()
                        .border_color(pal.border)
                        .text_size(ui_px(10.5))
                        .text_color(pal.accent_fg)
                        .cursor_pointer()
                        .hover(move |s| s.bg(pal.surface3))
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            let val = p_str.clone();
                            inp.update(cx, |st, cx| st.set_value(val, window, cx));
                            v_chip.update(cx, |this, cx| {
                                this.zalopc_import.scan_summary = None;
                                this.zalopc_import.scan_err.clear();
                                cx.notify();
                            });
                        })
                        .child(format!(
                            "{}: {}",
                            t(lang, "Gợi ý", "Found"),
                            dir.to_string_lossy()
                        )),
                );
            }
            source_card = source_card.child(chips);
        }

        if !self.scan_err.is_empty() {
            source_card = source_card.child(
                div()
                    .text_size(ui_px(11.5))
                    .text_color(pal.danger)
                    .child(self.scan_err.clone()),
            );
        }

        let scan_card = self.scan_summary.as_ref().map(|sum| {
            let samples_line = if sum.sample_names.is_empty() {
                String::new()
            } else {
                sum.sample_names.join(" · ")
            };
            div()
                .w_full()
                .p(px(12.0))
                .rounded(px(12.0))
                .bg(pal.surface2)
                .border_1()
                .border_color(pal.border)
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(ui_px(12.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(pal.text)
                                .child(if lang.is_en() {
                                    format!(
                                        "Scan result: {} files ({})",
                                        sum.total_files,
                                        fmt_bytes_nonempty(sum.total_bytes)
                                    )
                                } else {
                                    format!(
                                        "Kết quả quét: {} tệp ({})",
                                        sum.total_files,
                                        fmt_bytes_nonempty(sum.total_bytes)
                                    )
                                }),
                        )
                        .child(
                            div()
                                .text_size(ui_px(11.0))
                                .text_color(pal.muted)
                                .child(if lang.is_en() {
                                    format!(
                                        "{} images · {} videos · {} docs",
                                        sum.image_count, sum.video_count, sum.other_file_count
                                    )
                                } else {
                                    format!(
                                        "{} ảnh · {} video · {} tài liệu",
                                        sum.image_count, sum.video_count, sum.other_file_count
                                    )
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(8.0))
                        .text_size(ui_px(11.5))
                        .child(
                            div()
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded_full()
                                .bg(hexa(0x22c55e, 0.14))
                                .text_color(pal.green)
                                .child(if lang.is_en() {
                                    format!("{} matched to chats", sum.matched_count)
                                } else {
                                    format!("{} khớp với hội thoại", sum.matched_count)
                                }),
                        )
                        .child(
                            div()
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded_full()
                                .bg(hexa(0x8b5cf6, 0.14))
                                .text_color(if pal.is_dark { hex(0xa78bfa) } else { hex(0x7c3aed) })
                                .child(if lang.is_en() {
                                    format!("{} archive-only", sum.unmatched_count)
                                } else {
                                    format!("{} lưu vào kho nhập", sum.unmatched_count)
                                }),
                        )
                        .when(sum.duplicate_count > 0, |el| {
                            el.child(
                                div()
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded_full()
                                    .bg(pal.surface3)
                                    .text_color(pal.muted)
                                    .child(if lang.is_en() {
                                        format!("{} already imported", sum.duplicate_count)
                                    } else {
                                        format!("{} đã có sẵn (bỏ qua)", sum.duplicate_count)
                                    }),
                            )
                        }),
                )
                .when(!samples_line.is_empty(), |el| {
                    el.child(
                        div()
                            .text_size(ui_px(10.5))
                            .text_color(pal.faint)
                            .truncate()
                            .child(samples_line),
                    )
                })
        });

        let opt_toggle = |id: &'static str,
                          checked: bool,
                          label: &'static str,
                          on_toggle: fn(&mut ZaloPcImportPanelState)| {
            let v = cx.entity().clone();
            div()
                .id(id)
                .flex()
                .items_center()
                .gap(px(7.0))
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    v.update(cx, |this, cx| {
                        if !this.zalopc_import.importing {
                            on_toggle(&mut this.zalopc_import);
                            cx.notify();
                        }
                    });
                })
                .child(checkbox_box(checked, pal))
                .child(div().text_size(ui_px(12.0)).text_color(pal.text).child(label))
        };

        let options_card = div()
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
                    .text_size(ui_px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(pal.text)
                    .child(t(lang, "2. Tuỳ chọn nhập dữ liệu", "2. Import options")),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(px(16.0))
                    .gap_y(px(6.0))
                    .child(opt_toggle(
                        "zpc-opt-img",
                        self.include_images,
                        t(lang, "Ảnh", "Images"),
                        |st| st.include_images = !st.include_images,
                    ))
                    .child(opt_toggle(
                        "zpc-opt-vid",
                        self.include_videos,
                        t(lang, "Video", "Videos"),
                        |st| st.include_videos = !st.include_videos,
                    ))
                    .child(opt_toggle(
                        "zpc-opt-file",
                        self.include_files,
                        t(lang, "Tệp tài liệu", "Documents"),
                        |st| st.include_files = !st.include_files,
                    )),
            )
            .child(opt_toggle(
                "zpc-opt-unmatched",
                self.import_unmatched,
                t(
                    lang,
                    "Giữ cả ảnh chưa khớp hội thoại vào mục \"Ảnh nhập từ Zalo PC\" (đồng bộ vào Backup)",
                    "Keep unmatched photos under \"Imported from Zalo PC\" (included in Backups)",
                ),
                |st| st.import_unmatched = !st.import_unmatched,
            ))
            .child(opt_toggle(
                "zpc-opt-move",
                self.move_files,
                t(
                    lang,
                    "Di chuyển tệp thay vì sao chép (xoá bản gốc ở Zalo PC sau khi kiểm tra SHA-256)",
                    "Move files instead of copying (deletes Zalo PC source after SHA-256 check)",
                ),
                |st| st.move_files = !st.move_files,
            ));

        let prog_pct = if self.progress.total_items > 0 {
            ((self.progress.done_items as f32 / self.progress.total_items as f32) * 100.0)
                .clamp(0.0, 100.0)
        } else {
            0.0
        };

        let mut action_row = div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .text_size(ui_px(11.5))
                    .text_color(if !self.import_err.is_empty() {
                        pal.danger
                    } else {
                        pal.muted
                    })
                    .child(if !self.import_err.is_empty() {
                        self.import_err.clone()
                    } else if self.importing {
                        format!(
                            "{} ({}/{})",
                            self.progress.phase,
                            self.progress.done_items,
                            self.progress.total_items
                        )
                    } else if let Some(ref rep) = self.last_report {
                        if lang.is_en() {
                            format!(
                                "Done: {} matched, {} archived, {} duplicates skipped ({})",
                                rep.imported_matched,
                                rep.imported_unmatched,
                                rep.skipped_duplicates,
                                fmt_bytes_nonempty(rep.imported_bytes)
                            )
                        } else {
                            format!(
                                "Hoàn tất: {} khớp hội thoại, {} lưu kho nhập, bỏ qua {} trùng ({})",
                                rep.imported_matched,
                                rep.imported_unmatched,
                                rep.skipped_duplicates,
                                fmt_bytes_nonempty(rep.imported_bytes)
                            )
                        }
                    } else {
                        t(
                            lang,
                            "Mặc định chỉ sao chép an toàn, không làm thay đổi dữ liệu Zalo PC gốc.",
                            "Safe copy by default — leaves original Zalo PC files untouched.",
                        )
                        .to_string()
                    }),
            );

        if self.importing {
            action_row = action_row.child(
                div()
                    .id("zpc-cancel-btn")
                    .px(px(13.0))
                    .py(px(7.5))
                    .rounded(px(9.0))
                    .bg(pal.danger)
                    .text_size(ui_px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(hex(0xffffff))
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.9))
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        v_cancel.update(cx, |this, cx| {
                            this.zalopc_import.cancel_import(cx);
                        });
                    })
                    .child(t(lang, "Huỷ", "Cancel")),
            );
        } else {
            action_row = action_row.child(
                div()
                    .id("zpc-start-btn")
                    .px(px(14.0))
                    .py(px(8.0))
                    .rounded(px(9.0))
                    .bg(if self.scanning { pal.surface3 } else { pal.accent })
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_size(ui_px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if self.scanning { pal.muted } else { hex(0xffffff) })
                    .when(!self.scanning, |el| {
                        el.cursor_pointer()
                            .hover(|s| s.opacity(0.9))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                v_import.update(cx, |this, cx| {
                                    this.zalopc_import.start_import(cx);
                                });
                            })
                    })
                    .child(icon(
                        IconKind::Download,
                        13.5,
                        if self.scanning { pal.muted } else { hex(0xffffff) },
                    ))
                    .child(t(lang, "Bắt đầu nhập", "Start import")),
            );
        }

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(info_banner)
            .child(source_card)
            .when_some(scan_card, |el, card| el.child(card))
            .child(options_card)
            .when(self.importing, |el| {
                el.child(
                    div()
                        .w_full()
                        .h(px(6.0))
                        .rounded_full()
                        .bg(pal.surface3)
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .w(gpui::relative((prog_pct / 100.0).max(0.03)))
                                .bg(pal.accent),
                        ),
                )
            })
            .child(action_row)
            .into_any_element()
    }
}
