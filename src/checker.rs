use crate::models::{ProxyResult, ProxyType, Anonymity};
use anyhow::Result;
use reqwest::{Client, Proxy};
use std::time::{Duration, Instant};
use futures::future::select_ok;
use std::pin::Pin;
use std::future::Future;

#[derive(Clone)]
pub struct Checker {
    pub client: Client,
    pub timeout: Duration,
    pub test_url: String,
    pub real_ip: Option<String>,
}

impl Checker {
    pub fn new(timeout_secs: u64, test_url: String, real_ip: Option<String>) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(timeout_secs))
            .danger_accept_invalid_certs(true)
            .build()
            .unwrap();
        
        Self {
            client, // Note: This client is not used for proxy checks, but kept for non-proxy usage if needed
            timeout: Duration::from_secs(timeout_secs),
            test_url,
            real_ip,
        }
    }

    /// Checks a specific proxy protocol
    pub async fn check_proxy(&self, addr: &str, p_type: ProxyType) -> Result<ProxyResult> {
        let proxy_url = match p_type {
            ProxyType::Http => format!("http://{}", addr),
            ProxyType::Socks4 => format!("socks4h://{}", addr),
            ProxyType::Socks5 => format!("socks5h://{}", addr),
        };

        // Create a new client for this specific proxy
        // This is necessary because reqwest Proxy configuration is done at client build time
        let proxy = Proxy::all(&proxy_url)?;
        let proxy_client = Client::builder()
            .proxy(proxy)
            .timeout(self.timeout)
            .danger_accept_invalid_certs(true)
            .build()?;

        let start = Instant::now();
        let resp = proxy_client.get(&self.test_url).send().await?;
        
        if !resp.status().is_success() {
            return Err(anyhow::anyhow!("Status code: {}", resp.status()));
        }

        // Calculate speed before reading body (Time to First Byte + headers) works, 
        // but for full speed test we might want to read body.
        // Let's stick strictly to connection/header speed for "latency".
        let speed = start.elapsed().as_secs_f64();
        
        let body = resp.text().await?;

        // Determine Anonymity
        let mut anonymity = Anonymity::Unknown;
        if let Some(ref real) = self.real_ip {
            if body.contains(real) {
                anonymity = Anonymity::Transparent;
            } else {
                anonymity = Anonymity::Elite; 
            }
        }

        // Fetch country info with a strict short timeout to avoid stalling
        // We use the SAME proxy to check country logic (if we want to verify the proxy sees the right country)
        // OR we can use the local IP to query a database? No, must check what the *proxy* IP is located as.
        // We query an IP API *through* the proxy?
        // Actually, `freeipapi.com` returns info about the requester IP.
        // So we should call it *through the proxy* to see where the proxy is located.
        // The original code did: `proxy_client.get(...)`. Yes.
        
        let mut country = "Unknown".to_string();
        
        // Use a shorter timeout for GeoIP (e.g., 3 seconds)
        let geo_timeout = Duration::from_secs(3);
        
        // We parse the IP from the addr (remove port) for the URL query?
        // Actually freeipapi returns info for the IP that calls it if no IP specified?
        // Or we specify the IP?
        // The original code manually extracted IP: `addr.split(':').next()`.
        // And called `https://freeipapi.com/api/json/{ip}`.
        // This request doesn't NEED to go through the proxy if we know the proxy IP.
        // Doing it directly is FASTER and MORE RELIABLE.
        // The PROXY IP is `addr` (host part).
        // If we retrieve it directly (no proxy), we avoid the proxy latency for this metadata step.
        // Wait, if the proxy is e.g. a residential proxy, the exit IP might be different?
        // But for a proxy list, usually header IP = exit IP.
        // Let's use the main `self.client` (no proxy) to check the GeoIP of the proxy IP.
        
        let ip_only = addr.split(':').next().unwrap_or(addr);
        let geo_url = format!("https://freeipapi.com/api/json/{}", ip_only);
        
        // We use self.client (direct connection) which is much faster/reliable.
        if let Ok(c_resp) = self.client.get(&geo_url)
            .timeout(geo_timeout)
            .send()
            .await 
        {
            if let Ok(json) = c_resp.json::<serde_json::Value>().await {
                if let Some(c_name) = json["countryName"].as_str() {
                    country = c_name.to_string();
                }
            }
        }

        Ok(ProxyResult {
            addr: addr.to_string(),
            proxy_type: p_type,
            speed,
            anonymity,
            country,
        })
    }

    /// Checks the address against all 3 protocols in parallel.
    /// Returns the result of the *fastest successful* protocol.
    /// If all fail, returns None.
    pub async fn check_addr(&self, addr: String) -> Option<ProxyResult> {
        // We use an array of futures to avoid heap allocation where possible, 
        // but select_ok works with iterables.
        let mut futures = Vec::with_capacity(3);
        
        for &p_type in &[ProxyType::Http, ProxyType::Socks5, ProxyType::Socks4] {
             let checker = self.clone();
             let a = addr.clone();
             // We can avoid Box::pin if we use a different approach, but select_ok requires Unpin or Box.
             // Box::pin is fine for 3 items.
             futures.push(Box::pin(async move {
                 checker.check_proxy(&a, p_type).await
             }) as Pin<Box<dyn Future<Output = Result<ProxyResult>> + Send>>);
        }
        
        match select_ok(futures).await {
            Ok((res, _)) => Some(res),
            Err(_) => None, 
        }
    }
}

