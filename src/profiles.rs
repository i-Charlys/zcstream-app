use std::io::ErrorKind;
use std::net::{SocketAddr, UdpSocket};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedHost {
    pub name: String,
    pub role_sender: bool,
    pub use_zpsync: bool,
    pub host: String,
    pub port: u16,
    pub zp_secret: String,
    pub codec: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate_mbps: u32,
    pub fec_shards: u8,
    pub mouse_relative: bool,
    pub fullscreen: bool,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveredHost {
    pub name: String,
    pub ip: String,
    pub os_arch: String,
    pub codec: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub port: u16,
}

fn sanitize_tsv(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\t' | '\n' | '\r' => ' ',
            _ => c,
        })
        .collect::<String>()
        .trim()
        .to_owned()
}

pub fn serialize_hosts(hosts: &[SavedHost]) -> String {
    let mut out = String::from("# zcstream-hosts-v1\n");
    for h in hosts {
        let row = [
            sanitize_tsv(&h.name),
            if h.role_sender { "1" } else { "0" }.to_owned(),
            if h.use_zpsync { "1" } else { "0" }.to_owned(),
            sanitize_tsv(&h.host),
            h.port.to_string(),
            sanitize_tsv(&h.zp_secret),
            sanitize_tsv(&h.codec),
            h.width.to_string(),
            h.height.to_string(),
            h.fps.to_string(),
            h.bitrate_mbps.to_string(),
            h.fec_shards.to_string(),
            if h.mouse_relative { "1" } else { "0" }.to_owned(),
            if h.fullscreen { "1" } else { "0" }.to_owned(),
            if h.clipboard { "1" } else { "0" }.to_owned(),
        ];
        out.push_str(&row.join("\t"));
        out.push('\n');
    }
    out
}

pub fn deserialize_hosts(raw: &str) -> Vec<SavedHost> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = t.split('\t').collect();
        if cols.len() < 15 {
            continue;
        }
        let name = cols[0].trim();
        if name.is_empty() {
            continue;
        }
        out.push(SavedHost {
            name: name.to_owned(),
            role_sender: cols[1] == "1",
            use_zpsync: cols[2] == "1",
            host: cols[3].trim().to_owned(),
            port: cols[4]
                .trim()
                .parse::<u16>()
                .ok()
                .filter(|&p| p > 0)
                .unwrap_or(9900),
            zp_secret: cols[5].trim().to_owned(),
            codec: cols[6].trim().to_owned(),
            width: cols[7]
                .trim()
                .parse::<u32>()
                .unwrap_or(1920)
                .clamp(64, 7680),
            height: cols[8]
                .trim()
                .parse::<u32>()
                .unwrap_or(1080)
                .clamp(64, 4320),
            fps: cols[9].trim().parse::<u32>().unwrap_or(120).clamp(1, 1000),
            bitrate_mbps: cols[10].trim().parse::<u32>().unwrap_or(0).min(1000),
            fec_shards: cols[11].trim().parse::<u8>().unwrap_or(1).min(4),
            mouse_relative: cols[12] == "1",
            fullscreen: cols[13] == "1",
            clipboard: cols[14] == "1",
        });
    }
    out
}

pub fn saved_hosts_path() -> PathBuf {
    if let Some(dir) = std::env::var_os("ZCSTREAM_CONFIG_DIR") {
        return PathBuf::from(dir).join("hosts.tsv");
    }
    #[cfg(windows)]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata).join("zcstream").join("hosts.tsv");
        }
    }
    #[cfg(not(windows))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            return PathBuf::from(xdg).join("zcstream").join("hosts.tsv");
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join(".config")
                .join("zcstream")
                .join("hosts.tsv");
        }
    }
    PathBuf::from(".zcstream_hosts.tsv")
}

pub fn load_saved_hosts() -> Vec<SavedHost> {
    let path = saved_hosts_path();
    match std::fs::read_to_string(path) {
        Ok(raw) => deserialize_hosts(&raw),
        Err(_) => Vec::new(),
    }
}

pub fn save_saved_hosts(hosts: &[SavedHost]) -> Result<(), String> {
    let path = saved_hosts_path();
    if let Some(parent) = path.parent()
        && let Err(e) = std::fs::create_dir_all(parent)
    {
        return Err(format!("Impossible de créer {}: {e}", parent.display()));
    }
    std::fs::write(&path, serialize_hosts(hosts))
        .map_err(|e| format!("Échec écriture {}: {e}", path.display()))
}

pub fn parse_beacon_response(ip: &str, payload: &str) -> Option<DiscoveredHost> {
    let parts: Vec<&str> = payload.trim().split('|').collect();
    if parts.len() < 8 || parts[0] != "ZCHOST" {
        return None;
    }
    Some(DiscoveredHost {
        name: parts[1].trim().to_owned(),
        ip: ip.to_owned(),
        os_arch: parts[2].trim().to_owned(),
        codec: parts[3].trim().to_owned(),
        width: parts[4].trim().parse().unwrap_or(1920),
        height: parts[5].trim().parse().unwrap_or(1080),
        fps: parts[6].trim().parse().unwrap_or(120),
        port: parts[7].trim().parse().unwrap_or(9900),
    })
}

