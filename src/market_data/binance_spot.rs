use std::{
    str::FromStr,
    sync::{Arc, mpsc::Sender},
    time::{Duration, Instant},
};

use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use rust_decimal::Decimal;
use serde::Deserialize;
use tokio::{
    sync::OnceCell,
    time::{sleep, timeout},
};
use tokio_tungstenite::{connect_async, tungstenite::Message};

use super::{
    client::{MarketDataChannel, MarketDataEvent},
    model::{Candle, Instrument, MarketKind, MarketProviderId, MarketQuote, Timeframe},
    provider::{MarketDataError, MarketDataProvider},
};

const REST_BASE: &str = "https://data-api.binance.vision";
const STREAM_BASE: &str = "wss://data-stream.binance.vision/ws";
const COMBINED_STREAM_BASE: &str = "wss://data-stream.binance.vision/stream";
const STABLE_CONNECTION_DURATION: Duration = Duration::from_secs(30);
const MAX_RECONNECT_DELAY: Duration = Duration::from_secs(30);
const KLINE_PAGE_LIMIT: u16 = 1000;
const MAX_RECOVERED_CANDLES: usize = 1000;

/// Returns the first open-time cursor after the last candle in a REST page.
///
/// Binance's `startTime` filter is inclusive and applies to candle open times.
/// Advancing by one millisecond avoids requesting the last row again without
/// assuming a fixed interval duration (which is important for monthly candles).
fn next_kline_start_time(candles: &[Candle], current_start_time_ms: i64) -> Option<i64> {
    candles
        .last()?
        .open_time_ms
        .checked_add(1)
        .filter(|next| *next > current_start_time_ms)
}

fn next_reconnect_delay(current: Duration, connected_for: Option<Duration>) -> Duration {
    if connected_for.is_some_and(|duration| duration >= STABLE_CONNECTION_DURATION) {
        Duration::from_secs(1)
    } else {
        (current * 2).min(MAX_RECONNECT_DELAY)
    }
}

#[derive(Clone)]
pub struct BinanceSpotProvider {
    http: reqwest::Client,
    symbols: Arc<OnceCell<Vec<Instrument>>>,
}

impl Default for BinanceSpotProvider {
    fn default() -> Self {
        Self {
            http: reqwest::Client::builder()
                .user_agent(concat!("R-view-desktop/", env!("CARGO_PKG_VERSION")))
                .connect_timeout(Duration::from_secs(5))
                .timeout(Duration::from_secs(10))
                .build()
                .expect("reqwest client configuration is valid"),
            symbols: Arc::new(OnceCell::new()),
        }
    }
}

impl BinanceSpotProvider {
    fn validate_instrument(instrument: &Instrument) -> Result<(), MarketDataError> {
        if instrument.provider.0 != "binance" || instrument.market != MarketKind::Spot {
            return Err(MarketDataError::Payload(
                "Binance Spot adapter only supports Binance Spot instruments".to_owned(),
            ));
        }
        Ok(())
    }

    fn interval(timeframe: &Timeframe) -> String {
        match timeframe.0.as_str() {
            "1D" => "1d".to_owned(),
            "3D" => "3d".to_owned(),
            "1W" => "1w".to_owned(),
            other => other.to_owned(),
        }
    }

    fn decimal(value: &str, field: &str) -> Result<Decimal, MarketDataError> {
        Decimal::from_str(value)
            .map_err(|error| MarketDataError::Payload(format!("invalid {field}: {error}")))
    }

    async fn send_with_retry(
        &self,
        request: reqwest::RequestBuilder,
    ) -> Result<reqwest::Response, MarketDataError> {
        let mut retries = 0_u32;
        loop {
            let request = request.try_clone().ok_or_else(|| {
                MarketDataError::Payload("market data GET request cannot be cloned".to_owned())
            })?;
            let response = request.send().await?;
            let status = response.status();

            if status == reqwest::StatusCode::TOO_MANY_REQUESTS && retries < 3 {
                let retry_after = response
                    .headers()
                    .get(reqwest::header::RETRY_AFTER)
                    .and_then(|value| value.to_str().ok())
                    .and_then(|value| value.parse::<u64>().ok());
                let delay = retry_after
                    .map(Duration::from_secs)
                    .unwrap_or_else(|| Duration::from_secs(2_u64.pow(retries)));
                sleep(delay.min(Duration::from_secs(60))).await;
                retries += 1;
                continue;
            }

            if status.is_server_error() && retries < 2 {
                sleep(Duration::from_secs(1_u64 << retries)).await;
                retries += 1;
                continue;
            }

            return Ok(response.error_for_status()?);
        }
    }

