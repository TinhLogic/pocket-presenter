use get_if_addrs::{get_if_addrs, IfAddr};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkEndpoint {
    pub interface_name: String,
    pub label: String,
    pub address: String,
    pub url: String,
}

fn should_skip_interface(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("awdl")
        || lower.starts_with("llw")
        || lower.starts_with("anpi")
        || lower.starts_with("gif")
        || lower.starts_with("stf")
}

pub fn discover_network_endpoints(port: u16, protocol: &str) -> Vec<NetworkEndpoint> {
    let Ok(ifaces) = get_if_addrs() else {
        return Vec::new();
    };

    let mut endpoints = Vec::new();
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

        let label = if iface.name.starts_with("bridge") {
            format!("Hotspot macOS ({})", iface.name)
        } else if iface.name == "en0" {
            "Wi-Fi / LAN chính (en0)".to_string()
        } else if iface.name.starts_with("en") {
            format!("Mạng LAN ({})", iface.name)
        } else if iface.name.starts_with("utun") {
            format!("VPN / Tunnel ({})", iface.name)
        } else {
            format!("Mạng nội bộ ({})", iface.name)
        };

        endpoints.push(NetworkEndpoint {
            interface_name: iface.name,
            label,
            url: format!("{}://{}:{}", protocol, ip_str, port),
            address: ip_str,
        });
    }

    endpoints.sort_by_key(|ep| {
        if ep.interface_name.starts_with("bridge") {
            0usize
        } else if ep.interface_name == "en0" {
            1usize
        } else if ep.interface_name.starts_with("en") {
            2usize
        } else {
            3usize
        }
    });

    endpoints
}
