use std::net::SocketAddr;

use clap::Parser;
use agent_gateway::{Config, router};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Parser, Debug)]
#[command(name = "agent-gateway")]
#[command(
    about = "Holds the keys of the tool editor's models: relays the coding model's calls and mints voice session tokens"
)]
struct Args {
    /// Address the HTTP API listens on
    #[arg(long, default_value = "0.0.0.0:3000")]
    addr: SocketAddr,

    /// The key the coding model's calls are made with
    #[arg(long, env = "ANTHROPIC_API_KEY", hide_env_values = true)]
    anthropic_api_key: Option<String>,

    /// The key voice session tokens are minted with
    #[arg(long, env = "GEMINI_API_KEY", hide_env_values = true)]
    gemini_api_key: Option<String>,

    /// The model that edits tools
    #[arg(long)]
    coding_model: Option<String>,

    /// The `anthropic-version` its calls are made with
    #[arg(long)]
    coding_api_version: Option<String>,

    /// The Live API model people talk to
    #[arg(long)]
    voice_model: Option<String>,

    /// The version of the Gemini API tokens are minted and sessions run on
    #[arg(long)]
    voice_api_version: Option<String>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "agent_gateway=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();
    let args = Args::parse();

    // An empty key in a .env file is no key.
    let key = |key: Option<String>| key.filter(|key| !key.trim().is_empty());
    let mut config = Config::new(key(args.anthropic_api_key), key(args.gemini_api_key));
    if config.coding.api_key.is_none() {
        tracing::warn!("no ANTHROPIC_API_KEY: the coding model is off");
    }
    if config.voice.api_key.is_none() {
        tracing::warn!("no GEMINI_API_KEY: voice is off");
    }
    if let Some(model) = args.coding_model {
        config.coding.model = model;
    }
    if let Some(version) = args.coding_api_version {
        config.coding.api_version = version;
    }
    if let Some(model) = args.voice_model {
        config.voice.model = model;
    }
    if let Some(version) = args.voice_api_version {
        config.voice.api_version = version;
    }
    let app = router(config);
    let listener = tokio::net::TcpListener::bind(args.addr).await?;
    tracing::info!(addr = %args.addr, "agent gateway listening");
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
        () = ctrl_c => {}
        () = terminate => {}
    }
}
