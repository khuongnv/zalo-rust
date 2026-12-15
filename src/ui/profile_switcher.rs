//! Modal Quản lý & Mở nhiều Tài khoản (Multi-Profile Switcher) thuần GPUI.
//!
//! - Hiển thị danh sách hồ sơ trong `<base_data_dir>/profiles.json` và trạng thái đang chạy
//!   qua `single_instance::is_profile_running`.
//! - Cho phép tạo hồ sơ mới và mở cửa sổ song song (`--profile <id>`) để đăng nhập nhiều
//!   tài khoản Zalo cùng lúc trên cùng 1 ứng dụng `zalo-rust`.

use gpui::prelude::*;
use gpui::{
    AnyElement, AsyncApp, Context, ElementId, Entity, FontWeight, MouseButton, SharedString,
    Subscription, Window, div, px,
};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::tooltip::Tooltip;

use crate::api::{self, ProfileStatus};
use crate::app::{AppEvent, AppStore, events, spawn_bg};
use crate::i18n::t;
use crate::system::window_state;
use crate::ui::common::{count_badge, modal_backdrop, render_avatar};
use crate::ui::icons::{IconKind, icon};
use crate::ui::theme::{hex, hexa, ui_font_scale, ui_px};

pub struct ProfileSwitcherModalView {
    store: Entity<AppStore>,
    new_label_input: Entity<InputState>,
    rename_input: Entity<InputState>,
    profiles: Vec<ProfileStatus>,
    loading: bool,
    busy: bool,
    was_open: bool,
    renaming_id: Option<String>,
    confirm_delete_id: Option<String>,
    confirm_relog_id: Option<String>,
    err_msg: String,
    _subs: Vec<Subscription>,
}