    /// Parses a REST kline using the current UTC timestamp to determine closure.
    ///
    /// Binance REST responses can include the still-open interval. Its close time
    /// is inclusive, so the candle is closed only after that timestamp has passed.
    fn parse_kline(raw: RawKline) -> Result<Candle, MarketDataError> {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
            .min(i64::MAX as u128) as i64;

        Self::parse_kline_at(raw, now_ms)
    }

    /// Parses a REST kline against an explicit timestamp.
    ///
    /// # Parameters
    ///
    /// - raw: Binance's twelve-field REST kline payload.
    /// - now_ms: Current UTC time in Unix milliseconds.
    ///
    /// # Returns
    ///
    /// The normalized candle, with `is_closed` derived from Binance's inclusive
    /// close timestamp. This deterministic variant is also used by unit tests.
    ///
    /// # Examples
    ///
    /// A candle whose close timestamp is later than `now_ms` remains open.
    fn parse_kline_at(raw: RawKline, now_ms: i64) -> Result<Candle, MarketDataError> {
        let close_time_ms = raw.6;
        Ok(Candle {
            open_time_ms: raw.0,
            close_time_ms,
            open: Self::decimal(&raw.1, "open")?,
            high: Self::decimal(&raw.2, "high")?,
            low: Self::decimal(&raw.3, "low")?,
            close: Self::decimal(&raw.4, "close")?,
            volume: Self::decimal(&raw.5, "volume")?,
            is_closed: close_time_ms < now_ms,
        })
    }

    fn parse_stream_kline(raw: StreamKline) -> Result<Candle, MarketDataError> {
        Ok(Candle {
            open_time_ms: raw.open_time,
            close_time_ms: raw.close_time,
            open: Self::decimal(&raw.open, "open")?,
            high: Self::decimal(&raw.high, "high")?,
            low: Self::decimal(&raw.low, "low")?,
            close: Self::decimal(&raw.close, "close")?,
            volume: Self::decimal(&raw.volume, "volume")?,
            is_closed: raw.closed,
        })
    }

    async fn fetch_quotes(
        &self,
        instruments: &[Instrument],
    ) -> Result<Vec<MarketQuote>, MarketDataError> {
        if instruments.is_empty() {
            return Ok(Vec::new());
        }
        for instrument in instruments {
            Self::validate_instrument(instrument)?;
        }

        let symbols = serde_json::to_string(
            &instruments
                .iter()
                .map(|instrument| instrument.symbol.to_ascii_uppercase())
                .collect::<Vec<_>>(),
        )
        .map_err(|error| MarketDataError::Payload(error.to_string()))?;

        let tickers: Vec<Ticker24h> = self
            .send_with_retry(
                self.http
                    .get(format!("{REST_BASE}/api/v3/ticker/24hr"))
                    .query(&[("symbols", symbols)]),
            )
            .await?
            .json()
            .await?;

        tickers
            .into_iter()
            .map(|ticker| {
                let instrument = instruments
                    .iter()
                    .find(|instrument| instrument.symbol.eq_ignore_ascii_case(&ticker.symbol))
                    .ok_or_else(|| {
                        MarketDataError::Payload(format!(
                            "Binance returned an unexpected ticker: {}",
                            ticker.symbol
                        ))
                    })?;

                Ok(MarketQuote {
                    instrument: instrument.clone(),
                    last_price: Self::decimal(&ticker.last_price, "last price")?,
                    price_change_percent: Some(Self::decimal(
                        &ticker.price_change_percent,
                        "24h price change percent",
                    )?),
                    event_time_ms: ticker.close_time,
                })
            })
            .collect()
    }

