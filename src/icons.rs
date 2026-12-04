use rune::Icon;

pub static BRAND_Z: Icon = Icon {
    name: "zc-brand-z",
    view: 16.0,
    body: r#"<path d="M3 3.5H13L4 12.5H13" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"/><circle cx="13" cy="3.5" r="1.3" fill="currentColor"/>"#,
};

pub static PLAY: Icon = Icon {
    name: "zc-play",
    view: 16.0,
    body: r#"<path d="M4.5 3.1L12.7 8L4.5 12.9V3.1Z" fill="currentColor" stroke="currentColor" stroke-width="1.1" stroke-linejoin="round"/>"#,
};

pub static STOP: Icon = Icon {
    name: "zc-stop",
    view: 16.0,
    body: r#"<rect x="3.75" y="3.75" width="8.5" height="8.5" rx="1.5" fill="currentColor"/>"#,
};

pub static RADAR: Icon = Icon {
    name: "zc-radar",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="6" stroke="currentColor" stroke-width="1.3"/><circle cx="8" cy="8" r="3" stroke="currentColor" stroke-width="1.2" opacity="0.75"/><path d="M8 8L12.2 3.8" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/><circle cx="8" cy="8" r="1.2" fill="currentColor"/>"#,
};

pub static SLIDERS: Icon = Icon {
    name: "zc-sliders",
    view: 16.0,
    body: r#"<path d="M2.5 4.5H13.5M2.5 8H13.5M2.5 11.5H13.5" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/><circle cx="5.5" cy="4.5" r="1.5" fill="currentColor"/><circle cx="10.5" cy="8" r="1.5" fill="currentColor"/><circle cx="6.5" cy="11.5" r="1.5" fill="currentColor"/>"#,
};

pub static GAMEPAD: Icon = Icon {
    name: "zc-gamepad",
    view: 16.0,
    body: r#"<rect x="1.75" y="4.5" width="12.5" height="7" rx="3" stroke="currentColor" stroke-width="1.3"/><path d="M4.25 8H6.75M5.5 6.75V9.25" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/><circle cx="10.2" cy="7.2" r="0.85" fill="currentColor"/><circle cx="11.8" cy="8.8" r="0.85" fill="currentColor"/>"#,
};

pub static ACTIVITY: Icon = Icon {
    name: "zc-activity",
    view: 16.0,
    body: r#"<path d="M1.75 8.5H4.2L6.1 3.5L9.5 12.5L11.6 7.5H14.25" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static REFRESH: Icon = Icon {
    name: "zc-refresh",
    view: 16.0,
    body: r#"<path d="M13 8A5 5 0 1 1 11.4 4.35L13 5.75" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round"/><path d="M13 2.75V5.75H10" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static SUN: Icon = Icon {
    name: "zc-sun",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="2.75" stroke="currentColor" stroke-width="1.3"/><path d="M8 1.75V3M8 13V14.25M1.75 8H3M13 8H14.25M3.6 3.6L4.5 4.5M11.5 11.5L12.4 12.4M12.4 3.6L11.5 4.5M4.5 11.5L3.6 12.4" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#,
};

pub static MOON: Icon = Icon {
    name: "zc-moon",
    view: 16.0,
    body: r#"<path d="M12.75 9.8A5.25 5.25 0 0 1 6.2 3.25A5.5 5.5 0 1 0 12.75 9.8Z" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round"/>"#,
};

pub static HOST: Icon = Icon {
    name: "zc-host",
    view: 16.0,
    body: r#"<rect x="2.25" y="2.5" width="11.5" height="4.5" rx="1.2" stroke="currentColor" stroke-width="1.3"/><rect x="2.25" y="9" width="11.5" height="4.5" rx="1.2" stroke="currentColor" stroke-width="1.3"/><circle cx="4.6" cy="4.75" r="0.85" fill="currentColor"/><circle cx="4.6" cy="11.25" r="0.85" fill="currentColor"/>"#,
};
