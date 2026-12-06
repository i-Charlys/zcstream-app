use rune::{El, col, el, row, text};
use rune_kit::{
    Button, ButtonVariant, ControlSize, Keybind, Kit, SegmentedControl, State, Switch,
};

use crate::icons;
use crate::net_udp::probe_devices;
use crate::state::{AppState, NetRole};
use crate::theme::{UiTheme, grouped_section, mono_tnum, setting_row};

pub fn view(s: &AppState, k: &Kit, t: &UiTheme) -> El {
    let running = s.net_stats.running;
    let disp_count = s.devices.displays.len();
    let audio_out_count = s.devices.audio_outs.len();
    let audio_in_count = s.devices.audio_ins.len();

    let display_label = if s.devices.displays.is_empty() {
        format!("Écran #{} (principal)", s.net_display_idx)
    } else {
        s.devices
            .displays
            .get(s.net_display_idx)
            .map(|d| d.label.clone())
            .unwrap_or_else(|| format!("Écran #{}", s.net_display_idx))
    };
    let audio_out_label = if s.net_audio_out_idx == 0 {
        "Par défaut (système)".to_owned()
    } else {
        s.devices
            .audio_outs
            .get(s.net_audio_out_idx - 1)
            .map(|d| d.label.clone())
            .unwrap_or_else(|| "Par défaut".to_owned())
    };
    let audio_in_label = if s.net_audio_in_idx == 0 {
        "Par défaut (micro)".to_owned()
    } else {
        s.devices
            .audio_ins
            .get(s.net_audio_in_idx - 1)
            .map(|d| d.label.clone())
            .unwrap_or_else(|| "Par défaut".to_owned())
    };

    let hw_summary = format!(
        "{} écran(s) · {} sortie(s) · {} micro(s) · {} manette(s)",
        disp_count.max(1),
        audio_out_count,
        audio_in_count,
        s.devices.gamepads.len()
    );

    // 1. INPUTS, GAMEPAD, CLIPBOARD & WINDOW
    let mut input_rows = vec![
        setting_row(
            k,
            t,
            "Clavier & Souris",
            Some(if s.net_role == NetRole::Sender {
                "Injecte clavier et souris reçus sur cet hôte"
            } else {
                "Capture clavier et souris dans la fenêtre de lecture"
            }),
            Switch::new(s.net_input_enabled)
                .label("Clavier & Souris")
                .hide_label()
                .disabled(running)
                .on_toggle(|s: &mut AppState| {
                    if !s.net_stats.running {
                        s.net_input_enabled = !s.net_input_enabled;
                    }
                })
                .build(k)
                .key("net_sw_input"),
        ),
        setting_row(
            k,
            t,
            "Manettes / Gamepad",
            Some(if s.net_role == NetRole::Sender {
                "Émule une manette Xbox 360 virtuelle (ViGEm / uinput)"
            } else {
                "Transmet les manettes XInput / /dev/input/js* vers l'hôte"
            }),
            Switch::new(s.net_gamepad_enabled)
                .label("Manettes / Gamepad")
                .hide_label()
                .disabled(running)
                .on_toggle(|s: &mut AppState| {
                    if !s.net_stats.running {
                        s.net_gamepad_enabled = !s.net_gamepad_enabled;
                    }
                })
                .build(k)
                .key("net_sw_gamepad"),
        ),
        setting_row(
            k,
            t,
            "Presse-papiers (ZCCB + ZCC2 ≤ 64 Ko)",
            Some("Synchronisation bidirectionnelle du texte UTF-8 et fichiers glissés-déposés (ZCFT)"),
            Switch::new(s.net_clipboard_enabled)
                .label("Presse-papiers")
                .hide_label()
                .disabled(running)
                .on_toggle(|s: &mut AppState| {
                    if !s.net_stats.running {
                        s.net_clipboard_enabled = !s.net_clipboard_enabled;
                    }
                })
                .build(k)
                .key("net_sw_clipboard"),
        ),
    ];

    if s.net_role == NetRole::Receiver {
        input_rows.push(setting_row(
            k,
            t,
            "Plein écran au lancement",
            Some("Ouvre immédiatement la fenêtre en mode sans bordure / plein écran"),
            Switch::new(s.net_fullscreen)
                .label("Plein écran")
                .hide_label()
                .disabled(running)
                .on_toggle(|s: &mut AppState| {
                    if !s.net_stats.running {
                        s.net_fullscreen = !s.net_fullscreen;
                    }
                })
                .build(k)
                .key("net_sw_fullscreen"),
        ));

        if s.net_input_enabled {
            let mut mouse_seg = SegmentedControl::new(
                &["Absolu", "Relatif (FPS)"],
                Some(if s.net_mouse_relative { 1 } else { 0 }),
            )
            .label("Mode souris")
            .fit();
            if running {
                mouse_seg = mouse_seg
                    .segment_state(0, State::Disabled)
                    .segment_state(1, State::Disabled);
            } else {
                mouse_seg = mouse_seg.on_pick(|s: &mut AppState, idx, _| {
                    if !s.net_stats.running {
                        s.net_mouse_relative = idx == 1;
                    }
                });
            }
            input_rows.push(setting_row(
                k,
                t,
                "Mode souris",
                Some("Absolu pour le bureau, relatif pour les jeux 3D/FPS"),
                mouse_seg.build(k).key("net_mouse_mode_seg"),
            ));

            let sens_idx = if s.mouse_sens < 0.75 {
                0
            } else if s.mouse_sens < 1.25 {
                1
            } else if s.mouse_sens < 1.75 {
                2
            } else {
                3
            };
            let mut sens_seg =
                SegmentedControl::new(&["0.5×", "1.0×", "1.5×", "2.0×"], Some(sens_idx))
                    .label("Sensibilité souris")
                    .fit();
            if running {
                for i in 0..4 {
                    sens_seg = sens_seg.segment_state(i, State::Disabled);
                }
            } else {
                sens_seg = sens_seg.on_pick(|s: &mut AppState, idx, _| {
                    if !s.net_stats.running {
                        s.mouse_sens = match idx {
                            0 => 0.5,
                            2 => 1.5,
                            3 => 2.0,
                            _ => 1.0,
                        };
                    }
                });
            }
            input_rows.push(setting_row(
                k,
                t,
                "Sensibilité souris relative",
                Some("Multiplicateur appliqué aux déplacements FPS verrouillés"),
                sens_seg.build(k).key("periph_sens_seg"),
            ));
            input_rows.push(setting_row(
                k,
                t,
                "Mode immersif (Touche Win & Alt+Tab)",
                Some("Capture les raccourcis système Windows tant que la fenêtre a le focus (Ctrl+Alt+Shift+I)"),
                Switch::new(s.immersive_mode)
                    .label("Mode immersif")
                    .hide_label()
                    .disabled(running)
                    .on_toggle(|s: &mut AppState| {
                        if !s.net_stats.running {
                            s.immersive_mode = !s.immersive_mode;
                        }
                    })
                    .build(k)
                    .key("periph_sw_immersive"),
            ));
            input_rows.push(setting_row(
                k,
                t,
                "Texte Unicode / IME (accents & UTF-16)",
                Some("Transmet directement les accents, symboles et caractères IME sans conflit de disposition"),
                Switch::new(s.unicode_ime)
                    .label("Unicode / IME")
                    .hide_label()
                    .disabled(running)
                    .on_toggle(|s: &mut AppState| {
                        if !s.net_stats.running {
                            s.unicode_ime = !s.unicode_ime;
                        }
                    })
                    .build(k)
                    .key("periph_sw_unicode"),
            ));
            input_rows.push(setting_row(
                k,
                t,
                "Défilement naturel",
                Some("Inverse le sens vertical et horizontal de la molette / trackpad"),
                Switch::new(s.natural_scroll)
                    .label("Défilement naturel")
                    .hide_label()
                    .disabled(running)
                    .on_toggle(|s: &mut AppState| {
                        if !s.net_stats.running {
                            s.natural_scroll = !s.natural_scroll;
                        }
                    })
                    .build(k)
                    .key("periph_sw_natscroll"),
            ));
            input_rows.push(setting_row(
                k,
                t,
                "Inverser Ctrl ↔ Win / Meta",
                Some("Pratique entre claviers macOS et PC Windows"),
                Switch::new(s.swap_meta_ctrl)
                    .label("Inverser Ctrl/Meta")
                    .hide_label()
                    .disabled(running)
                    .on_toggle(|s: &mut AppState| {
                        if !s.net_stats.running {
                            s.swap_meta_ctrl = !s.swap_meta_ctrl;
                        }
                    })
                    .build(k)
                    .key("periph_sw_swapmeta"),
            ));
        }

        input_rows.push(setting_row(
            k,
            t,
            "Raccourcis fenêtre",
            Some("Plein écran, souris FPS, mode immersif et fermeture rapide"),
            row()
                .min_w(0.0)
                .shrink()
                .flex_wrap()
                .center_y()
                .gap(10.0)
                .child(Keybind::new(&["F11"]).build(k))
                .child(Keybind::new(&["Ctrl", "Alt", "Shift", "M"]).build(k))
                .child(Keybind::new(&["Ctrl", "Alt", "Shift", "I"]).build(k))
                .child(Keybind::new(&["Ctrl", "Alt", "Shift", "Q"]).build(k)),
        ));
    }

    let inputs_trailing = row()
        .min_w(0.0)
        .shrink()
        .flex_wrap()
        .center_y()
        .gap(10.0)
        .child(
            text(hw_summary)
                .min_w(0.0)
                .shrink()
                .wrap()
                .font(k.ty.small)
                .color(t.text_muted),
        )
        .child(
            Button::new(if s.devices_probing {
                "Détection..."
            } else {
                "Rafraîchir"
            })
            .icon(&icons::REFRESH)
            .variant(ButtonVariant::Outline)
            .control_size(ControlSize::Small)
            .disabled(s.devices_probing || running)
            .on_press(|s: &mut AppState| {
                s.devices_probing = true;
                probe_devices(true, s.tx.clone(), s.waker.clone());
            })
            .build(k)
            .key("btn_periph_refresh"),
        );

    let inputs_section = grouped_section(
        k,
        t,
        "net_periph_panel",
        Some("Entrées & Fenêtre"),
        Some(inputs_trailing),
        input_rows,
    );

    // 2. DISPLAY & AUDIO 48 kHz ROUTING
    let mut media_rows = vec![
        setting_row(
            k,
            t,
            "Audio système (Hôte → Client)",
            Some("Capture loopback stéréo IMA-ADPCM 48 kHz temps réel"),
            Switch::new(s.net_audio_enabled)
                .label("Audio système")
                .hide_label()
                .disabled(running)
                .on_toggle(|s: &mut AppState| {
                    if !s.net_stats.running {
                        s.net_audio_enabled = !s.net_audio_enabled;
                    }
                })
                .build(k)
                .key("net_sw_audio"),
        ),
        setting_row(
            k,
            t,
            "Microphone (Client → Hôte)",
            Some("Transmet le microphone du poste client vers l'hôte"),
            Switch::new(s.net_mic_enabled)
                .label("Microphone")
                .hide_label()
                .disabled(running)
                .on_toggle(|s: &mut AppState| {
                    if !s.net_stats.running {
                        s.net_mic_enabled = !s.net_mic_enabled;
                    }
                })
                .build(k)
                .key("net_sw_mic"),
        ),
    ];

    if s.net_role == NetRole::Sender {
        media_rows.push(setting_row(
            k,
            t,
            "Couper les haut-parleurs de l'hôte",
            Some("Rend l'hôte silencieux pendant le stream (restauré automatiquement à l'arrêt)"),
            Switch::new(s.mute_host)
                .label("Muet hôte")
                .hide_label()
                .disabled(running)
                .on_toggle(|s: &mut AppState| {
                    if !s.net_stats.running {
                        s.mute_host = !s.mute_host;
                    }
                })
                .build(k)
                .key("periph_sw_mute_host"),
        ));
        media_rows.push(device_stepper_row(
            k,
            t,
            "periph_display",
            "Écran capturé",
            display_label,
            running || disp_count <= 1,
            move |s| {
                if !s.net_stats.running && disp_count > 1 {
                    s.net_display_idx = if s.net_display_idx == 0 {
                        disp_count - 1
                    } else {
                        s.net_display_idx - 1
                    };
                }
            },
            move |s| {
                if !s.net_stats.running && disp_count > 1 {
                    s.net_display_idx = (s.net_display_idx + 1) % disp_count;
                }
            },
        ));
    }

    media_rows.push(device_stepper_row(
        k,
        t,
        "periph_audio_out",
        if s.net_role == NetRole::Sender {
            "Audio hôte (loopback / sortie)"
        } else {
            "Périphérique de lecture client"
        },
        audio_out_label,
        running || audio_out_count == 0,
        move |s| {
            if !s.net_stats.running && audio_out_count > 0 {
                let total = audio_out_count + 1;
                s.net_audio_out_idx = if s.net_audio_out_idx == 0 {
                    total - 1
                } else {
                    s.net_audio_out_idx - 1
                };
            }
        },
        move |s| {
            if !s.net_stats.running && audio_out_count > 0 {
                s.net_audio_out_idx = (s.net_audio_out_idx + 1) % (audio_out_count + 1);
            }
        },
    ));

    if s.net_mic_enabled {
        media_rows.push(setting_row(
            k,
            t,
            "Annulation d'écho acoustique (AEC)",
            Some("Filtre NLMS 64 taps clean-room pour éviter l'écho en chat vocal"),
            Switch::new(s.aec_enabled)
                .label("AEC NLMS")
                .hide_label()
                .disabled(running)
                .on_toggle(|s: &mut AppState| {
                    if !s.net_stats.running {
                        s.aec_enabled = !s.aec_enabled;
                    }
                })
                .build(k)
                .key("periph_sw_aec"),
        ));
        media_rows.push(device_stepper_row(
            k,
            t,
            "periph_audio_in",
            "Entrée microphone",
            audio_in_label,
            running || audio_in_count == 0,
            move |s| {
                if !s.net_stats.running && audio_in_count > 0 {
                    let total = audio_in_count + 1;
                    s.net_audio_in_idx = if s.net_audio_in_idx == 0 {
                        total - 1
                    } else {
                        s.net_audio_in_idx - 1
                    };
                }
            },
            move |s| {
                if !s.net_stats.running && audio_in_count > 0 {
                    s.net_audio_in_idx = (s.net_audio_in_idx + 1) % (audio_in_count + 1);
                }
            },
        ));
    }

    let media_section = grouped_section(
        k,
        t,
        "periph_audio_card",
        Some("Affichage & Audio 48 kHz"),
        None,
        media_rows,
    );

    col()
        .key("peripherals_view")
        .w_full()
        .min_w(0.0)
        .gap(20.0)
        .child(inputs_section)
        .child(media_section)
}

#[allow(clippy::too_many_arguments)]
fn device_stepper_row(
    k: &Kit,
    t: &UiTheme,
    key: &'static str,
    label: &str,
    value: String,
    disabled: bool,
    on_dec: impl Fn(&mut AppState) + 'static,
    on_inc: impl Fn(&mut AppState) + 'static,
) -> El {
    let controls = row()
        .min_w(0.0)
        .shrink()
        .center_y()
        .gap(8.0)
        .child(
            Button::new("−")
                .variant(ButtonVariant::Outline)
                .control_size(ControlSize::Small)
                .disabled(disabled)
                .on_press(on_dec)
                .build(k)
                .key("dec"),
        )
        .child(
            el().min_w(80.0)
                .max_w(240.0)
                .shrink()
                .center()
                .child(text(value).font(mono_tnum(k)).color(t.text_primary).truncate()),
        )
        .child(
            Button::new("+")
                .variant(ButtonVariant::Outline)
                .control_size(ControlSize::Small)
                .disabled(disabled)
                .on_press(on_inc)
                .build(k)
                .key("inc"),
        );

    setting_row(k, t, label, None, controls).key(key)
}
