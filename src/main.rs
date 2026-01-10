mod models;
mod loader;
mod checker;

use crate::models::{ProxyType, ProxyResult};
use crate::checker::Checker;
use clap::Parser;
use colored::*;
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use std::sync::Arc;
use std::fs::File;
use std::io::Write;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Proxy sources (comma separated list of files or URLs)
    #[arg(short, long, value_parser, num_args = 1.., value_delimiter = ',')]
    sources: Vec<String>,

    /// Timeout in seconds
    #[arg(short, long, default_value_t = 10)]
    timeout: u64,

    /// Max concurrent checks
    #[arg(short = 'c', long, default_value_t = 200)]
    threads: usize,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Args::parse();

    print_banner();

    if args.sources.is_empty() {
        println!("{}", "Error: No sources provided. Use --sources <path or url>".red());
        return Ok(());
    }

    println!("{} Loading proxies from {} sources...", "➜".blue(), args.sources.len());
    let proxies = loader::load_proxies(&args.sources).await?;
    println!("{} Found {} unique proxies.", "✔".green(), proxies.len());

    // Get real IP for anonymity check
    println!("{} Detecting real IP...", "➜".blue());
    let real_ip = if let Ok(resp) = reqwest::get("https://api.ipify.org").await {
        resp.text().await.ok().map(|t| t.trim().to_string())
    } else {
        None
    };
    
    if let Some(ref ip) = real_ip {
        println!("{} Real IP: {}", "✔".green(), ip);
    } else {
        println!("{}", "⚠ Could not detect real IP. Anonymity check will be limited.".yellow());
    }

    let checker = Arc::new(Checker::new(args.timeout, "https://api.ipify.org".to_string(), real_ip));
    // No explicit Semaphore needed, buffer_unordered handles concurrency limit!
    let mp = MultiProgress::new();
    
    let pb = mp.add(ProgressBar::new(proxies.len() as u64));
    pb.set_style(ProgressStyle::default_bar()
        .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta}) {msg}")?
        .progress_chars("#>-"));

    use futures::StreamExt; // Ensure StreamExt is imported

    let working: Vec<ProxyResult> = futures::stream::iter(proxies)
        .map(|addr| {
            let checker = Arc::clone(&checker);
            let pb = pb.clone();
            async move {
                let result = checker.check_addr(addr).await;
                pb.inc(1);
                if let Some(ref res) = result {
                    pb.set_message(format!("Found: {}", res.addr));
                }
                result
            }
        })
        .buffer_unordered(args.threads)
        .filter_map(|res| async move { res })
        .collect()
        .await;

    pb.finish_with_message("Done!");

    save_results(&working)?;

    println!("\n{}", "Summary:".bold());
    println!("{} Total Checked: {}", "➜".blue(), pb.length().unwrap_or(0));
    println!("{} Working: {}", "✔".green(), working.len());
    println!("{} Results saved to current directory.", "✔".green());

    Ok(())
}



fn save_results(results: &[ProxyResult]) -> anyhow::Result<()> {
    // Save simple list (all distinct)
    let mut simple_file = File::create("simple_list.txt")?;
    for res in results {
        writeln!(simple_file, "{}", res.addr)?;
    }

    // Save separated lists for each protocol
    let mut http_file = File::create("http.txt")?;
    let mut socks4_file = File::create("socks4.txt")?;
    let mut socks5_file = File::create("socks5.txt")?;

    for res in results {
        match res.proxy_type {
            ProxyType::Http => writeln!(http_file, "{}", res.addr)?,
            ProxyType::Socks4 => writeln!(socks4_file, "{}", res.addr)?,
            ProxyType::Socks5 => writeln!(socks5_file, "{}", res.addr)?,
        }
    }

    Ok(())
}




fn print_banner() {
    let banner = r#"
    ██╗   ██╗ ██████╗ ██████╗ ████████╗███████╗██╗  ██╗     ██████╗██╗  ██╗███████╗ ██████╗██╗  ██╗███████╗██████╗ 
    ██║   ██║██╔═══██╗██╔══██╗╚══██╔══╝██╔════╝╚██╗██╔╝    ██╔════╝██║  ██║██╔════╝██╔════╝██║ ██╔╝██╔════╝██╔══██╗
    ██║   ██║██║   ██║██████╔╝   ██║   █████╗   ╚███╔╝     ██║     ███████║█████╗  ██║     █████╔╝ █████╗  ██████╔╝
    ╚██╗ ██╔╝██║   ██║██╔══██╗   ██║   ██╔══╝   ██╔██╗     ██║     ██╔══██║██╔══╝  ██║     ██╔═██╗ ██╔══╝  ██╔══██╗
     ╚████╔╝ ╚██████╔╝██║  ██║   ██║   ███████╗██╔╝ ██╗    ╚██████╗██║  ██║███████╗╚██████╗██║  ██╗███████╗██║  ██║
      ╚═══╝   ╚═════╝ ╚═╝  ╚═╝   ╚═╝   ╚══════╝╚═╝  ╚═╝     ╚═════╝╚═╝  ╚═╝╚══════╝ ╚═════╝╚═╝  ╚═╝╚══════╝╚═╝  ╚═╝
    "#;
    println!("{}", banner.cyan().bold());
    println!("{} v{} - Fast & Modern Proxy Checker in Rust", "VortexChecker".cyan().bold(), env!("CARGO_PKG_VERSION"));
    println!("{}\n", "=".repeat(80).dimmed());
}