    /// Recovers klines from an inclusive open-time cursor, retaining the latest chart window.
    ///
    /// Binance limits each REST response to 1000 rows. This method follows
    /// successive pages until the provider returns a short or empty page. Only
    /// the latest 1000 candles are retained because that is the chart history
    /// window. The cursor advances from the last returned open time rather than
    /// by a fixed timeframe duration, so monthly intervals remain correct and
    /// periods without trades are not filled with synthetic candles.
    async fn fetch_klines_since(
        &self,
        instrument: &Instrument,
        timeframe: &Timeframe,
        start_time_ms: i64,
    ) -> Result<Vec<Candle>, MarketDataError> {
        Self::validate_instrument(instrument)?;
        let mut start_time_ms = start_time_ms;
        let mut candles = Vec::new();

        loop {
            let raw: Vec<RawKline> = self
                .send_with_retry(self.http.get(format!("{REST_BASE}/api/v3/klines")).query(&[
                    ("symbol", instrument.symbol.to_ascii_uppercase()),
                    ("interval", Self::interval(timeframe)),
                    ("startTime", start_time_ms.to_string()),
                    ("limit", KLINE_PAGE_LIMIT.to_string()),
                ]))
                .await?
                .json()
                .await?;

            if raw.is_empty() {
                break;
            }

            let page_len = raw.len();
            let page: Vec<Candle> = raw
                .into_iter()
                .map(Self::parse_kline)
                .collect::<Result<_, _>>()?;
            let next_start_time = next_kline_start_time(&page, start_time_ms);
            candles.extend(page);
            if candles.len() > MAX_RECOVERED_CANDLES {
                let excess = candles.len() - MAX_RECOVERED_CANDLES;
                candles.drain(..excess);
            }

            if page_len < usize::from(KLINE_PAGE_LIMIT) {
                break;
            }

            let Some(next_start_time) = next_start_time else {
                return Err(MarketDataError::Payload(
                    "Binance kline pagination did not advance".to_owned(),
                ));
            };
            start_time_ms = next_start_time;
        }

        Ok(candles)
    }
}

type RawKline = (
    i64,
    String,
    String,
    String,
    String,
    String,
    i64,
    String,
    i64,
    String,
    String,
    String,
);

#[derive(Deserialize)]
struct ExchangeInfo {
    symbols: Vec<ExchangeSymbol>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExchangeSymbol {
    symbol: String,
    base_asset: String,
    quote_asset: String,
    status: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ticker24h {
    symbol: String,
    last_price: String,
    price_change_percent: String,
    close_time: i64,
}

#[derive(Deserialize)]
struct CombinedQuoteEnvelope {
    #[serde(rename = "stream")]
    _stream: String,
    data: StreamTicker24h,
}

#[derive(Deserialize)]
struct StreamTicker24h {
    #[serde(rename = "E")]
    event_time: i64,
    #[serde(rename = "s")]
    symbol: String,
    #[serde(rename = "c")]
    last_price: String,
    #[serde(rename = "P")]
    price_change_percent: String,
}

#[derive(Deserialize)]
struct StreamEnvelope {
    #[serde(rename = "E", default)]
    event_time: i64,
    #[serde(rename = "k")]
    kline: Option<StreamKline>,
}

#[derive(Deserialize)]
struct StreamKline {
    #[serde(rename = "t")]
    open_time: i64,
    #[serde(rename = "T")]
    close_time: i64,
    #[serde(rename = "o")]
    open: String,
    #[serde(rename = "h")]
    high: String,
    #[serde(rename = "l")]
    low: String,
    #[serde(rename = "c")]
    close: String,
    #[serde(rename = "v")]
    volume: String,
    #[serde(rename = "x")]
    closed: bool,
}

#[async_trait]
impl MarketDataProvider for BinanceSpotProvider {
    fn id(&self) -> &'static str {
        "binance"
    }

    async fn search_instruments(&self, query: &str) -> Result<Vec<Instrument>, MarketDataError> {
        let instruments = self
            .symbols
            .get_or_try_init(|| async {
                let response: ExchangeInfo = self
                    .send_with_retry(self.http.get(format!("{REST_BASE}/api/v3/exchangeInfo")))
                    .await?
                    .json()
                    .await?;

                Ok::<Vec<Instrument>, MarketDataError>(
                    response
                        .symbols
                        .into_iter()
                        .filter(|item| item.status == "TRADING")
                        .map(|item| Instrument {
                            provider: MarketProviderId("binance".to_owned()),
                            market: MarketKind::Spot,
                            symbol: item.symbol,
                            base_asset: Some(item.base_asset),
                            quote_asset: Some(item.quote_asset),
                            display_name: None,
                        })
                        .collect(),
                )
            })
            .await?;

        let needle = query.trim().to_ascii_uppercase();
        Ok(instruments
            .iter()
            .filter(|item| {
                needle.is_empty()
                    || item.symbol.contains(&needle)
                    || item
                        .base_asset
                        .as_deref()
                        .is_some_and(|asset| asset.contains(&needle))
                    || item
                        .quote_asset
                        .as_deref()
                        .is_some_and(|asset| asset.contains(&needle))
            })
            .take(100)
            .cloned()
            .collect())
    }

    async fn fetch_klines(
        &self,
        instrument: &Instrument,
        timeframe: &Timeframe,
        limit: u16,
    ) -> Result<Vec<Candle>, MarketDataError> {
        Self::validate_instrument(instrument)?;
        let raw: Vec<RawKline> = self
            .send_with_retry(self.http.get(format!("{REST_BASE}/api/v3/klines")).query(&[
                ("symbol", instrument.symbol.to_ascii_uppercase()),
                ("interval", Self::interval(timeframe)),
                ("limit", limit.clamp(1, 1000).to_string()),
            ]))
            .await?
            .json()
            .await?;

        raw.into_iter().map(Self::parse_kline).collect()
    }

    async fn fetch_quote(&self, instrument: &Instrument) -> Result<MarketQuote, MarketDataError> {
        self.fetch_quotes(std::slice::from_ref(instrument))
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| MarketDataError::Payload("Binance returned no quote".to_owned()))
    }

