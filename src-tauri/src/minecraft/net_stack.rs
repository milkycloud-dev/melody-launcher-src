use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};

pub const IPV4_MODE_ENV: &str = "NOTEBUNS_JVM_IPV4";
pub const PREFER_IPV4_FLAG: &str = "-Djava.net.preferIPv4Stack=true";

const ROUTE_LOOKUP_TARGET: SocketAddr =
    SocketAddr::new(IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)), 53);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ipv4Mode {
    Auto,
    ForceOn,
    ForceOff,
}

pub fn parse_ipv4_mode(raw: &str) -> Ipv4Mode {
    match raw.trim().to_ascii_lowercase().as_str() {
        "on" | "true" | "1" | "yes" | "force" => Ipv4Mode::ForceOn,
        "off" | "false" | "0" | "no" | "dual" => Ipv4Mode::ForceOff,
        _ => Ipv4Mode::Auto,
    }
}

pub fn configured_ipv4_mode(remote_setting: &str) -> Ipv4Mode {
    match std::env::var(IPV4_MODE_ENV) {
        Ok(raw) if !raw.trim().is_empty() => parse_ipv4_mode(&raw),
        _ => parse_ipv4_mode(remote_setting),
    }
}

pub fn ipv4_source_address_available() -> bool {
    let socket = match UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) {
        Ok(socket) => socket,
        Err(_) => return false,
    };
    if socket.connect(ROUTE_LOOKUP_TARGET).is_err() {
        return false;
    }
    match socket.local_addr().map(|addr| addr.ip()) {
        Ok(IpAddr::V4(local)) => {
            !local.is_unspecified() && !local.is_loopback() && !local.is_broadcast()
        }
        _ => false,
    }
}

pub fn decide_force_ipv4(mode: Ipv4Mode, ipv4_source_available: bool) -> bool {
    match mode {
        Ipv4Mode::ForceOn => true,
        Ipv4Mode::ForceOff => false,
        Ipv4Mode::Auto => ipv4_source_available,
    }
}

pub fn prefer_ipv4_flag(remote_setting: &str) -> Option<String> {
    let mode = configured_ipv4_mode(remote_setting);
    let available = match mode {
        Ipv4Mode::Auto => ipv4_source_address_available(),
        _ => false,
    };
    if decide_force_ipv4(mode, available) {
        Some(PREFER_IPV4_FLAG.to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_setting_means_auto() {
        assert_eq!(parse_ipv4_mode(""), Ipv4Mode::Auto);
        assert_eq!(parse_ipv4_mode("auto"), Ipv4Mode::Auto);
        assert_eq!(parse_ipv4_mode("  AUTO "), Ipv4Mode::Auto);
    }

    #[test]
    fn unknown_setting_falls_back_to_auto() {
        assert_eq!(parse_ipv4_mode("maybe"), Ipv4Mode::Auto);
        assert_eq!(parse_ipv4_mode("-Xmx4096m"), Ipv4Mode::Auto);
    }

    #[test]
    fn explicit_words_are_understood() {
        for raw in ["on", "true", "1", "yes", "FORCE"] {
            assert_eq!(parse_ipv4_mode(raw), Ipv4Mode::ForceOn, "{raw}");
        }
        for raw in ["off", "false", "0", "no", "Dual"] {
            assert_eq!(parse_ipv4_mode(raw), Ipv4Mode::ForceOff, "{raw}");
        }
    }

    #[test]
    fn auto_follows_the_route_probe() {
        assert!(decide_force_ipv4(Ipv4Mode::Auto, true));
        assert!(!decide_force_ipv4(Ipv4Mode::Auto, false));
    }

    #[test]
    fn forced_modes_ignore_the_route_probe() {
        assert!(decide_force_ipv4(Ipv4Mode::ForceOn, false));
        assert!(!decide_force_ipv4(Ipv4Mode::ForceOff, true));
    }

    #[test]
    fn machine_with_ipv4_keeps_the_flag() {
        assert!(ipv4_source_address_available());
        assert_eq!(
            prefer_ipv4_flag(""),
            Some(PREFER_IPV4_FLAG.to_string()),
            "на машине с IPv4 флаг обязан остаться"
        );
    }

    #[test]
    fn remote_switch_can_drop_the_flag() {
        assert_eq!(prefer_ipv4_flag("off"), None);
        assert_eq!(prefer_ipv4_flag("on"), Some(PREFER_IPV4_FLAG.to_string()));
    }
}
