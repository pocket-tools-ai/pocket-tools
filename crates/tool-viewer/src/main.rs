use std::{net::SocketAddr, path::PathBuf, sync::Arc};

use anyhow::{Context, bail};
use clap::Parser;
use tool_viewer::{Config, Limits, credentials_in, router};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Parser, Debug)]
#[command(name = "tool-viewer")]
#[command(
    about = "Shows a shared tool to whoever opens its link without the app: live, synced from the relay, read-only"
)]
struct Args {
    /// Address the HTTP API listens on
    #[arg(long, env = "ADDR", default_value = "0.0.0.0:3000")]
    addr: SocketAddr,

    /// Where the viewer keeps what it syncs. All of it is fetched again if
    /// lost: delete it whenever
    #[arg(long, env = "DATA_DIR", default_value = "./data")]
    data_dir: PathBuf,

    /// Where browsers reach the viewer, with no trailing slash: each address,
    /// with commas between them
    #[arg(
        long,
        env = "PUBLIC_URLS",
        value_delimiter = ',',
        default_value = "https://tool.pockettools.ai,https://eina.einesdebutxaca.cat"
    )]
    public_urls: Vec<String>,

    /// The website that says what pocket-tools is and where to get it, with
    /// no trailing slash: one for each of the public URLs, in their order,
    /// with commas between them
    #[arg(
        long,
        env = "APP_SITES",
        value_delimiter = ',',
        default_value = "https://pockettools.ai,https://einesdebutxaca.cat"
    )]
    app_sites: Vec<String>,

    /// The Supabase project tools sync and share through
    #[arg(long, env = "SUPABASE_URL")]
    supabase_url: String,

    /// That project's publishable key
    #[arg(long, env = "SUPABASE_KEY", hide_env_values = true)]
    supabase_key: String,

    /// The iroh relay the app's devices home on
    #[arg(
        long,
        env = "IROH_RELAY_URL",
        default_value = "https://euc1-1.relay.n0.iroh.link."
    )]
    iroh_relay_url: String,

    /// The folder with assetlinks.json and apple-app-site-association, which
    /// let the app open these links when it is installed
    #[arg(long, env = "WELL_KNOWN_DIR")]
    well_known_dir: Option<PathBuf>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "tool_viewer=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();
    let args = Args::parse();
    if args.public_urls.iter().any(|url| url.ends_with('/')) {
        bail!("PUBLIC_URLS are where the viewer answers, with no trailing slash");
    }
    if args.app_sites.iter().any(|site| site.ends_with('/')) {
        bail!("APP_SITES are the websites' home pages, with no trailing slash");
    }
    if args.app_sites.len() != args.public_urls.len() {
        bail!("APP_SITES needs one website for each of the PUBLIC_URLS, in their order");
    }
    if args.well_known_dir.is_none() {
        tracing::warn!("no WELL_KNOWN_DIR: links open here even where the app is installed");
    }
    let iroh_relay = args
        .iroh_relay_url
        .parse()
        .with_context(|| format!("IROH_RELAY_URL {} is no URL", args.iroh_relay_url))?;
    // The viewer only reads, which needs no session: this key never signs in.
    let credentials = credentials_in(&args.data_dir)
        .with_context(|| format!("no credentials in {}", args.data_dir.display()))?;
    let supabase =
        supabase_relay::Supabase::new(&args.supabase_url, &args.supabase_key, credentials);
    let config = Config {
        data_dir: args.data_dir,
        public_urls: args.public_urls,
        app_sites: args.app_sites,
        relays: supabase.relays(),
        invite_links: Arc::new(supabase),
        iroh_relay: Some(iroh_relay),
        well_known_dir: args.well_known_dir,
        limits: Limits::default(),
    };
    let (app, open_tools) = router(config).await?;
    let listener = tokio::net::TcpListener::bind(args.addr).await?;
    tracing::info!(addr = %args.addr, "tool viewer listening");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;
    open_tools.close_all().await;
    Ok(())
}

/// Docker stops a container with SIGTERM, a terminal with Ctrl-C.
async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c().await.ok();
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }
}
