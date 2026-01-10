use serde::Serialize;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ProxyType {
    Http,
    Socks4,
    Socks5,
}

impl fmt::Display for ProxyType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProxyType::Http => write!(f, "HTTP"),
            ProxyType::Socks4 => write!(f, "SOCKS4"),
            ProxyType::Socks5 => write!(f, "SOCKS5"),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ProxyResult {
    pub addr: String,
    pub proxy_type: ProxyType,
    pub speed: f64,
    pub anonymity: Anonymity,
    pub country: String,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub enum Anonymity {
    Transparent,
    Elite,
    Unknown,
}

impl fmt::Display for Anonymity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Anonymity::Transparent => write!(f, "Transparent"),
            Anonymity::Elite => write!(f, "Elite"),
            Anonymity::Unknown => write!(f, "Unknown"),
        }
    }
}