impl ProfileSwitcherModalView {
    pub fn new(store: Entity<AppStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let lang = store.read(cx).lang();
        let new_label_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(t(
                lang,
                "Tên hồ sơ mới (vd: Công việc, Shop…)",
                "New profile name (e.g. Work, Personal…)",
            ))
        });
        let rename_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(t(lang, "Tên nhãn mới…", "New label…"))
        });
        let sub1 = cx.subscribe(&new_label_input, |this, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                this.create_and_launch(cx);
            }
        });
        let sub2 = cx.subscribe(&rename_input, |this, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                this.commit_rename(cx);
            }
        });
        Self {
            store,
            new_label_input,
            rename_input,
            profiles: Vec::new(),
            loading: false,
            busy: false,
            was_open: false,
            renaming_id: None,
            confirm_delete_id: None,
            confirm_relog_id: None,
            err_msg: String::new(),
            _subs: vec![sub1, sub2],
        }
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        self.loading = true;
        cx.notify();
        let store = self.store.clone();
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let list = spawn_bg(async move {
                tokio::task::spawn_blocking(api::list_profiles)
                    .await
                    .unwrap_or_default()
            })
            .await
            .unwrap_or_default();

            let active_lbl = list
                .iter()
                .find(|p| p.is_current)
                .map(|p| p.entry.label.clone())
                .unwrap_or_default();

            cx.update(|cx| {
                store.update(cx, |s, cx| {
                    if !active_lbl.is_empty() {
                        s.active_profile_label = active_lbl;
                    }
                    s.rail_profiles = list.clone();
                    cx.notify();
                });
            });
            let _ = this.update(cx, |view, cx| {
                view.loading = false;
                view.profiles = list;
                cx.notify();
            });
        })
        .detach();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.was_open = false;
        self.renaming_id = None;
        self.confirm_delete_id = None;
        self.confirm_relog_id = None;
        self.err_msg.clear();
        self.store.update(cx, |s, cx| {
            s.accounts_modal_open = false;
            cx.notify();
        });
    }

    fn create_and_launch(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let lang = self.store.read(cx).lang();
        let label = self.new_label_input.read(cx).value().trim().to_string();
        if label.is_empty() {
            self.err_msg = t(
                lang,
                "Hãy nhập tên cho hồ sơ tài khoản mới",
                "Please enter a name for the new account profile",
            )
            .to_string();
            cx.notify();
            return;
        }
        self.busy = true;
        self.err_msg.clear();
        cx.notify();

        let store = self.store.clone();
        let inp = self.new_label_input.clone();
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let res = spawn_bg(async move {
                tokio::task::spawn_blocking(move || -> Result<String, String> {
                    let entry = api::create_profile(&label)?;
                    api::launch_profile(&entry.id)?;
                    Ok(entry.label)
                })
                .await
                .map_err(|e| e.to_string())?
            })
            .await;

            let _ = this.update(cx, |view, cx| {
                view.busy = false;
                match res {
                    Ok(Ok(created_lbl)) => {
                        view.reload(cx);
                        let msg = if lang.is_en() {
                            format!("Opened new window for profile \"{created_lbl}\"")
                        } else {
                            format!("Đã mở cửa sổ mới cho hồ sơ \"{created_lbl}\"")
                        };
                        store.update(cx, |s, cx| s.show_toast(msg, false, cx));
                    }
                    Ok(Err(e)) => view.err_msg = e,
                    Err(e) => view.err_msg = e.to_string(),
                }
                cx.notify();
            });
            let _ = inp;
        })
        .detach();
    }

    fn launch_existing(&mut self, id: String, label: String, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let lang = self.store.read(cx).lang();
        self.busy = true;
        self.err_msg.clear();
        cx.notify();
        let store = self.store.clone();
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let res = spawn_bg(async move {
                tokio::task::spawn_blocking(move || api::launch_profile(&id))
                    .await
                    .map_err(|e| e.to_string())?
            })
            .await;
            let _ = this.update(cx, |view, cx| {
                view.busy = false;
                match res {
                    Ok(Ok(())) => {
                        view.reload(cx);
                        let msg = if lang.is_en() {
                            format!("Switched / opened window \"{label}\"")
                        } else {
                            format!("Đã mở / chuyển tới cửa sổ \"{label}\"")
                        };
                        store.update(cx, |s, cx| s.show_toast(msg, false, cx));
                    }
                    Ok(Err(e)) => view.err_msg = e,
                    Err(e) => view.err_msg = e.to_string(),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn commit_rename(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.renaming_id.clone() else {
            return;
        };
        if self.busy {
            return;
        }
        let new_label = self.rename_input.read(cx).value().trim().to_string();
        if new_label.is_empty() {
            return;
        }
        self.busy = true;
        self.err_msg.clear();
        cx.notify();
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let res = spawn_bg(async move {
                tokio::task::spawn_blocking(move || api::rename_profile(&id, &new_label))
                    .await
                    .map_err(|e| e.to_string())?
            })
            .await;
            let _ = this.update(cx, |view, cx| {
                view.busy = false;
                match res {
                    Ok(Ok(_)) => {
                        view.renaming_id = None;
                        view.reload(cx);
                    }
                    Ok(Err(e)) => view.err_msg = e,
                    Err(e) => view.err_msg = e.to_string(),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn delete_profile(&mut self, id: String, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.err_msg.clear();
        cx.notify();
        let store = self.store.clone();
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let res = spawn_bg(async move {
                tokio::task::spawn_blocking(move || api::delete_profile(&id))
                    .await
                    .map_err(|e| e.to_string())?
            })
            .await;
            let _ = this.update(cx, |view, cx| {
                view.busy = false;
                view.confirm_delete_id = None;
                match res {
                    Ok(Ok(())) => view.reload(cx),
                    Ok(Err(e)) => view.err_msg = e,
                    Err(e) => view.err_msg = e.to_string(),
                }
                cx.notify();
            });
            let _ = cx.update(|cx| events::refresh_rail_profiles_now(store, cx));
        })
        .detach();
    }

    fn hide_window(&mut self, id: String, is_current: bool, cx: &mut Context<Self>) {
        if is_current {
            self.close(cx);
            self.store.update(cx, |_, cx| {
                cx.emit(AppEvent::HideMainWindow);
            });
            return;
        }
        if self.busy {
            return;
        }
        self.busy = true;
        self.err_msg.clear();
        cx.notify();
        let store = self.store.clone();
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let res = spawn_bg(async move {
                tokio::task::spawn_blocking(move || api::hide_profile_window(&id))
                    .await
                    .map_err(|e| e.to_string())?
            })
            .await;
            let _ = this.update(cx, |view, cx| {
                view.busy = false;
                match res {
                    Ok(Ok(())) => view.reload(cx),
                    Ok(Err(e)) => view.err_msg = e,
                    Err(e) => view.err_msg = e.to_string(),
                }
                cx.notify();
            });
            let _ = cx.update(|cx| events::refresh_rail_profiles_now(store, cx));
        })
        .detach();
    }

    fn relog_profile(&mut self, id: String, is_current: bool, wipe: bool, cx: &mut Context<Self>) {
        self.confirm_relog_id = None;
        if is_current {
            self.close(cx);
            events::logout_with_wipe(self.store.clone(), wipe, cx);
            return;
        }
        if self.busy {
            return;
        }
        self.busy = true;
        self.err_msg.clear();
        cx.notify();
        let store = self.store.clone();
        cx.spawn(async move |this, cx: &mut AsyncApp| {
            let res = spawn_bg(async move {
                tokio::task::spawn_blocking(move || api::relog_profile(&id, wipe))
                    .await
                    .map_err(|e| e.to_string())?
            })
            .await;
            let _ = this.update(cx, |view, cx| {
                view.busy = false;
                match res {
                    Ok(Ok(())) => view.reload(cx),
                    Ok(Err(e)) => view.err_msg = e,
                    Err(e) => view.err_msg = e.to_string(),
                }
                cx.notify();
            });
            let _ = cx.update(|cx| events::refresh_rail_profiles_now(store, cx));
        })
        .detach();
    }
}

impl Render for ProfileSwitcherModalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (open, lang, pal, auto_hide_switch) = {
            let s = self.store.read(cx);
            (
                s.accounts_modal_open,
                s.lang(),
                crate::ui::theme::palette(&s.shell_settings.theme),
                s.shell_settings.auto_hide_on_profile_switch,
            )
        };
        if !open {
            self.was_open = false;
            return div().into_any_element();
        }
        if !self.was_open {
            self.was_open = true;
            self.reload(cx);
        }

        let vp = window.viewport_size();
        let extra = (ui_font_scale() - 1.0).max(0.0);
        let target_w = (520.0 * (1.0 + extra * 0.42)).round();
        let max_w = (f32::from(vp.width) - 28.0).clamp(340.0, target_w.max(520.0));
        let target_h = (620.0 * (1.0 + extra * 0.25)).round();
        let max_h = (f32::from(vp.height) - 48.0).clamp(360.0, target_h.max(620.0));

        let v_bg = cx.entity().clone();
        let v_hdr = cx.entity().clone();
        let v_refresh = cx.entity().clone();
        let v_create = cx.entity().clone();

        let header = div()
            .w_full()
            .px(px(16.0))
            .py(px(12.0))
            .bg(pal.surface)
            .border_b_1()
            .border_color(pal.border)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(9.0))
                    .child(
                        div()
                            .size(px(30.0))
                            .rounded(px(9.0))
                            .bg(pal.accent_soft)
                            .border_1()
                            .border_color(hexa(0x0b7cff, 0.28))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(IconKind::Users, 15.5, pal.accent_fg)),
                    )
                    .child(
                        div()
                            .text_size(ui_px(15.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(pal.text)
                            .child(t(
                                lang,
                                "Đa tài khoản (Hồ sơ độc lập)",
                                "Multi-Account Profiles",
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
                            .id("prof-refresh")
                            .size(px(28.0))
                            .rounded(px(8.0))
                            .bg(pal.surface2)
                            .border_1()
                            .border_color(pal.border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(pal.surface3))
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                v_refresh.update(cx, |this, cx| this.reload(cx));
                            })
                            .child(icon(IconKind::Refresh, 13.5, pal.text2)),
                    )
                    .child(
                        div()
                            .id("prof-close")
                            .size(px(28.0))
                            .rounded(px(8.0))
                            .bg(pal.surface2)
                            .border_1()
                            .border_color(pal.border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(pal.surface3))
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                v_hdr.update(cx, |this, cx| this.close(cx));
                            })
                            .child(icon(IconKind::Close, 14.0, pal.text2)),
                    ),
            );

        let st_autohide = self.store.clone();
        let info_box = div()
            .w_full()
            .px(px(11.0))
            .py(px(9.0))
            .rounded(px(10.0))
            .bg(pal.surface2)
            .border_1()
            .border_color(pal.border)
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .text_size(ui_px(11.5))
                    .text_color(pal.text2)
                    .child(t(
                        lang,
                        "Mỗi hồ sơ chạy trên một cửa sổ độc lập và lưu DB/tin nhắn riêng biệt. Bạn có thể mở 2+ tài khoản hoặc ẩn bớt cửa sổ xuống nền (vẫn giữ thông báo & huy hiệu trên thanh trái).",
                        "Each profile runs in an isolated window and encrypted DB. You can open multiple accounts side-by-side or hide inactive windows to the background while keeping notification badges on the left rail.",
                    )),
            )
            .child(
                div()
                    .id("prof-toggle-autohide")
                    .pt(px(6.0))
                    .border_t_1()
                    .border_color(pal.line_soft)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        let next_val = !auto_hide_switch;
                        let next_cfg = window_state::update_settings(&serde_json::json!({
                            "auto_hide_on_profile_switch": next_val
                        }));
                        st_autohide.update(cx, |s, cx| {
                            s.shell_settings = next_cfg;
                            cx.notify();
                        });
                    })
                    .child(
                        div()
                            .text_size(ui_px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(pal.text)
                            .child(t(
                                lang,
                                "Tự ẩn cửa sổ hiện tại khi bấm chuyển sang hồ sơ khác",
                                "Auto-hide current window when switching profile from rail",
                            )),
                    )
                    .child(
                        div()
                            .px(px(8.0))
                            .py(px(2.5))
                            .rounded_full()
                            .bg(if auto_hide_switch {
                                pal.accent
                            } else {
                                pal.surface3
                            })
                            .text_size(ui_px(10.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if auto_hide_switch {
                                hex(0xffffff)
                            } else {
                                pal.muted
                            })
                            .child(if auto_hide_switch {
                                t(lang, "Bật", "On")
                            } else {
                                t(lang, "Tắt", "Off")
                            }),
                    ),
            );

        let mut list_col = div().w_full().flex().flex_col().gap(px(8.0));
        for (i, st) in self.profiles.iter().enumerate() {
            let p = &st.entry;
            let is_default = p.id == zalo_app::profiles::DEFAULT_PROFILE_ID;
            let display_title = if !p.display_name.trim().is_empty() {
                format!("{} · {}", p.display_name, p.label)
            } else {
                p.label.clone()
            };
            let sub_line = if !p.uid.trim().is_empty() {
                format!("UID {} · --profile {}", p.uid, p.id)
            } else if lang.is_en() {
                format!("Not logged in · --profile {}", p.id)
            } else {
                format!("Chưa đăng nhập · --profile {}", p.id)
            };

            let unread_total = st.unread_count.saturating_add(st.notif_count);
            let status_badge = if st.is_current {
                div()
                    .px(px(7.0))
                    .py(px(2.0))
                    .rounded_full()
                    .bg(hexa(0x22c55e, 0.16))
                    .text_size(ui_px(10.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(pal.green)
                    .child(t(lang, "Cửa sổ này", "Current"))
            } else if st.running && st.window_visible {
                div()
                    .px(px(7.0))
                    .py(px(2.0))
                    .rounded_full()
                    .bg(pal.accent_soft)
                    .text_size(ui_px(10.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(pal.accent_fg)
                    .child(t(lang, "Đang mở", "Running"))
            } else if st.running {
                div()
                    .px(px(7.0))
                    .py(px(2.0))
                    .rounded_full()
                    .bg(hexa(0xf59e0b, 0.16))
                    .text_size(ui_px(10.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(hex(0xf59e0b))
                    .child(t(lang, "Đang ẩn", "Hidden"))
            } else {
                div()
                    .px(px(7.0))
                    .py(px(2.0))
                    .rounded_full()
                    .bg(pal.surface3)
                    .text_size(ui_px(10.0))
                    .text_color(pal.muted)
                    .child(t(lang, "Đã đóng", "Closed"))
            };

            let is_renaming = self.renaming_id.as_deref() == Some(p.id.as_str());
            let is_confirm_del = self.confirm_delete_id.as_deref() == Some(p.id.as_str());
            let is_confirm_relog = self.confirm_relog_id.as_deref() == Some(p.id.as_str());

            let id_launch = p.id.clone();
            let lbl_launch = p.label.clone();
            let v_launch = cx.entity().clone();
            let id_hide = p.id.clone();
            let is_cur_hide = st.is_current;
            let v_hide = cx.entity().clone();
            let id_relog = p.id.clone();
            let v_relog = cx.entity().clone();
            let v_relog_cancel = cx.entity().clone();
            let id_relog_keep = p.id.clone();
            let is_cur_relog_keep = st.is_current;
            let v_relog_keep = cx.entity().clone();
            let id_relog_wipe = p.id.clone();
            let is_cur_relog_wipe = st.is_current;
            let v_relog_wipe = cx.entity().clone();
            let id_ren = p.id.clone();
            let lbl_ren = p.label.clone();
            let v_ren = cx.entity().clone();
            let ren_inp = self.rename_input.clone();
            let id_del = p.id.clone();
            let v_del = cx.entity().clone();
            let v_del_cancel = cx.entity().clone();
            let id_del_go = p.id.clone();
            let v_del_go = cx.entity().clone();
            let v_ren_save = cx.entity().clone();
            let v_ren_cancel = cx.entity().clone();
            let running_for_del = st.running;

            let mut row_card = div()
                .id(ElementId::Name(SharedString::from(format!("prof-row-{i}"))))
                .w_full()
                .p(px(10.0))
                .rounded(px(11.0))
                .bg(if st.is_current { pal.accent_soft } else { pal.surface2 })
                .border_1()
                .border_color(if st.is_current { pal.accent } else { pal.border })
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(render_avatar(
                            &self.store,
                            &p.avatar_url,
                            &p.label,
                            36.0,
                            false,
                            pal,
                            cx,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .text_size(ui_px(12.5))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(pal.text)
                                                .truncate()
                                                .child(display_title),
                                        )
                                        .child(status_badge)
                                        .when(unread_total > 0, |el| {
                                            let label = if unread_total > 99 {
                                                "99+".to_string()
                                            } else {
                                                unread_total.to_string()
                                            };
                                            el.child(count_badge(label, pal.badge, hex(0xffffff), true))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_size(ui_px(10.5))
                                        .text_color(pal.muted)
                                        .truncate()
                                        .child(sub_line),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .flex_shrink_0()
                                .when(!st.is_current, |el| {
                                    el.child(
                                        div()
                                            .id(ElementId::Name(SharedString::from(format!(
                                                "prof-open-{i}"
                                            ))))
                                            .px(px(9.0))
                                            .py(px(5.0))
                                            .rounded(px(8.0))
                                            .bg(pal.accent)
                                            .text_size(ui_px(11.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(hex(0xffffff))
                                            .cursor_pointer()
                                            .hover(|s| s.opacity(0.9))
                                            .on_click(move |_, _, cx| {
                                                cx.stop_propagation();
                                                let id = id_launch.clone();
                                                let lbl = lbl_launch.clone();
                                                v_launch.update(cx, |this, cx| {
                                                    this.launch_existing(id, lbl, cx);
                                                });
                                            })
                                            .child(if st.running && st.window_visible {
                                                t(lang, "Nổi cửa sổ", "Focus")
                                            } else if st.running {
                                                t(lang, "Hiện cửa sổ", "Show")
                                            } else {
                                                t(lang, "Mở song song", "Open")
                                            }),
                                    )
                                })
                                .when(st.is_current || (st.running && st.window_visible), |el| {
                                    el.child(
                                        div()
                                            .id(ElementId::Name(SharedString::from(format!(
                                                "prof-hide-{i}"
                                            ))))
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
                                            .tooltip(move |window, cx| {
                                                Tooltip::new(t(
                                                    lang,
                                                    "Ẩn cửa sổ xuống nền",
                                                    "Hide window to background",
                                                ))
                                                .build(window, cx)
                                            })
                                            .on_click(move |_, _, cx| {
                                                cx.stop_propagation();
                                                let id = id_hide.clone();
                                                v_hide.update(cx, |this, cx| {
                                                    this.hide_window(id, is_cur_hide, cx);
                                                });
                                            })
                                            .child(icon(IconKind::EyeOff, 12.0, pal.text2)),
                                    )
                                })
                                .child(
                                    div()
                                        .id(ElementId::Name(SharedString::from(format!(
                                            "prof-relog-{i}"
                                        ))))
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
                                        .tooltip(move |window, cx| {
                                            Tooltip::new(t(
                                                lang,
                                                "Đăng nhập lại (quét QR mới)",
                                                "Re-login (scan new QR)",
                                            ))
                                            .build(window, cx)
                                        })
                                        .on_click(move |_, _, cx| {
                                            cx.stop_propagation();
                                            let id = id_relog.clone();
                                            v_relog.update(cx, |this, cx| {
                                                this.confirm_relog_id = Some(id);
                                                this.confirm_delete_id = None;
                                                this.renaming_id = None;
                                                cx.notify();
                                            });
                                        })
                                        .child(icon(IconKind::RotateCw, 12.0, pal.accent_fg)),
                                )
                                .child(
                                    div()
                                        .id(ElementId::Name(SharedString::from(format!(
                                            "prof-ren-{i}"
                                        ))))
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
                                        .tooltip(move |window, cx| {
                                            Tooltip::new(t(lang, "Đổi tên hồ sơ", "Rename profile"))
                                                .build(window, cx)
                                        })
                                        .on_click(move |_, window, cx| {
                                            cx.stop_propagation();
                                            let val = lbl_ren.clone();
                                            ren_inp.update(cx, |st, cx| {
                                                st.set_value(val, window, cx);
                                            });
                                            let id = id_ren.clone();
                                            v_ren.update(cx, |this, cx| {
                                                this.renaming_id = Some(id);
                                                this.confirm_delete_id = None;
                                                this.confirm_relog_id = None;
                                                cx.notify();
                                            });
                                        })
                                        .child(icon(IconKind::Edit, 12.0, pal.text2)),
                                )
                                .when(!is_default && !st.is_current, |el| {
                                    el.child(
                                        div()
                                            .id(ElementId::Name(SharedString::from(format!(
                                                "prof-del-{i}"
                                            ))))
                                            .size(px(26.0))
                                            .rounded(px(7.0))
                                            .bg(pal.surface)
                                            .border_1()
                                            .border_color(pal.border)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(hexa(0xef4444, 0.14)))
                                            .tooltip(move |window, cx| {
                                                Tooltip::new(t(lang, "Xoá hồ sơ", "Delete profile"))
                                                    .build(window, cx)
                                            })
                                            .on_click(move |_, _, cx| {
                                                cx.stop_propagation();
                                                let id = id_del.clone();
                                                v_del.update(cx, |this, cx| {
                                                    this.confirm_delete_id = Some(id);
                                                    this.confirm_relog_id = None;
                                                    this.renaming_id = None;
                                                    cx.notify();
                                                });
                                            })
                                            .child(icon(IconKind::Trash, 12.0, pal.danger)),
                                    )
                                }),
                        ),
                );

            if is_renaming {
                row_card = row_card.child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .h(px(28.0))
                                .px(px(8.0))
                                .rounded(px(7.0))
                                .bg(pal.surface)
                                .border_1()
                                .border_color(pal.accent)
                                .flex()
                                .items_center()
                                .child(Input::new(&self.rename_input).appearance(false)),
                        )
                        .child(
                            div()
                                .id(ElementId::Name(SharedString::from(format!(
                                    "prof-ren-ok-{i}"
                                ))))
                                .px(px(9.0))
                                .py(px(5.0))
                                .rounded(px(7.0))
                                .bg(pal.accent)
                                .text_size(ui_px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(hex(0xffffff))
                                .cursor_pointer()
                                .on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    v_ren_save.update(cx, |this, cx| this.commit_rename(cx));
                                })
                                .child(t(lang, "Lưu", "Save")),
                        )
                        .child(
                            div()
                                .id(ElementId::Name(SharedString::from(format!(
                                    "prof-ren-no-{i}"
                                ))))
                                .px(px(8.0))
                                .py(px(5.0))
                                .rounded(px(7.0))
                                .bg(pal.surface)
                                .border_1()
                                .border_color(pal.border)
                                .text_size(ui_px(11.0))
                                .text_color(pal.text2)
                                .cursor_pointer()
                                .on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    v_ren_cancel.update(cx, |this, cx| {
                                        this.renaming_id = None;
                                        cx.notify();
                                    });
                                })
                                .child(t(lang, "Huỷ", "Cancel")),
                        ),
                );
            }

            if is_confirm_relog {
                row_card = row_card.child(
                    div()
                        .w_full()
                        .px(px(8.0))
                        .py(px(7.0))
                        .rounded(px(8.0))
                        .bg(pal.accent_soft)
                        .border_1()
                        .border_color(hexa(0x0b7cff, 0.30))
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(ui_px(11.0))
                                .text_color(pal.text)
                                .child(t(
                                    lang,
                                    "Chọn cách đăng nhập lại hồ sơ này:",
                                    "Choose how to re-login this profile:",
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .id(ElementId::Name(SharedString::from(format!(
                                            "prof-relog-keep-{i}"
                                        ))))
                                        .px(px(8.0))
                                        .py(px(4.0))
                                        .rounded(px(6.0))
                                        .bg(pal.accent)
                                        .text_size(ui_px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(hex(0xffffff))
                                        .cursor_pointer()
                                        .on_click(move |_, _, cx| {
                                            cx.stop_propagation();
                                            let id = id_relog_keep.clone();
                                            v_relog_keep.update(cx, |this, cx| {
                                                this.relog_profile(
                                                    id,
                                                    is_cur_relog_keep,
                                                    false,
                                                    cx,
                                                );
                                            });
                                        })
                                        .child(t(
                                            lang,
                                            "Quét QR lại (giữ lịch sử)",
                                            "Relogin (keep history)",
                                        )),
                                )
                                .child(
                                    div()
                                        .id(ElementId::Name(SharedString::from(format!(
                                            "prof-relog-wipe-{i}"
                                        ))))
                                        .px(px(8.0))
                                        .py(px(4.0))
                                        .rounded(px(6.0))
                                        .bg(hexa(0xef4444, 0.14))
                                        .border_1()
                                        .border_color(hexa(0xef4444, 0.32))
                                        .text_size(ui_px(11.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(pal.danger)
                                        .cursor_pointer()
                                        .on_click(move |_, _, cx| {
                                            cx.stop_propagation();
                                            let id = id_relog_wipe.clone();
                                            v_relog_wipe.update(cx, |this, cx| {
                                                this.relog_profile(
                                                    id,
                                                    is_cur_relog_wipe,
                                                    true,
                                                    cx,
                                                );
                                            });
                                        })
                                        .child(t(
                                            lang,
                                            "Xoá sạch & quét QR mới",
                                            "Wipe & new QR",
                                        )),
                                )
                                .child(
                                    div()
                                        .id(ElementId::Name(SharedString::from(format!(
                                            "prof-relog-no-{i}"
                                        ))))
                                        .px(px(8.0))
                                        .py(px(4.0))
                                        .rounded(px(6.0))
                                        .bg(pal.surface)
                                        .border_1()
                                        .border_color(pal.border)
                                        .text_size(ui_px(11.0))
                                        .text_color(pal.text2)
                                        .cursor_pointer()
                                        .on_click(move |_, _, cx| {
                                            cx.stop_propagation();
                                            v_relog_cancel.update(cx, |this, cx| {
                                                this.confirm_relog_id = None;
                                                cx.notify();
                                            });
                                        })
                                        .child(t(lang, "Huỷ", "Cancel")),
                                ),
                        ),
                );
            }

            if is_confirm_del {
                row_card = row_card.child(
                    div()
                        .w_full()
                        .px(px(8.0))
                        .py(px(6.0))
                        .rounded(px(8.0))
                        .bg(hexa(0xef4444, 0.10))
                        .border_1()
                        .border_color(hexa(0xef4444, 0.30))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex_1()
                                .text_size(ui_px(11.0))
                                .text_color(pal.danger)
                                .child(if running_for_del {
                                    t(
                                        lang,
                                        "Sẽ đóng cửa sổ hồ sơ này và xoá toàn bộ dữ liệu cục bộ?",
                                        "Close this profile window and delete all local data?",
                                    )
                                } else {
                                    t(
                                        lang,
                                        "Xoá toàn bộ dữ liệu cục bộ của hồ sơ này?",
                                        "Delete all local data of this profile?",
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .child(
                                    div()
                                        .id(ElementId::Name(SharedString::from(format!(
                                            "prof-del-no-{i}"
                                        ))))
                                        .px(px(8.0))
                                        .py(px(4.0))
                                        .rounded(px(6.0))
                                        .bg(pal.surface)
                                        .border_1()
                                        .border_color(pal.border)
                                        .text_size(ui_px(11.0))
                                        .text_color(pal.text2)
                                        .cursor_pointer()
                                        .on_click(move |_, _, cx| {
                                            cx.stop_propagation();
                                            v_del_cancel.update(cx, |this, cx| {
                                                this.confirm_delete_id = None;
                                                cx.notify();
                                            });
                                        })
                                        .child(t(lang, "Giữ lại", "Keep")),
                                )
                                .child(
                                    div()
                                        .id(ElementId::Name(SharedString::from(format!(
                                            "prof-del-go-{i}"
                                        ))))
                                        .px(px(8.0))
                                        .py(px(4.0))
                                        .rounded(px(6.0))
                                        .bg(pal.danger)
                                        .text_size(ui_px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(hex(0xffffff))
                                        .cursor_pointer()
                                        .on_click(move |_, _, cx| {
                                            cx.stop_propagation();
                                            let id = id_del_go.clone();
                                            v_del_go.update(cx, |this, cx| {
                                                this.delete_profile(id, cx);
                                            });
                                        })
                                        .child(t(lang, "Xoá hồ sơ", "Delete")),
                                ),
                        ),
                );
            }

            list_col = list_col.child(row_card);
        }

        let create_box = div()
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
                        "Thêm tài khoản Zalo mới",
                        "Add another Zalo account",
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
                            .child(Input::new(&self.new_label_input).appearance(false)),
                    )
                    .child(
                        div()
                            .id("prof-create-launch")
                            .px(px(12.0))
                            .py(px(6.5))
                            .rounded(px(8.0))
                            .bg(if self.busy { pal.surface3 } else { pal.accent })
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .text_size(ui_px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if self.busy { pal.muted } else { hex(0xffffff) })
                            .when(!self.busy, |el| {
                                el.cursor_pointer()
                                    .hover(|s| s.opacity(0.9))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(move |_, _, cx| {
                                        cx.stop_propagation();
                                        v_create.update(cx, |this, cx| {
                                            this.create_and_launch(cx);
                                        });
                                    })
                            })
                            .child(icon(
                                IconKind::Plus,
                                13.0,
                                if self.busy { pal.muted } else { hex(0xffffff) },
                            ))
                            .child(t(lang, "Tạo & Mở", "Create & Open")),
                    ),
            )
            .when(!self.err_msg.is_empty(), |el| {
                el.child(
                    div()
                        .text_size(ui_px(11.5))
                        .text_color(pal.danger)
                        .child(self.err_msg.clone()),
                )
            });

        let card = div()
            .w(px(max_w))
            .max_w(px(max_w))
            .max_h(px(max_h))
            .rounded(px(16.0))
            .bg(pal.surface)
            .border_1()
            .border_color(pal.border_strong)
            .shadow_lg()
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(header)
            .child(
                div()
                    .id("prof-modal-scroll")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .p(px(16.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(info_box)
                    .child(list_col)
                    .child(create_box),
            );

        modal_backdrop(
            "profile-switcher-backdrop",
            pal,
            move |_, cx| {
                v_bg.update(cx, |this, cx| this.close(cx));
            },
            card,
        )
    }
}

pub fn render_profile_switcher_modal(view: &Entity<ProfileSwitcherModalView>) -> AnyElement {
    view.clone().into_any_element()
}
