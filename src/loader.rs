use anyhow::{Result, Context};
use regex::Regex;
use std::fs;
use std::path::Path;

pub async fn load_proxies(sources: &[String]) -> Result<Vec<String>> {
    let mut all_proxies = Vec::new();
    let re = Regex::new(r"\b\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}:\d{1,5}\b")?;

    for source in sources {
        let content = if source.starts_with("http") {
            reqwest::get(source)
                .await?
                .text()
                .await?
        } else {
            let path = Path::new(source);
            if path.exists() {
                fs::read_to_string(path).context(format!("Failed to read file: {}", source))?
            } else {
                continue;
            }
        };

        for cap in re.captures_iter(&content) {
            all_proxies.push(cap[0].to_string());
        }
    }

    all_proxies.sort();
    all_proxies.dedup();
    Ok(all_proxies)
}