    async fn subscribe_klines(
        &self,
        instrument: &Instrument,
        timeframe: &Timeframe,
        generation: u64,
        events: Sender<MarketDataEvent>,
    ) -> Result<(), MarketDataError> {
        Self::validate_instrument(instrument)?;
        let stream = format!(
            "{STREAM_BASE}/{}@kline_{}",
            instrument.symbol.to_ascii_lowercase(),
            Self::interval(timeframe)
        );
        let mut retry = Duration::from_secs(1);
        let mut has_connected = false;
        let mut last_seen_open_time_ms = None;

        loop {
            let mut connected_for = None;
            if events
                .send(MarketDataEvent::ChartStatus {
                    instrument: instrument.clone(),
                    generation,
                    status: "Connecting".to_owned(),
                })
                .is_err()
            {
                return Err(MarketDataError::ChannelClosed);
            }

            match timeout(Duration::from_secs(10), connect_async(&stream)).await {
                Ok(Ok((mut socket, _))) => {
                    let connected_at = Instant::now();
                    let mut disconnect_reason = "stream ended".to_owned();
                    let connection_status = if has_connected {
                        "Live; synchronizing history".to_owned()
                    } else {
                        "Live".to_owned()
                    };

                    let mut history_task = if has_connected {
                        let provider = self.clone();
                        let history_instrument = instrument.clone();
                        let history_timeframe = timeframe.clone();
                        let start_time_ms = last_seen_open_time_ms;
                        Some(tokio::spawn(async move {
                            match start_time_ms {
                                Some(start_time_ms) => {
                                    provider
                                        .fetch_klines_since(
                                            &history_instrument,
                                            &history_timeframe,
                                            start_time_ms,
                                        )
                                        .await
                                }
                                None => {
                                    provider
                                        .fetch_klines(&history_instrument, &history_timeframe, 500)
                                        .await
                                }
                            }
                        }))
                    } else {
                        None
                    };
                    has_connected = true;
                    let _ = events.send(MarketDataEvent::ChartStatus {
                        instrument: instrument.clone(),
                        generation,
                        status: connection_status,
                    });

                    loop {
                        tokio::select! {
                            message = socket.next() => {
                                let Some(message) = message else {
                                    break;
                                };
                                match message {
                            Ok(Message::Text(payload)) => {
                                let envelope: StreamEnvelope =
                                    match serde_json::from_str(payload.as_str()) {
                                        Ok(envelope) => envelope,
                                        Err(error) => {
                                            let _ = events.send(MarketDataEvent::ChartError {
                                                instrument: instrument.clone(),
                                                generation,
                                                message: format!(
                                                    "Invalid Binance stream event: {error}"
                                                ),
                                            });
                                            continue;
                                        }
                                    };
                                let Some(raw_kline) = envelope.kline else {
                                    // Ignore control events such as serverShutdown.
                                    continue;
                                };
                                let candle = match Self::parse_stream_kline(raw_kline) {
                                    Ok(candle) => candle,
                                    Err(error) => {
                                        let _ = events.send(MarketDataEvent::ChartError {
                                            instrument: instrument.clone(),
                                            generation,
                                            message: error.to_string(),
                                        });
                                        continue;
                                    }
                                };
                                last_seen_open_time_ms = Some(
                                    last_seen_open_time_ms.map_or(candle.open_time_ms, |last| {
                                        last.max(candle.open_time_ms)
                                    }),
                                );
                                if events
                                    .send(MarketDataEvent::Kline {
                                        instrument: instrument.clone(),
                                        timeframe: timeframe.0.clone(),
                                        candle,
                                        event_time_ms: envelope.event_time,
                                        generation,
                                    })
                                    .is_err()
                                {
                                    return Err(MarketDataError::ChannelClosed);
                                }
                            }
                            Ok(Message::Ping(payload)) => {
                                if let Err(error) = socket.send(Message::Pong(payload)).await {
                                    disconnect_reason = format!("failed to answer ping: {error}");
                                    break;
                                }
                            }
                            Ok(Message::Close(frame)) => {
                                disconnect_reason = frame
                                    .map(|frame| {
                                        format!("server closed connection: {}", frame.reason)
                                    })
                                    .unwrap_or_else(|| "server closed connection".to_owned());
                                break;
                            }
                            Err(error) => {
                                disconnect_reason = error.to_string();
                                break;
                            }
                            _ => {}
                                }
                            }
                            result = history_task.as_mut().expect("history task is present while this branch is enabled"), if history_task.is_some() => {
                                history_task = None;
                                match result {
                                    Ok(Ok(candles)) => {
                                        if events.send(MarketDataEvent::History {
                                            instrument: instrument.clone(),
                                            timeframe: timeframe.0.clone(),
                                            candles,
                                            generation,
                                        }).is_err() {
                                            return Err(MarketDataError::ChannelClosed);
                                        }
                                        let _ = events.send(MarketDataEvent::ChartStatus {
                                            instrument: instrument.clone(),
                                            generation,
                                            status: "Live".to_owned(),
                                        });
                                    }
                                    Ok(Err(error)) => {
                                        let _ = events.send(MarketDataEvent::ChartStatus {
                                            instrument: instrument.clone(),
                                            generation,
                                            status: format!("Live; history synchronization failed: {error}"),
                                        });
                                    }
                                    Err(error) => {
                                        let _ = events.send(MarketDataEvent::ChartStatus {
                                            instrument: instrument.clone(),
                                            generation,
                                            status: format!("Live; history synchronization task failed: {error}"),
                                        });
                                    }
                                }
                            }
                        }
                    }
                    if let Some(history_task) = history_task {
                        history_task.abort();
                    }
                    connected_for = Some(connected_at.elapsed());
                    let _ = events.send(MarketDataEvent::ChartStatus {
                        instrument: instrument.clone(),
                        generation,
                        status: format!("Disconnected: {disconnect_reason}"),
                    });
                }
                Ok(Err(error)) => {
                    let _ = events.send(MarketDataEvent::ChartStatus {
                        instrument: instrument.clone(),
                        generation,
                        status: format!("Disconnected: {error}"),
                    });
                }
                Err(_) => {
                    let _ = events.send(MarketDataEvent::ChartStatus {
                        instrument: instrument.clone(),
                        generation,
                        status: "Disconnected: connection timeout".to_owned(),
                    });
                }
            }

            if events
                .send(MarketDataEvent::ChartStatus {
                    instrument: instrument.clone(),
                    generation,
                    status: "Reconnecting".to_owned(),
                })
                .is_err()
            {
                return Err(MarketDataError::ChannelClosed);
            }
            retry = next_reconnect_delay(retry, connected_for);
            sleep(retry).await;
        }
    }
    async fn subscribe_quotes(
        &self,
        instruments: &[Instrument],
        events: Sender<MarketDataEvent>,
    ) -> Result<(), MarketDataError> {
        if instruments.is_empty() {
            return Ok(());
        }
        if instruments.len() > 1000 {
            return Err(MarketDataError::Payload(
                "Binance combined ticker feed supports at most 1000 instruments per connection"
                    .to_owned(),
            ));
        }
        for instrument in instruments {
            Self::validate_instrument(instrument)?;
        }

        for chunk in instruments.chunks(20) {
            match self.fetch_quotes(chunk).await {
                Ok(quotes) => {
                    for quote in quotes {
                        if events.send(MarketDataEvent::Quote(quote)).is_err() {
                            return Err(MarketDataError::ChannelClosed);
                        }
                    }
                }
                Err(error) => {
                    for instrument in chunk {
                        let _ = events.send(MarketDataEvent::Error {
                            instrument: Some(instrument.clone()),
                            message: error.to_string(),
                        });
                    }
                }
            }
        }

        let streams = instruments
            .iter()
            .map(|instrument| format!("{}@ticker", instrument.symbol.to_ascii_lowercase()))
            .collect::<Vec<_>>()
            .join("/");
        let stream_url = format!("{COMBINED_STREAM_BASE}?streams={streams}");
        let mut retry = Duration::from_secs(1);

        loop {
            let mut connected_for = None;
            for instrument in instruments {
                if events
                    .send(MarketDataEvent::ConnectionStatus {
                        instrument: instrument.clone(),
                        channel: MarketDataChannel::Watchlist,
                        status: "Connecting quotes".to_owned(),
                    })
                    .is_err()
                {
                    return Err(MarketDataError::ChannelClosed);
                }
            }

            match timeout(Duration::from_secs(10), connect_async(&stream_url)).await {
                Ok(Ok((mut socket, _))) => {
                    let connected_at = Instant::now();
                    let mut disconnect_reason = "stream ended".to_owned();
                    for instrument in instruments {
                        let _ = events.send(MarketDataEvent::ConnectionStatus {
                            instrument: instrument.clone(),
                            channel: MarketDataChannel::Watchlist,
                            status: "Live quotes".to_owned(),
                        });
                    }

                    while let Some(message) = socket.next().await {
                        match message {
                            Ok(Message::Text(payload)) => {
                                let envelope: CombinedQuoteEnvelope =
                                    match serde_json::from_str(payload.as_str()) {
                                        Ok(envelope) => envelope,
                                        Err(error) => {
                                            let _ = events.send(MarketDataEvent::Error {
                                                instrument: None,
                                                message: format!(
                                                    "Invalid Binance ticker event: {error}"
                                                ),
                                            });
                                            continue;
                                        }
                                    };
                                let Some(instrument) = instruments.iter().find(|instrument| {
                                    instrument
                                        .symbol
                                        .eq_ignore_ascii_case(&envelope.data.symbol)
                                }) else {
                                    continue;
                                };

                                let last_price =
                                    match Self::decimal(&envelope.data.last_price, "last price") {
                                        Ok(value) => value,
                                        Err(error) => {
                                            let _ = events.send(MarketDataEvent::Error {
                                                instrument: Some(instrument.clone()),
                                                message: error.to_string(),
                                            });
                                            continue;
                                        }
                                    };
                                let price_change_percent = match Self::decimal(
                                    &envelope.data.price_change_percent,
                                    "24h price change percent",
                                ) {
                                    Ok(value) => value,
                                    Err(error) => {
                                        let _ = events.send(MarketDataEvent::Error {
                                            instrument: Some(instrument.clone()),
                                            message: error.to_string(),
                                        });
                                        continue;
                                    }
                                };
                                let quote = MarketQuote {
                                    instrument: instrument.clone(),
                                    last_price,
                                    price_change_percent: Some(price_change_percent),
                                    event_time_ms: envelope.data.event_time,
                                };
                                if events.send(MarketDataEvent::Quote(quote)).is_err() {
                                    return Err(MarketDataError::ChannelClosed);
                                }
                            }
                            Ok(Message::Ping(payload)) => {
                                if let Err(error) = socket.send(Message::Pong(payload)).await {
                                    disconnect_reason = format!("failed to answer ping: {error}");
                                    break;
                                }
                            }
                            Ok(Message::Close(frame)) => {
                                disconnect_reason = frame
                                    .map(|frame| {
                                        format!("server closed connection: {}", frame.reason)
                                    })
                                    .unwrap_or_else(|| "server closed connection".to_owned());
                                break;
                            }
                            Err(error) => {
                                disconnect_reason = error.to_string();
                                break;
                            }
                            _ => {}
                        }
                    }
                    connected_for = Some(connected_at.elapsed());
                    for instrument in instruments {
                        let _ = events.send(MarketDataEvent::ConnectionStatus {
                            instrument: instrument.clone(),
                            channel: MarketDataChannel::Watchlist,
                            status: format!("Disconnected quotes: {disconnect_reason}"),
                        });
                    }
                }
                Ok(Err(error)) => {
                    for instrument in instruments {
                        let _ = events.send(MarketDataEvent::ConnectionStatus {
                            instrument: instrument.clone(),
                            channel: MarketDataChannel::Watchlist,
                            status: format!("Disconnected quotes: {error}"),
                        });
                    }
                }
                Err(_) => {
                    for instrument in instruments {
                        let _ = events.send(MarketDataEvent::ConnectionStatus {
                            instrument: instrument.clone(),
                            channel: MarketDataChannel::Watchlist,
                            status: "Disconnected quotes: connection timeout".to_owned(),
                        });
                    }
                }
            }

            for instrument in instruments {
                if events
                    .send(MarketDataEvent::ConnectionStatus {
                        instrument: instrument.clone(),
                        channel: MarketDataChannel::Watchlist,
                        status: "Reconnecting quotes".to_owned(),
                    })
                    .is_err()
                {
                    return Err(MarketDataError::ChannelClosed);
                }
            }
            retry = next_reconnect_delay(retry, connected_for);
            sleep(retry).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        BinanceSpotProvider, RawKline, STABLE_CONNECTION_DURATION, StreamEnvelope, Timeframe,
        next_kline_start_time, next_reconnect_delay,
    };
    use std::time::Duration;

    #[test]
    fn pagination_cursor_advances_past_last_open_time_without_interval_assumptions() {
        let candle = |open_time_ms| super::Candle {
            open_time_ms,
            close_time_ms: open_time_ms,
            open: "1".parse().unwrap(),
            high: "1".parse().unwrap(),
            low: "1".parse().unwrap(),
            close: "1".parse().unwrap(),
            volume: "1".parse().unwrap(),
            is_closed: true,
        };

        assert_eq!(next_kline_start_time(&[candle(1_000)], 0), Some(1_001));
        assert_eq!(next_kline_start_time(&[candle(1_000)], 1_000), Some(1_001));
        assert_eq!(next_kline_start_time(&[], 1_000), None);
        assert_eq!(next_kline_start_time(&[candle(i64::MAX)], 1_000), None);
    }

    #[test]
    fn reconnect_backoff_grows_after_short_connections() {
        assert_eq!(
            next_reconnect_delay(Duration::from_secs(1), Some(Duration::from_secs(5))),
            Duration::from_secs(2)
        );
        assert_eq!(
            next_reconnect_delay(Duration::from_secs(20), None),
            Duration::from_secs(30)
        );
    }

    #[test]
    fn reconnect_backoff_resets_after_stable_connection() {
        assert_eq!(
            next_reconnect_delay(Duration::from_secs(30), Some(STABLE_CONNECTION_DURATION)),
            Duration::from_secs(1)
        );
    }

    #[test]
    fn parses_rest_kline_with_decimal_precision() {
        let raw: RawKline = (
            1_700_000_000_000,
            "100.12000000".to_owned(),
            "105.50000000".to_owned(),
            "99.99000000".to_owned(),
            "103.25000000".to_owned(),
            "12.34560000".to_owned(),
            1_700_086_399_999,
            "0".to_owned(),
            0,
            "0".to_owned(),
            "0".to_owned(),
            "0".to_owned(),
        );

        let candle = BinanceSpotProvider::parse_kline(raw).expect("valid kline");
        assert_eq!(candle.open.to_string(), "100.12000000");
        assert_eq!(candle.close.to_string(), "103.25000000");
        assert!(candle.is_closed);
    }

    #[test]
    fn rest_kline_closure_respects_inclusive_close_timestamp() {
        let raw = |close_time_ms| {
            (
                1_700_000_000_000,
                "100.0".to_owned(),
                "101.0".to_owned(),
                "99.0".to_owned(),
                "100.5".to_owned(),
                "12.5".to_owned(),
                close_time_ms,
                "0".to_owned(),
                0,
                "0".to_owned(),
                "0".to_owned(),
                "0".to_owned(),
            )
        };

        let at_close = BinanceSpotProvider::parse_kline_at(raw(5_000), 5_000)
            .expect("valid kline at close boundary");
        let after_close = BinanceSpotProvider::parse_kline_at(raw(5_000), 5_001)
            .expect("valid kline after close boundary");
        let before_close = BinanceSpotProvider::parse_kline_at(raw(5_000), 4_999)
            .expect("valid kline before close boundary");

        assert!(!at_close.is_closed, "close time is inclusive");
        assert!(!before_close.is_closed);
        assert!(after_close.is_closed);
    }

    #[test]
    fn parses_live_kline_and_open_candle_state() {
        let payload = r#"{"E":1700000000123,"k":{"t":1700000000000,"T":1700000059999,"o":"100.0","h":"101.0","l":"99.0","c":"100.5","v":"12.5","x":false}}"#;
        let event: StreamEnvelope = serde_json::from_str(payload).expect("valid stream event");
        let candle = BinanceSpotProvider::parse_stream_kline(event.kline.expect("kline payload"))
            .expect("valid candle");
        assert_eq!(candle.close.to_string(), "100.5");
        assert!(!candle.is_closed);
    }

    #[test]
    fn ignores_stream_control_events_without_a_kline() {
        let event: StreamEnvelope =
            serde_json::from_str(r#"{"e":"serverShutdown","E":1700000000123}"#)
                .expect("valid control event");
        assert!(event.kline.is_none());
    }

    #[test]
    fn preserves_provider_specific_month_and_day_interval_formatting() {
        assert_eq!(BinanceSpotProvider::interval(&Timeframe::new("1m")), "1m");
        assert_eq!(BinanceSpotProvider::interval(&Timeframe::new("1M")), "1M");
        assert_eq!(BinanceSpotProvider::interval(&Timeframe::new("1D")), "1d");
        assert_eq!(BinanceSpotProvider::interval(&Timeframe::new("3D")), "3d");
        assert_eq!(BinanceSpotProvider::interval(&Timeframe::new("1W")), "1w");
    }

    #[test]
    fn spot_adapter_rejects_futures_instruments() {
        let mut instrument = super::Instrument::binance_spot("BTCUSDT");
        instrument.market = super::MarketKind::UsdMarginedFutures;
        assert!(BinanceSpotProvider::validate_instrument(&instrument).is_err());
    }

    #[test]
    fn parses_batched_rest_ticker_fields() {
        let payload = r#"{"symbol":"BTCUSDT","lastPrice":"48100.41000000","priceChangePercent":"-1.563","closeTime":1798586784010}"#;
        let ticker: super::Ticker24h = serde_json::from_str(payload).expect("valid REST ticker");

        assert_eq!(ticker.symbol, "BTCUSDT");
        assert_eq!(ticker.last_price, "48100.41000000");
        assert_eq!(ticker.price_change_percent, "-1.563");
        assert_eq!(ticker.close_time, 1_798_586_784_010);
    }

    #[test]
    fn parses_combined_websocket_ticker_payload() {
        let payload = r#"{"stream":"btcusdt@ticker","data":{"e":"24hrTicker","E":1798586786016,"s":"BTCUSDT","p":"-749.21","P":"-1.534","w":"48518.27","x":"48856.32","c":"48106.99","Q":"0.1","b":"48106.99","B":"1.0","a":"48107.00","A":"0.5","o":"48856.20","h":"49299.99","l":"47735.60","v":"19076.06","q":"925537748.91","O":1798500386007,"C":1798586786016,"F":1,"L":2,"n":2}}"#;
        let event: super::CombinedQuoteEnvelope =
            serde_json::from_str(payload).expect("valid combined ticker event");

        assert_eq!(event.data.symbol, "BTCUSDT");
        assert_eq!(event.data.last_price, "48106.99");
        assert_eq!(event.data.price_change_percent, "-1.534");
        assert_eq!(event.data.event_time, 1_798_586_786_016);
    }
}
