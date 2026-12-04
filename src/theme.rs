use rune::{
    Color, El, Family, LineCap, Shape, TextStyle, canvas, col, el, oklch, oklcha, row, text,
};
use rune_kit::Kit;

#[derive(Clone, Copy, Debug)]
pub struct UiTheme {
    pub canvas: Color,
    pub rail: Color,
    pub surface: Color,
    pub surface_hover: Color,
    pub nav_active: Color,
    pub inset: Color,
    pub border: Color,
    pub divider: Color,

    pub accent: Color,
    pub accent_soft: Color,
    pub ok: Color,
    pub warn: Color,
    pub danger: Color,

    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
}

impl UiTheme {
    pub fn for_mode(dark: bool) -> Self {
        if dark {
            Self {
                canvas: oklch(0.165, 0.004, 75.0),
                rail: oklch(0.138, 0.004, 75.0),
                surface: oklch(0.198, 0.004, 75.0),
                surface_hover: oklch(0.232, 0.005, 75.0),
                nav_active: oklch(0.235, 0.005, 75.0),
                inset: oklch(0.152, 0.004, 75.0),
                border: oklcha(0.95, 0.005, 80.0, 0.09),
                divider: oklcha(0.95, 0.005, 80.0, 0.065),

                accent: oklch(0.66, 0.185, 36.0),
                accent_soft: oklcha(0.66, 0.185, 36.0, 0.13),
                ok: oklch(0.72, 0.14, 152.0),
                warn: oklch(0.78, 0.14, 76.0),
                danger: oklch(0.64, 0.19, 25.0),

                text_primary: oklch(0.935, 0.005, 80.0),
                text_secondary: oklch(0.71, 0.008, 78.0),
                text_muted: oklch(0.54, 0.008, 76.0),
            }
        } else {
            Self {
                canvas: oklch(0.966, 0.005, 85.0),
                rail: oklch(0.938, 0.006, 85.0),
                surface: oklch(0.996, 0.002, 85.0),
                surface_hover: oklch(0.955, 0.005, 85.0),
                nav_active: oklch(0.996, 0.002, 85.0),
                inset: oklch(0.948, 0.006, 85.0),
                border: oklcha(0.20, 0.01, 75.0, 0.11),
                divider: oklcha(0.20, 0.01, 75.0, 0.075),

                accent: oklch(0.55, 0.195, 34.0),
                accent_soft: oklcha(0.55, 0.195, 34.0, 0.11),
                ok: oklch(0.50, 0.14, 152.0),
                warn: oklch(0.58, 0.15, 72.0),
                danger: oklch(0.54, 0.20, 24.0),

                text_primary: oklch(0.18, 0.008, 75.0),
                text_secondary: oklch(0.40, 0.010, 75.0),
                text_muted: oklch(0.55, 0.008, 75.0),
            }
        }
    }
}

pub fn studio_kit(dark: bool) -> Kit {
    let base = rune_theme_opencode::kit(dark).clone();
    let t = UiTheme::for_mode(dark);
    let mut c = base.c;
    c.page = t.canvas;
    c.bg_base = t.surface;
    c.bg_deep = t.rail;
    c.bg_accent = t.accent;
    c.bg_icon_button_contrast = t.accent;
    c.submit_fg = Color::WHITE;
    c.submit_icon = Color::WHITE;
    c.submit_highlight = oklcha(1.0, 0.0, 0.0, 0.18);
    c.submit_hover = oklcha(0.0, 0.0, 0.0, 0.10);
    c.border_active = t.accent;
    c.border_focus = t.accent.alpha(0.75);
    c.text_accent = t.accent;
    c.icon_accent = t.accent;
    c.border_base = t.border;
    c.border_muted = t.divider;
    c.text_base = t.text_primary;
    c.text_muted = t.text_secondary;
    c.text_faint = t.text_muted;
    Kit { c, ..base }
}

pub fn wordmark_style(k: &Kit) -> TextStyle {
    TextStyle {
        size: 13.5,
        weight: 600.0,
        line_height: 18.0,
        tracking: -0.2,
        ..k.ty.body_medium
    }
}

pub fn section_label(k: &Kit) -> TextStyle {
    TextStyle {
        size: 12.0,
        weight: 550.0,
        line_height: 16.0,
        tracking: 0.0,
        ..k.ty.small_medium
    }
}

pub fn row_title(k: &Kit) -> TextStyle {
    TextStyle {
        size: 13.5,
        weight: 500.0,
        line_height: 18.0,
        tracking: -0.1,
        ..k.ty.ui_medium
    }
}

