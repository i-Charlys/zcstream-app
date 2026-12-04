use rune::{Color, El, ScrollSpec, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

use crate::state::{AppState, NetRole};
use crate::theme::{
    UiTheme, grouped_section, metric_num, mono_tnum, section_label, signal_trace,
};

pub fn view(s: &AppState, k: &Kit, t: &UiTheme) -> El {
    let fps_samples: Vec<f64> = s.fps_history.iter().copied().collect();
    let mbps_samples: Vec<f64> = s.mbps_history.iter().copied().collect();
    let lat_samples: Vec<f64> = s.latency_history.iter().copied().collect();

    let (health_lbl, healthy) = if !s.net_stats.running && s.net_last_error {
        ("Erreur", false)
    } else {
        s.net_stats.connection_health()
    };
    let health_color = if !s.net_stats.running && !s.net_last_error {
        t.text_secondary
    } else if healthy {
        t.ok
    } else {
        t.danger
    };

    let lat_val = if s.net_role == NetRole::Sender {
        s.net_stats.enc_us
    } else {
        s.net_stats.dec_us
    };

    // 1. SINGLE DIVIDED METRIC STRIP (wrapping hairline grid — avoids h_full collapse on narrow widths)
    let kpi_strip = row()
        .key("net_telemetry")
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .gap(1.0)
        .fill(t.divider)
        .child(metric_cell(
            k,
            t,
            "net_kpi_fps",
            "Cadence",
            format!("{:.1} fps", s.net_stats.fps),
            t.text_primary,
            &fps_samples,
            t.ok,
            if s.net_role == NetRole::Sender {
                format!("{} émises", s.net_stats.frames_tx)
            } else {
                format!("{} décodées", s.net_stats.frames_rx)
            },
        ))
        .child(metric_cell(
            k,
            t,
            "net_kpi_mbps",
            "Débit",
            format!("{:.2} Mbps", s.net_stats.mbps),
            t.text_primary,
            &mbps_samples,
            t.accent,
            if s.net_role == NetRole::Sender {
                format!("{} paquets TX", s.net_stats.packets_total)
            } else {
                format!(
                    "{} FEC · {} perdues",
                    s.net_stats.fec_recovered, s.net_stats.frames_dropped
                )
            },
        ))
        .child(metric_cell(
            k,
            t,
            "net_kpi_latency",
            if s.net_role == NetRole::Sender {
                "Latence Encodage"
            } else {
                "Latence Décodage"
            },
            match lat_val {
                Some(us) => format!("{us:.0} µs"),
                None => "— µs".to_owned(),
            },
            t.text_primary,
            &lat_samples,
            t.text_secondary,
            "Pipeline zéro-copie".to_owned(),
        ))
        .child(
            col()
                .key("net_kpi_health")
                .grow(1.0)
                .shrink()
                .min_w(155.0)
                .fill(t.surface)
                .padding(14.0)
                .gap(4.0)
                .child(text("Lien & Sécurité").font(k.ty.small).color(t.text_muted))
                .child(text(health_lbl).font(metric_num(k)).color(health_color).truncate())
                .child(
                    text(if !s.net_stats.e2e_crypto.is_empty() {
                        match s.net_stats.live_rtt_ms {
                            Some(rtt) => format!("E2E · {:.1} ms ({})", rtt, s.net_stats.zp_path),
                            None => "E2E ChaCha20 + X25519".to_owned(),
                        }
                    } else if let Some(rtt) = s.net_stats.live_rtt_ms {
                        format!("Direct UDP · RTT {rtt:.1} ms")
                    } else if s.net_stats.zp_session.is_empty() {
                        "Direct UDP / veille".to_owned()
                    } else {
                        match s.net_stats.zp_rtt_ms {
                            Some(rtt) => format!("ZPSync {} ({rtt} ms)", s.net_stats.zp_path),
                            None => format!("ZPSync {}", s.net_stats.zp_path),
                        }
                    })
                    .font(mono_tnum(k))
                    .color(t.text_muted)
                    .truncate(),
                ),
        );

    let periph_footer = row()
        .key("net_kpi_periph")
        .w_full()
        .min_w(0.0)
        .px(14.0)
        .py(9.0)
        .justify_between()
        .flex_wrap()
        .gap(10.0)
        .child(
            text(format!(
                "HID : {} évènements · Audio : {} paquets",
                s.net_stats.input_events + s.net_stats.gamepad_pkts,
                s.net_stats.audio_pkts
            ))
            .min_w(0.0)
            .shrink()
            .wrap()
            .font(mono_tnum(k))
            .color(t.text_secondary),
        )
        .child(
            text(if s.net_stats.rx_early_nacks > 0 {
                format!(
                    "FEC récupérés : {} · Early-NACK {} · Frames perdues : {}",
                    s.net_stats.fec_recovered,
                    s.net_stats.rx_early_nacks,
                    s.net_stats.frames_dropped
                )
            } else {
                format!(
                    "FEC récupérés : {} · Frames perdues : {}",
                    s.net_stats.fec_recovered, s.net_stats.frames_dropped
                )
            })
            .min_w(0.0)
            .shrink()
            .wrap()
            .font(mono_tnum(k))
            .color(t.text_muted),
        );

    let zm_footer = row()
        .key("net_kpi_zcmath")
        .w_full()
        .min_w(0.0)
        .px(14.0)
        .py(9.0)
        .justify_between()
        .flex_wrap()
        .gap(10.0)
        .child(
            text(if s.net_stats.zm_active {
                format!(
                    "zcmath : eq={} · U_G={} ({} maintiens) · Lyapunov viol.={}",
                    s.net_stats.zm_link_eq,
                    s.net_stats.zm_ug_certs,
                    s.net_stats.zm_ug_holds,
                    s.net_stats.zm_lyap_viol
                )
            } else {
                "zcmath : régulation Brualdi-Lyapunov prête".to_owned()
            })
            .min_w(0.0)
            .shrink()
            .wrap()
            .font(mono_tnum(k))
            .color(if s.net_stats.zm_active {
                if s.net_stats.zm_lyap_viol == 0 {
                    t.ok
                } else {
                    t.danger
                }
            } else {
                t.text_muted
            }),
        )
        .child(
            text(if s.net_stats.zm_active {
                let hw_lbl = if s.net_stats.zm_hw_rc {
                    format!(" · HW U_G={}", s.net_stats.zm_hw_ug)
                } else {
                    String::new()
                };
                format!(
                    "FEC {}/{} · Arène TX {}/{} Ko (pause max {} o){} · TLP {} · Pacer {}",
                    s.net_stats.zm_fec_cur,
                    s.net_stats.zm_fec_max,
                    s.net_stats.zm_arena_live_kb,
                    s.net_stats.zm_arena_cap_kb,
                    s.net_stats.zm_max_pause_bytes,
                    hw_lbl,
                    s.net_stats.zm_tlp_sent,
                    s.net_stats.zm_pace_cb
                )
            } else {
                "Arène TX compactée sans pause active".to_owned()
            })
            .min_w(0.0)
            .shrink()
            .wrap()
            .font(mono_tnum(k))
            .color(t.text_muted),
        );

    let telemetry_section = grouped_section(
        k,
        t,
        "telemetry_metrics_group",
        Some("Mesures en direct"),
        None,
        vec![kpi_strip, periph_footer, zm_footer],
    );

    // 2. LOG CONSOLE
    let mut log_col = col().w_full().min_w(0.0).gap(4.0);
    if s.net_logs.is_empty() {
        log_col = log_col.child(
            text("Aucune sortie moteur pour le moment — démarrez un flux pour consulter les diagnostics.")
                .font(mono_tnum(k))
                .color(t.text_muted)
                .wrap_anywhere(),
        );
    } else {
        for (i, line) in s.net_logs.iter().enumerate() {
            let line_color = if line.contains("[stderr]")
                || line.contains("[err]")
                || line.contains("failed")
                || line.contains("errs=1")
            {
                t.danger
            } else if line.starts_with("[warn]") || line.contains("warn") {
                t.warn
            } else if line.starts_with("[SENDER]") || line.starts_with("[RECEIVER]") {
                t.accent
            } else if line.starts_with("[ZPSYNC]") || line.starts_with("[ok]") {
                t.ok
            } else {
                t.text_secondary
            };
            log_col = log_col.child(
                text(line.clone())
                    .key(format!("nlog_{i}"))
                    .font(mono_tnum(k))
                    .color(line_color)
                    .wrap_anywhere(),
            );
        }
    }

    let console_section = col()
        .key("net_logs_panel")
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .min_w(0.0)
                .px(4.0)
                .center_y()
                .justify_between()
                .flex_wrap()
                .gap(10.0)
                .child(
                    text("Console zcrudp_stream")
                        .font(section_label(k))
                        .color(t.text_muted),
                )
                .child(
                    row()
                        .center_y()
                        .gap(8.0)
                        .child(
                            text(format!("{} ligne(s)", s.net_logs.len()))
                                .font(mono_tnum(k))
                                .color(t.text_muted),
                        )
                        .child(
                            Button::new("Vider")
                                .variant(ButtonVariant::Outline)
                                .control_size(ControlSize::Small)
                                .disabled(s.net_logs.is_empty())
                                .on_press(|s: &mut AppState| s.net_logs.clear())
                                .build(k)
                                .key("btn_clear_logs"),
                        ),
                ),
        )
        .child(
            col()
                .min_h(280.0)
                .max_h(440.0)
                .w_full()
                .min_w(0.0)
                .padding(12.0)
                .radius(10.0)
                .fill(t.inset)
                .border(1.0, t.border)
                .child(
                    log_col
                        .grow(1.0)
                        .min_h(0.0)
                        .scroll(ScrollSpec { stick_bottom: true }),
                ),
        );

    col()
        .key("telemetry_view")
        .w_full()
        .min_w(0.0)
        .gap(20.0)
        .child(telemetry_section)
        .child(console_section)
}

#[allow(clippy::too_many_arguments)]
fn metric_cell(
    k: &Kit,
    t: &UiTheme,
    key: &'static str,
    label: &str,
    value: String,
    value_color: Color,
    samples: &[f64],
    trace_color: Color,
    sub: String,
) -> El {
    col()
        .key(key)
        .grow(1.0)
        .shrink()
        .min_w(155.0)
        .fill(t.surface)
        .padding(14.0)
        .gap(4.0)
        .child(text(label.to_owned()).font(k.ty.small).color(t.text_muted))
        .child(text(value).font(metric_num(k)).color(value_color).truncate())
        .children((samples.len() >= 2).then(|| {
            signal_trace(
                samples,
                trace_color,
                trace_color.alpha(0.12),
                t.divider,
                160.0,
                26.0,
            )
        }))
        .child(text(sub).font(mono_tnum(k)).color(t.text_muted).truncate())
}
