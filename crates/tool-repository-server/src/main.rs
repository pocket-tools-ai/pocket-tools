use std::{net::SocketAddr, path::PathBuf, time::Duration};

use clap::Parser;
use iroh::{Endpoint, SecretKey, endpoint::presets, protocol::Router};
use iroh_blobs::{ALPN, BlobsProtocol};
use tool_repository::{PeerLimits, Policy, ToolRepository, provider_events};
use tool_repository_server::{Config, evict, router};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Parser, Debug)]
#[command(name = "tool-repository-server")]
#[command(
    about = "Keeps eines de butxaca that pass every check, and hands them out over iroh and HTTP"
)]
struct Args {
    /// Address the HTTP API listens on
    #[arg(long, default_value = "0.0.0.0:3000")]
    addr: SocketAddr,

    /// Where the tools, their database and the iroh key are kept
    #[arg(long, default_value = "tool-repository")]
    data_dir: PathBuf,

    /// UDP port iroh listens on (publish it, as phones connect to it directly)
    #[arg(long, default_value_t = 11204)]
    iroh_port: u16,

    /// Disk the tools may take, in megabytes, before the least used go
    #[arg(long, default_value_t = 10 * 1024)]
    quota_mb: u64,

    /// A tool's install link is this followed by its hash
    #[arg(long, default_value = "https://einesdebutxaca.cat/install?tool=")]
    install_url_prefix: String,
}

const EVICTION_INTERVAL: Duration = Duration::from_secs(60 * 60);

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                "tool_repository_server=info,tool_repository=info,tower_http=info,iroh=warn".into()
            }),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();
    let args = Args::parse();

    let policy = Policy {
        quota_bytes: args.quota_mb * 1024 * 1024,
        ..Policy::default()
    };
    let repository = ToolRepository::open(&args.data_dir, policy).await?;

    let endpoint = Endpoint::builder(presets::N0)
        .secret_key(load_or_create_secret_key(&args.data_dir)?)
        .clear_ip_transports()
        .bind_addr(format!("0.0.0.0:{}", args.iroh_port).as_str())?
        .bind()
        .await?;
    let endpoint_id = endpoint.id().to_string();
    let blobs = BlobsProtocol::new(
        repository.blobs(),
        Some(provider_events(repository.clone(), PeerLimits::default())),
    );
    let iroh_router = Router::builder(endpoint).accept(ALPN, blobs).spawn();

    let evicting = repository.clone();
    tokio::spawn(async move {
        let mut every_hour = tokio::time::interval(EVICTION_INTERVAL);
        loop {
            every_hour.tick().await;
            evict(&evicting).await;
        }
    });

    let mut config = Config::new(endpoint_id.clone());
    config.install_url_prefix = args.install_url_prefix;
    let app = router(repository, config);
    let listener = tokio::net::TcpListener::bind(args.addr).await?;
    tracing::info!(addr = %args.addr, iroh_port = args.iroh_port, %endpoint_id, "tool repository listening");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;
    iroh_router.shutdown().await?;
    Ok(())
}

/// The node's iroh identity, kept across restarts so the endpoint id the
/// app knows stays valid.
fn load_or_create_secret_key(data_dir: &std::path::Path) -> anyhow::Result<SecretKey> {
    let path = data_dir.join("iroh-secret-key");
    match std::fs::read(&path) {
        Ok(bytes) => {
            let bytes: [u8; 32] = bytes
                .try_into()
                .map_err(|_| anyhow::anyhow!("{} is not a 32-byte key", path.display()))?;
            Ok(SecretKey::from_bytes(&bytes))
        }
        // Any other error must not replace the key: phones know this node by it.
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let key = SecretKey::generate();
            write_private(&path, &key.to_bytes())?;
            Ok(key)
        }
        Err(error) => Err(anyhow::anyhow!("reading {}: {error}", path.display())),
    }
}

fn write_private(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(bytes)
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
        () = ctrl_c => {},
        () = terminate => {},
    }
}
