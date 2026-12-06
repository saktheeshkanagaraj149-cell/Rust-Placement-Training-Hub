mod ics;
mod models;
mod routes;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

use crate::models::AppData;

#[tokio::main]
async fn main() -> Result<()> {
    init_tracing();

    let data_dir = std::env::var("PTH_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("data"));
    let data = AppData::load(&data_dir).map_err(anyhow::Error::msg)?;

    let port = std::env::var("PORT")
        .or_else(|_| std::env::var("PTH_PORT"))
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(3000);
    let address = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .with_context(|| format!("could not bind to http://{address}"))?;

    tracing::info!(
        address = %address,
        title = %data.meta.title,
        timezone = %data.meta.timezone,
        days = data.days.len(),
        topics = data.topics.len(),
        "Placement Training Hub is running"
    );

    axum::serve(listener, routes::app(Arc::new(data)))
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server error")?;
    Ok(())
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("placement_training_hub=info,tower_http=info"));
    tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer())
        .init();
}

async fn shutdown_signal() {
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::error!(error = %error, "could not listen for shutdown signal");
    }
}
