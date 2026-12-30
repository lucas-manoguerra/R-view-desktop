use async_trait::async_trait;
use std::sync::mpsc::Sender;
use thiserror::Error;

use super::model::{Candle, Instrument, MarketQuote, Timeframe};

#[derive(Debug, Error)]
pub enum MarketDataError {
    #[error("market data request failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("websocket connection failed: {0}")]
    WebSocket(#[from] tokio_tungstenite::tungstenite::Error),
    #[error("invalid market data payload: {0}")]
    Payload(String),
    #[error("market data channel is closed")]
    ChannelClosed,
}

/// Provider contract. Provider-specific payloads are normalized into shared types.
#[async_trait]
pub trait MarketDataProvider: Send + Sync {
    fn id(&self) -> &'static str;

    async fn search_instruments(&self, query: &str) -> Result<Vec<Instrument>, MarketDataError>;

    async fn fetch_klines(
        &self,
        instrument: &Instrument,
        timeframe: &Timeframe,
        limit: u16,
    ) -> Result<Vec<Candle>, MarketDataError>;

    async fn fetch_quote(&self, instrument: &Instrument) -> Result<MarketQuote, MarketDataError>;

    async fn subscribe_klines(
        &self,
        instrument: &Instrument,
        timeframe: &Timeframe,
        generation: u64,
        events: Sender<super::client::MarketDataEvent>,
    ) -> Result<(), MarketDataError>;

    async fn subscribe_quotes(
        &self,
        instruments: &[Instrument],
        events: Sender<super::client::MarketDataEvent>,
    ) -> Result<(), MarketDataError>;
}
