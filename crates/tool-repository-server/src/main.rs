use std::net::SocketAddr;

use clap::Parser;
use tool_repository_server::{Config, router};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Parser, Debug)]
#[command(name = "tool-repository-server")]
#[command(
    about = "Checks eines de butxaca for agents, and hands those that pass to the mailbox phones fetch them from"
)]
struct Args {
    /// Address the HTTP API listens on
    #[arg(long, default_value = "0.0.0.0:3000")]
    addr: SocketAddr,

    /// The mailbox that keeps the tools that pass, for phones to fetch
    #[arg(long, env = "MAILBOX_URL")]
    mailbox_url: String,

    /// A tool's install link is this followed by its hash
    #[arg(long, default_value = "https://einesdebutxaca.cat/install?tool=")]
    install_url_prefix: String,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "tool_repository_server=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();
    let args = Args::parse();

    let mut config = Config::new(args.mailbox_url.trim_end_matches('/').to_string());
    config.install_url_prefix = args.install_url_prefix;
    let app = router(config);
    let listener = tokio::net::TcpListener::bind(args.addr).await?;
    tracing::info!(addr = %args.addr, "tool repository listening");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;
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
        () = ctrl_c => {},
        () = terminate => {},
    }
}