pub fn discover_lan_hosts(ctrl_port: u16) -> Vec<DiscoveredHost> {
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else {
        return Vec::new();
    };
    let _ = sock.set_broadcast(true);
    let _ = sock.set_read_timeout(Some(Duration::from_millis(80)));

    let targets = [
        SocketAddr::from(([255, 255, 255, 255], ctrl_port)),
        SocketAddr::from(([127, 0, 0, 1], ctrl_port)),
    ];
    for addr in targets {
        let _ = sock.send_to(b"ZCDISC?", addr);
    }

    let deadline = Instant::now() + Duration::from_millis(350);
    let mut found: Vec<DiscoveredHost> = Vec::new();
    let mut buf = [0_u8; 512];
    while Instant::now() < deadline {
        match sock.recv_from(&mut buf) {
            Ok((n, src)) => {
                if let Ok(txt) = std::str::from_utf8(&buf[..n]) {
                    let ip = src.ip().to_string();
                    if let Some(host) = parse_beacon_response(&ip, txt)
                        && !found.iter().any(|h| h.ip == host.ip && h.port == host.port)
                    {
                        found.push(host);
                    }
                }
            }
            Err(e) => {
                // On Windows, ICMP Port Unreachable from 127.0.0.1 causes immediate ECONNRESET;
                // yield briefly so the listen loop does not busy-spin before deadline.
                if e.kind() != ErrorKind::TimedOut && e.kind() != ErrorKind::WouldBlock {
                    std::thread::sleep(Duration::from_millis(12));
                }
            }
        }
    }
    found
}

fn fill_csprng_bytes(out: &mut [u8; 8]) -> bool {
    #[cfg(windows)]
    {
        #[link(name = "advapi32")]
        unsafe extern "system" {
            fn SystemFunction036(buf: *mut u8, len: u32) -> u8;
        }
        // SAFETY: `out` points to 8 valid writable bytes matching `len`.
        unsafe { SystemFunction036(out.as_mut_ptr(), out.len() as u32) != 0 }
    }
    #[cfg(unix)]
    {
        use std::io::Read;
        std::fs::File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(out))
            .is_ok()
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = out;
        false
    }
}

pub fn generate_invite_code() -> String {
    const ALPHABET: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
    let mut raw = [0u8; 8];
    if !fill_csprng_bytes(&mut raw) {
        use std::collections::hash_map::RandomState;
        use std::hash::BuildHasher;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let h1 = RandomState::new().hash_one((nanos, std::process::id()));
        let mut x = h1 ^ (nanos as u64) ^ 0xD1B5_4A32_D192_ED03;
        for byte in &mut raw {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *byte = (x >> 24) as u8;
        }
    }
    let mut chars = [b'Z'; 8];
    for (c, b) in chars.iter_mut().zip(raw.iter()) {
        *c = ALPHABET[(*b & 31) as usize];
    }
    let a = std::str::from_utf8(&chars[0..4]).unwrap_or("ZC24");
    let b = std::str::from_utf8(&chars[4..8]).unwrap_or("P2PX");
    format!("zc-{a}-{b}")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedInvite {
    pub secret: String,
    pub codec: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<u32>,
}

pub fn format_invite_link(code: &str, codec: &str, width: u32, height: u32, fps: u32) -> String {
    let clean: String = code
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '&')
        .collect();
    format!("zcstream://join?code={clean}&codec={codec}&w={width}&h={height}&fps={fps}")
}

pub fn parse_invite_input(raw: &str) -> Option<ParsedInvite> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    if let Some(rest) = t.strip_prefix("zcstream://") {
        let query = rest.split_once('?').map(|(_, q)| q).unwrap_or(rest);
        let mut out = ParsedInvite {
            secret: String::new(),
            codec: None,
            width: None,
            height: None,
            fps: None,
        };
        for pair in query.split('&') {
            let Some((k, v)) = pair.split_once('=') else {
                continue;
            };
            let val = v.trim();
            if val.is_empty() {
                continue;
            }
            match k.trim() {
                "code" | "secret" => out.secret = val.to_owned(),
                "codec" => out.codec = Some(val.to_ascii_lowercase()),
                "w" | "width" => out.width = val.parse::<u32>().ok().map(|n| n.clamp(64, 7680)),
                "h" | "height" => out.height = val.parse::<u32>().ok().map(|n| n.clamp(64, 4320)),
                "fps" => out.fps = val.parse::<u32>().ok().map(|n| n.clamp(1, 1000)),
                _ => {}
            }
        }
        if out.secret.is_empty() {
            None
        } else {
            Some(out)
        }
    } else {
        Some(ParsedInvite {
            secret: t.to_owned(),
            codec: None,
            width: None,
            height: None,
            fps: None,
        })
    }
}
