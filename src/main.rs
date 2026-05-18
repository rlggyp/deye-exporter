mod client;
mod config;
mod metrics;

use crate::{config::Config, metrics::DeyeMetrics};
use crate::client::Client;

type Error = Box<dyn std::error::Error + Send + Sync>;

use std::sync::Arc;
use std::collections::HashMap;

use axum::{
    extract::{Query, State},
    response::IntoResponse,
    http::StatusCode
};

use tokio::signal::unix::{signal, SignalKind};

struct AppState {
    client: Client,
}

impl AppState {
    async fn new(config: &Config) -> Result<Self, Error> {
        let client = Client::new(&config).await?;
        let app_state = Self { client };

        Ok(app_state)
    }
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    let log_config_file = std::env::var("LOG_CONFIG_FILE")
        .expect("Environment variable `LOG_CONFIG_FILE` not found");

    log4rs::init_file(&log_config_file, Default::default())
        .expect("Failed to init log4rs");

    let config = Config::load()?;

    let app_state =  Arc::new(AppState::new(&config).await?);

    let app = axum::Router::new()
        .route("/deye", axum::routing::get(deye_handler))
        .with_state(app_state.clone());

    log::info!("Server running on http://0.0.0.0:9120");

    let listener = tokio::net::TcpListener::bind("0.0.0.0:9120").await.unwrap();
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn deye_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    let Some(target) = query.get("target") else {
        return (StatusCode::BAD_REQUEST).into_response();
    };

    let energy_flow = match state.client.get_operating(target).await {
        Ok(d) => d,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
    };

    let weather = match state.client.get_weather(target).await {
        Ok(d) => d,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
    };

    let production_and_consumption = match state.client.get_production_and_consumption(target).await {
        Ok(d) => d,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
    };

    let station = match state.client.get_station(target).await {
        Ok(d) => d,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
    };

    log::debug!("{:#?}\n{:#?}\n{:#?}", energy_flow, weather, production_and_consumption);

    let metrics = DeyeMetrics::new(&energy_flow, &weather, &production_and_consumption, &station).export_metrics();

    (StatusCode::OK, metrics).into_response()
}

async fn shutdown_signal() {
    let mut sigint = signal(SignalKind::interrupt()).expect("failed to bind SIGINT handler");
    let mut sigterm = signal(SignalKind::terminate()).expect("failed to bind SIGTERM handler");

    tokio::select! {
        _ = sigint.recv() => log::info!("SIGINT received, Gracefully shutting down."),
        _ = sigterm.recv() => log::info!("SIGTERM received, Gracefully shutting down."),
    }
}