pub fn metric_num(k: &Kit) -> TextStyle {
    TextStyle {
        size: 22.0,
        weight: 600.0,
        line_height: 26.0,
        tracking: -0.4,
        features: "'tnum' 1",
        ..k.ty.body_medium
    }
}

pub fn mono_tnum(k: &Kit) -> TextStyle {
    TextStyle {
        family: Family::Mono,
        features: "'tnum' 1",
        ..k.ty.mono
    }
}

pub fn flat_dot(color: Color, filled: bool) -> El {
    let base = el().size(7.0, 7.0).radius(3.5);
    if filled {
        base.fill(color)
    } else {
        base.border(1.5, color)
    }
}

pub fn grouped_section(
    k: &Kit,
    t: &UiTheme,
    key: &'static str,
    title: Option<&str>,
    trailing: Option<El>,
    rows: Vec<El>,
) -> El {
    let mut box_el = col()
        .w_full()
        .min_w(0.0)
        .radius(10.0)
        .clip_rounded(10.0)
        .fill(t.surface)
        .border(1.0, t.border);

    let count = rows.len();
    for (i, r) in rows.into_iter().enumerate() {
        box_el = box_el.child(r);
        if i + 1 < count {
            box_el = box_el.child(el().w_full().h(1.0).fill(t.divider));
        }
    }

    let mut wrap = col().key(key).w_full().min_w(0.0).gap(8.0);
    if title.is_some() || trailing.is_some() {
        let mut hdr = row()
            .w_full()
            .min_w(0.0)
            .center_y()
            .justify_between()
            .flex_wrap()
            .gap(10.0)
            .px(4.0);
        if let Some(title_str) = title {
            hdr = hdr.child(
                text(title_str.to_owned())
                    .font(section_label(k))
                    .color(t.text_muted),
            );
        } else {
            hdr = hdr.child(el().grow(1.0));
        }
        if let Some(tr) = trailing {
            hdr = hdr.child(tr);
        }
        wrap = wrap.child(hdr);
    }

    wrap.child(box_el)
}

pub fn setting_row(
    k: &Kit,
    t: &UiTheme,
    label: &str,
    desc: Option<&str>,
    control: El,
) -> El {
    let left = col()
        .min_w(140.0)
        .shrink()
        .grow(1.0)
        .gap(2.0)
        .child(
            text(label.to_owned())
                .font(row_title(k))
                .color(t.text_primary)
                .wrap(),
        )
        .children(desc.map(|d| text(d.to_owned()).font(k.ty.small).color(t.text_muted).wrap()));

    row()
        .w_full()
        .min_w(0.0)
        .min_h(46.0)
        .px(14.0)
        .py(10.0)
        .center_y()
        .justify_between()
        .flex_wrap()
        .gap(12.0)
        .child(left)
        .child(control)
}

pub fn signal_trace(
    samples: &[f64],
    stroke: Color,
    fill_tint: Color,
    grid_color: Color,
    w: f32,
    h: f32,
) -> El {
    let baseline = Shape::new().line([0.0, h - 1.0], [w, h - 1.0], 1.0, LineCap::Butt, grid_color);
    let shape = if samples.len() >= 2 {
        let max_v = samples.iter().copied().fold(0.0_f64, f64::max).max(1e-3);
        let min_v = samples.iter().copied().fold(f64::MAX, f64::min).min(max_v * 0.8);
        let span = (max_v - min_v * 0.5).max(1e-3);
        let base = min_v * 0.5;
        let pad_top = 4.0_f32;
        let pad_bot = 3.0_f32;
        let usable_h = (h - pad_top - pad_bot).max(4.0);
        let n = samples.len();
        let pts: Vec<[f32; 2]> = samples
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let x = (i as f32 / (n - 1) as f32) * w;
                let frac = ((v - base) / span).clamp(0.0, 1.0) as f32;
                let y = pad_top + (1.0 - frac) * usable_h;
                [x, y]
            })
            .collect();
        let mut poly_fill = Vec::with_capacity(pts.len() + 2);
        poly_fill.push([0.0, h]);
        poly_fill.extend_from_slice(&pts);
        poly_fill.push([w, h]);
        baseline.fill(poly_fill, fill_tint).stroke(pts, 1.6, stroke)
    } else {
        baseline.line(
            [0.0, h * 0.65],
            [w, h * 0.65],
            1.0,
            LineCap::Butt,
            stroke.alpha(0.30),
        )
    };

    canvas(shape.view_box(w, h))
        .w_full()
        .h(h)
        .clip_rounded(2.0)
}
