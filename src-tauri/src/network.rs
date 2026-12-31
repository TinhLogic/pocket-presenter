use crate::i18n::Lang;
use get_if_addrs::{get_if_addrs, IfAddr};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
#[cfg(target_os = "macos")]
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkEndpoint {
    pub interface_name: String,
    pub label: String,
    pub address: String,
    pub url: String,
}

#[cfg(target_os = "macos")]
fn bonjour_local_hostname() -> Option<String> {
    static CACHED: OnceLock<Option<String>> = OnceLock::new();
    CACHED
        .get_or_init(|| {
            let output = std::process::Command::new("scutil")
                .args(["--get", "LocalHostName"])
                .output()
                .ok()?;
            if !output.status.success() {
                return None;
            }
            let raw = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let valid = !raw.is_empty()
                && raw
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-');
            valid.then(|| format!("{raw}.local"))
        })
        .clone()
}

#[cfg(not(target_os = "macos"))]
fn bonjour_local_hostname() -> Option<String> {
    None
}

fn should_skip_interface(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("awdl")
        || lower.starts_with("llw")
        || lower.starts_with("anpi")
        || lower.starts_with("anri")
        || lower.starts_with("gif")
        || lower.starts_with("stf")
}

pub fn classify_interface_label(
    iface_name: &str,
    ip_str: &str,
    lang: Lang,
) -> (&'static str, usize) {
    let lower = iface_name.to_ascii_lowercase();
    if lower.starts_with("bridge") {
        ("Hotspot / USB macOS", 0)
    } else if iface_name != "en0" && lower.starts_with("en") && ip_str.starts_with("172.20.10.") {
        // Dải IP mặc định của Điểm truy cập cá nhân qua cáp USB trên iPhone / iPad
        ("Hotspot USB (iPhone / iPad)", 0)
    } else if ip_str.starts_with("192.168.137.")
        || (lower.contains("wi-fi direct") && lower.contains("virtual"))
    {
        // Dải 192.168.137.x là dải mặc định của Mobile Hotspot trên Windows
        ("Hotspot Windows", 0)
    } else if iface_name == "en0" || lower.contains("wi-fi") || lower.contains("wlan") {
        (lang.net_main(), 1)
    } else if lower.starts_with("en") || lower.contains("ethernet") {
        (lang.net_lan(), 2)
    } else if lower.starts_with("utun") || lower.contains("vpn") || lower.contains("tap") {
        ("VPN / Tunnel", 3)
    } else {
        (lang.net_other(), 4)
    }
}

pub fn discover_network_endpoints(port: u16, protocol: &str, lang: Lang) -> Vec<NetworkEndpoint> {
    let Ok(ifaces) = get_if_addrs() else {
        return Vec::new();
    };

    let mut tagged_endpoints = Vec::new();
    for iface in ifaces {
        if iface.is_loopback() || should_skip_interface(&iface.name) {
            continue;
        }
        let IfAddr::V4(v4) = iface.addr else {
            continue;
        };
        let ip_str = v4.ip.to_string();
        if ip_str.starts_with("169.254.") {
            continue;
        }

        // Nhãn hiển thị không kèm tên card mạng (en0, bridge100...) để tránh lộ thông tin khi trình chiếu
        let (label_base, priority) = classify_interface_label(&iface.name, &ip_str, lang);

        tagged_endpoints.push((
            priority,
            NetworkEndpoint {
                interface_name: iface.name,
                label: label_base.to_string(),
                url: format!("{}://{}:{}", protocol, ip_str, port),
                address: ip_str,
            },
        ));
    }

    tagged_endpoints.sort_by_key(|(priority, _)| *priority);
    let mut endpoints: Vec<NetworkEndpoint> = tagged_endpoints.into_iter().map(|(_, ep)| ep).collect();

    // Đánh số các nhãn trùng (ví dụ 2 card LAN) để vẫn phân biệt được mà không lộ tên card mạng
    let mut seen: HashMap<String, usize> = HashMap::new();
    for ep in endpoints.iter_mut() {
        let count = seen.entry(ep.label.clone()).or_insert(0);
        *count += 1;
        if *count > 1 {
            ep.label = format!("{} {}", ep.label, count);
        }
    }

    // Bổ sung tên máy Bonjour (.local) trên macOS để icon Màn hình chính trên iPhone/iPad không bị
    // hỏng địa chỉ khi router cấp IP mới (chỉ thêm khi đã có ít nhất một mạng LAN/Wi-Fi đang nối).
    if !endpoints.is_empty() {
        if let Some(local_host) = bonjour_local_hostname() {
            endpoints.push(NetworkEndpoint {
                interface_name: "mdns".to_string(),
                label: lang.net_bonjour().to_string(),
                url: format!("{}://{}:{}", protocol, local_host, port),
                address: local_host,
            });
        }
    }

    endpoints
}
