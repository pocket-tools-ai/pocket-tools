use std::net::SocketAddr;

use agent_gateway::{
    CodingPrices, Config, Issuer, Paying, RevenueCat, SignIn, VoicePrices, router,
};
use anyhow::bail;
use clap::Parser;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Parser, Debug)]
#[command(name = "agent-gateway")]
#[command(
    about = "Holds the keys of the tool editor's models: relays the coding model's calls and the talk with the voice model, for whoever signed in and holds a plan with credits left"
)]
struct Args {
    /// Address the HTTP API listens on
    #[arg(long, default_value = "0.0.0.0:3000")]
    addr: SocketAddr,

    /// The key the coding model's calls are made with
    #[arg(long, env = "ANTHROPIC_API_KEY", hide_env_values = true)]
    anthropic_api_key: Option<String>,

    /// The key the talk with the voice model is opened with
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

    /// The version of the Gemini API the talk runs on
    #[arg(long)]
    voice_api_version: Option<String>,

    /// What the coding model costs, in dollars for a million tokens: read,
    /// written to the cache, read from the cache, written
    #[arg(long, value_delimiter = ',', num_args = 4)]
    coding_prices: Option<Vec<f64>>,

    /// What the voice model costs, in dollars for a million tokens: text
    /// in, sound in, text out, sound out
    #[arg(long, value_delimiter = ',', num_args = 4)]
    voice_prices: Option<Vec<f64>>,

    /// Charge nobody and let anybody call: for development only
    #[arg(long)]
    free: bool,

    /// A secret key of the RevenueCat project that keeps the plans' credits
    #[arg(long, env = "REVENUECAT_SECRET_KEY", hide_env_values = true)]
    revenuecat_secret_key: Option<String>,

    /// That project's id
    #[arg(long, env = "REVENUECAT_PROJECT")]
    revenuecat_project: Option<String>,

    /// The code of the currency a credit is in it
    #[arg(long, env = "REVENUECAT_CURRENCY")]
    revenuecat_currency: Option<String>,

    /// The public key of the project's App Store app
    #[arg(long, env = "REVENUECAT_APPLE_KEY")]
    revenuecat_apple_key: Option<String>,

    /// The public key of the project's Play Store app
    #[arg(long, env = "REVENUECAT_GOOGLE_KEY")]
    revenuecat_google_key: Option<String>,

    /// The app's client id at Google, the "web application" one, which
    /// the tokens of its sign-in are for
    #[arg(long, env = "GOOGLE_CLIENT_ID")]
    google_client_id: Option<String>,

    /// The app's bundle id in the App Store, which the tokens of Apple's
    /// sign-in are for
    #[arg(long, env = "APPLE_BUNDLE_ID")]
    apple_bundle_id: Option<String>,

    /// What sessions are signed with: long and random. Another one signs
    /// everybody out
    #[arg(long, env = "SESSION_SECRET", hide_env_values = true)]
    session_secret: Option<String>,
}

/// Who pays, as the options say; nobody if `--free`.
fn paying(args: &Args) -> anyhow::Result<Option<Paying>> {
    let given = (
        &args.revenuecat_secret_key,
        &args.revenuecat_project,
        &args.session_secret,
    );
    let (Some(key), Some(project), Some(secret)) = given else {
        if args.free {
            return Ok(None);
        }
        bail!(
            "REVENUECAT_SECRET_KEY, REVENUECAT_PROJECT and SESSION_SECRET say who pays; --free charges nobody"
        );
    };
    if args.free {
        bail!("--free charges nobody: leave the other settings for who pays out with it");
    }
    if secret.len() < 32 {
        bail!("SESSION_SECRET is what sessions are signed with: at least 32 characters");
    }
    let mut signin = SignIn::new(secret.clone());
    signin.google = args.google_client_id.clone().map(Issuer::google);
    signin.apple = args.apple_bundle_id.clone().map(Issuer::apple);
    if signin.google.is_none() && signin.apple.is_none() {
        bail!("nobody could sign in: set GOOGLE_CLIENT_ID or APPLE_BUNDLE_ID");
    }
    let mut revenuecat = RevenueCat::new(key.clone(), project.clone());
    if let Some(currency) = &args.revenuecat_currency {
        revenuecat.currency = currency.clone();
    }
    revenuecat.apple_key = args.revenuecat_apple_key.clone();
    revenuecat.google_key = args.revenuecat_google_key.clone();
    if revenuecat.apple_key.is_none() && revenuecat.google_key.is_none() {
        bail!(
            "no store's purchases could be passed on: set REVENUECAT_GOOGLE_KEY or REVENUECAT_APPLE_KEY"
        );
    }
    Ok(Some(Paying { signin, revenuecat }))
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
    let mut config = Config::new(
        key(args.anthropic_api_key.clone()),
        key(args.gemini_api_key.clone()),
    );
    if config.coding.api_key.is_none() {
        tracing::warn!("no ANTHROPIC_API_KEY: the coding model is off");
    }
    if config.voice.api_key.is_none() {
        tracing::warn!("no GEMINI_API_KEY: voice is off");
    }
    if let Some(model) = args.coding_model.clone() {
        config.coding.model = model;
    }
    if let Some(version) = args.coding_api_version.clone() {
        config.coding.api_version = version;
    }
    if let Some(model) = args.voice_model.clone() {
        config.voice.model = model;
    }
    if let Some(version) = args.voice_api_version.clone() {
        config.voice.api_version = version;
    }
    if let Some(&[input, cache_write, cache_read, output]) = args.coding_prices.as_deref() {
        config.coding.prices = CodingPrices {
            input,
            cache_write,
            cache_read,
            output,
        };
    }
    if let Some(&[text_in, audio_in, text_out, audio_out]) = args.voice_prices.as_deref() {
        config.voice.prices = VoicePrices {
            text_in,
            audio_in,
            text_out,
            audio_out,
        };
    }
    config.paying = paying(&args)?;
    if config.paying.is_none() {
        tracing::warn!("--free: nobody is charged, and anybody may call");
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
