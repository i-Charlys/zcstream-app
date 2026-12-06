pub mod connect;
pub mod peripherals;
pub mod telemetry;
pub mod video;

use rune::{Color, Cx, El, Icon, ScrollSpec, col, el, icon, row, text};
use rune_kit::{
    Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, SegmentedControl,
    Spinner, State, WindowTitlebar,
};

use crate::icons;
use crate::state::{
    AppState, AppTab, NetConnectMode, NetRole, StreamCodec, host_platform_badge,
};
use crate::theme::{UiTheme, flat_dot, mono_tnum, wordmark_style};

pub fn app_view(s: &AppState, cx: &mut Cx<AppState>, k: &Kit) -> El {
    let t = UiTheme::for_mode(s.dark);
    cx.foreground(t.text_primary);
    cx.caption_color(t.text_muted);
    cx.focus_ring(2.0, 2.0, t.accent.alpha(0.75));
    cx.web_focus();

    let running = s.net_stats.running;
    let supported = s.is_codec_supported(s.net_codec);
    let (w, h) = s.effective_net_dims();
    let fps = s.effective_net_fps();
    let auto_bw = s.is_net_bitrate_auto();
    let eff_mbps = if auto_bw {
        AppState::auto_bitrate_mbps(w, h, fps)
    } else {
        s.effective_net_bitrate_mbps()
    };

    let status_color = if running {
        let (_, healthy) = s.net_stats.connection_health();
        if healthy {
            if s.net_role == NetRole::Sender {
                t.accent
            } else {
                t.ok
            }
        } else {
            t.warn
        }
    } else if s.net_last_error {
        t.danger
    } else {
        t.text_muted
    };

    let brand_mark = row()
        .center_y()
        .gap(8.0)
        .child(
            el().size(20.0, 20.0)
                .radius(5.0)
                .fill(t.accent)
                .center()
                .child(icon(&icons::BRAND_Z, 11.0).color(Color::WHITE)),
        )
        .child(text("zcstream").font(wordmark_style(k)).color(t.text_primary));

    let titlebar = WindowTitlebar::from_insets(cx.chrome_insets())
        .key("header")
        .height(38.0)
        .fill(t.rail)
        .leading(brand_mark)
        .trailing(
            row()
                .min_w(0.0)
                .shrink()
                .center_y()
                .gap(8.0)
                .child(
                    text(format!("{} · {}", s.primary_gpu_label(), host_platform_badge()))
                        .key("gpu_badge")
                        .min_w(0.0)
                        .shrink()
                        .truncate()
                        .font(k.ty.small)
                        .color(t.text_muted),
                )
                .child(
                    IconButton::new(if s.dark { &icons::SUN } else { &icons::MOON })
                        .variant(IconButtonVariant::GhostMuted)
                        .control_size(ControlSize::Regular)
                        .help(if s.dark {
                            "Mode clair"
                        } else {
                            "Mode sombre"
                        })
                        .on_press(|s: &mut AppState| s.dark = !s.dark)
                        .build(k)
                        .key("theme_toggle"),
                ),
        )
        .build(k);

    let host_count = s.lan_hosts.len() + s.saved_hosts.len();
    let log_count = s.net_logs.len();

    let codec_name = match s.net_codec {
        StreamCodec::Zcvid => "Zcvid",
        StreamCodec::Nvenc => "NVENC",
        StreamCodec::H264 => "H.264",
        StreamCodec::Hevc => "HEVC",
        StreamCodec::Pyrowave => "Pyrowave",
    };

    let sidebar = col()
        .key("sidebar_rail")
        .w(176.0)
        .min_w(132.0)
        .shrink()
        .h_full()
        .fill(t.rail)
        .child(
            col()
                .role("tablist")
                .focus_group()
                .w_full()
                .padding(10.0)
                .gap(3.0)
                .child(nav_item(
                    k,
                    &t,
                    "nav_connect",
                    AppTab::Connect,
                    s.active_tab == AppTab::Connect,
                    &icons::HOST,
                    "Hôtes",
                    (host_count > 0).then(|| host_count.to_string()),
                ))
                .child(nav_item(
                    k,
                    &t,
                    "nav_video",
                    AppTab::Video,
                    s.active_tab == AppTab::Video,
                    &icons::SLIDERS,
                    "Vidéo",
                    None,
                ))
                .child(nav_item(
                    k,
                    &t,
                    "nav_peripherals",
                    AppTab::Peripherals,
                    s.active_tab == AppTab::Peripherals,
                    &icons::GAMEPAD,
                    "Périphériques",
                    None,
                ))
                .child(nav_item(
                    k,
                    &t,
                    "nav_telemetry",
                    AppTab::Telemetry,
                    s.active_tab == AppTab::Telemetry,
                    &icons::ACTIVITY,
                    "Diagnostic",
                    (log_count > 0).then(|| log_count.to_string()),
                )),
        )
        .child(el().grow(1.0))
        .child(el().w_full().h(1.0).fill(t.divider))
        .child(
            row()
                .key("sidebar_status")
                .w_full()
                .px(12.0)
                .py(10.0)
                .center_y()
                .gap(7.0)
                .child(flat_dot(status_color, running || s.net_last_error))
                .child(
                    text(if running {
                        if let Some(rtt) = s.net_stats.live_rtt_ms {
                            format!("{:.0} fps · {:.1} ms", s.net_stats.fps, rtt)
                        } else {
                            format!("{:.0} fps · {:.1} Mbps", s.net_stats.fps, s.net_stats.mbps)
                        }
                    } else if s.net_last_error {
                        "Session en erreur".to_owned()
                    } else {
                        format!("{codec_name} · {fps} Hz")
                    })
                    .font(mono_tnum(k))
                    .color(if !running && s.net_last_error {
                        t.danger
                    } else {
                        t.text_muted
                    })
                    .truncate(),
                ),
        );

    let role_idx = match s.net_role {
        NetRole::Sender => 0,
        NetRole::Receiver => 1,
    };

    let endpoint_desc = match s.net_connect_mode {
        NetConnectMode::DirectUdp => {
            let host = s.effective_net_host();
            let port = s.effective_net_port();
            if s.net_role == NetRole::Sender {
                if host == "auto" {
                    format!("UDP veille :{port}")
                } else {
                    format!("UDP -> {host}:{port}")
                }
            } else {
                format!("UDP -> {host}:{port}")
            }
        }
        NetConnectMode::ZpSync => "ZPSync E2E".to_owned(),
    };

    let bw_desc = if auto_bw {
        format!("Auto ({eff_mbps} Mbps)")
    } else {
        format!("{eff_mbps} Mbps")
    };

    let cta_btn = if running {
        Button::new(if s.net_stopping { "Arrêt..." } else { "Arrêter" })
            .icon(&icons::STOP)
            .variant(ButtonVariant::Danger)
            .control_size(ControlSize::Regular)
            .disabled(s.net_stopping)
            .on_press(|s: &mut AppState| s.start_or_stop_session())
            .build(k)
            .key("btn_net_stop")
    } else {
        Button::new(if s.net_role == NetRole::Sender {
            "Démarrer"
        } else {
            "Connecter"
        })
        .icon(&icons::PLAY)
        .variant(ButtonVariant::Submit)
        .control_size(ControlSize::Regular)
        .disabled(!supported)
        .on_press(|s: &mut AppState| s.start_or_stop_session())
        .build(k)
        .key("btn_net_start")
    };

    let mut role_seg = SegmentedControl::new(&["Émetteur", "Récepteur"], Some(role_idx))
        .label("Rôle")
        .fit();
    if running {
        role_seg = role_seg
            .segment_state(0, State::Disabled)
            .segment_state(1, State::Disabled);
    } else {
        role_seg = role_seg.on_pick(|s: &mut AppState, idx, _| {
            s.set_net_role(if idx == 0 {
                NetRole::Sender
            } else {
                NetRole::Receiver
            });
        });
    }

    let signal_bar = row()
        .key("connect_hero")
        .w_full()
        .min_w(0.0)
        .px(20.0)
        .py(12.0)
        .center_y()
        .justify_between()
        .flex_wrap()
        .gap(12.0)
        .fill(t.surface)
        .child(
            row()
                .min_w(160.0)
                .shrink()
                .grow(1.0)
                .center_y()
                .gap(10.0)
                .child(flat_dot(status_color, running || s.net_last_error))
                .child(
                    col()
                        .min_w(0.0)
                        .shrink()
                        .grow(1.0)
                        .gap(2.0)
                        .child(
                            text(format!(
                                "{} · {}×{} @ {} Hz · {} · {}",
                                s.net_codec.as_arg().to_uppercase(),
                                w,
                                h,
                                fps,
                                bw_desc,
                                endpoint_desc
                            ))
                            .font(mono_tnum(k))
                            .color(t.text_primary)
                            .truncate(),
                        )
                        .child(
                            text(s.net_stats.status_msg.clone())
                                .font(k.ty.small)
                                .color(if !running && s.net_last_error {
                                    t.danger
                                } else {
                                    t.text_muted
                                })
                                .truncate(),
                        ),
                ),
        )
        .child(
            row()
                .min_w(0.0)
                .shrink()
                .center_y()
                .flex_wrap()
                .gap(8.0)
                .child(role_seg.build(k).key("net_role_seg"))
                .children(running.then(|| Spinner::new().size(16.0).color(t.accent).build(k)))
                .child(cta_btn),
        );

    let tab_content = match s.active_tab {
        AppTab::Connect => connect::view(s, k, &t),
        AppTab::Video => video::view(s, k, &t),
        AppTab::Peripherals => peripherals::view(s, k, &t),
        AppTab::Telemetry => telemetry::view(s, k, &t),
    };

    let stage = col()
        .key("main_stage")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .h_full()
        .fill(t.canvas)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(
            col()
                .w_full()
                .max_w(860.0)
                .min_w(0.0)
                .padding(16.0)
                .gap(20.0)
                .child(tab_content),
        );

    let workspace = col()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .h_full()
        .child(signal_bar)
        .child(el().w_full().h(1.0).fill(t.border))
        .child(stage);

    col()
        .key("app_root")
        .w_full()
        .h_full()
        .fill(t.canvas)
        .child(titlebar)
        .child(el().w_full().h(1.0).fill(t.border))
        .child(
            row()
                .w_full()
                .min_w(0.0)
                .min_h(0.0)
                .grow(1.0)
                .child(sidebar)
                .child(el().w(1.0).h_full().fill(t.border))
                .child(workspace),
        )
}

#[allow(clippy::too_many_arguments)]
fn nav_item(
    k: &Kit,
    t: &UiTheme,
    key: &'static str,
    tab: AppTab,
    active: bool,
    ic: &'static Icon,
    label: &str,
    badge: Option<String>,
) -> El {
    row()
        .key(key)
        .role("tab")
        .label(label)
        .focusable(true)
        .focus_selected(active)
        .focus_ring(2.0, 1.0, t.accent.alpha(0.75))
        .w_full()
        .min_w(0.0)
        .h(32.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(7.0)
        .fill(if active {
            t.nav_active
        } else {
            Color::TRANSPARENT
        })
        .hover(t.surface_hover)
        .on_press(move |s: &mut AppState| s.active_tab = tab)
        .child(icon(ic, 14.0).color(if active { t.accent } else { t.text_muted }))
        .child(
            text(label.to_owned())
                .font(if active { k.ty.ui_medium } else { k.ty.ui })
                .color(if active { t.text_primary } else { t.text_secondary })
                .grow(1.0)
                .truncate(),
        )
        .children(badge.map(|b| {
            text(b)
                .font(mono_tnum(k))
                .color(t.text_muted)
        }))
}
