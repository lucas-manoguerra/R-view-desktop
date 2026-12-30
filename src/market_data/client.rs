use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::Duration,
};

use tokio::{
    runtime::Builder,
    sync::mpsc as tokio_mpsc,
    task::{JoinHandle, JoinSet},
    time::sleep,
};

use super::{
    model::{Candle, Instrument, MarketQuote, Timeframe},
    registry::ProviderRegistry,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarketDataChannel {
    Chart,
    Watchlist,
}

#[derive(Debug, Clone)]
pub enum MarketDataEvent {
    History {
        instrument: Instrument,
        timeframe: String,
        candles: Vec<Candle>,
        generation: u64,
    },
    Kline {
        instrument: Instrument,
        timeframe: String,
        candle: Candle,
        event_time_ms: i64,
        generation: u64,
    },
    /// Quote fetched for the active chart selection.
    ///
    /// The generation prevents a delayed REST response from a previous selection
    /// from changing the active chart's displayed price.
    ChartQuote { quote: MarketQuote, generation: u64 },
    /// Quote updates shared by watchlists, independent of chart selection.
    Quote(MarketQuote),
    ConnectionStatus {
        instrument: Instrument,
        channel: MarketDataChannel,
        status: String,
    },
    /// Connection state emitted by the chart stream that created this generation.
    ///
    /// The UI must discard this event when its generation no longer matches the
    /// active chart selection, even if the instrument has since been reselected.
    ChartStatus {
        instrument: Instrument,
        generation: u64,
        status: String,
    },
    /// A chart-scoped failure associated with one specific selection generation.
    ///
    /// Unlike provider-wide and watchlist errors, this event is safe to apply only
    /// while its generation and instrument still identify the active chart.
    ChartError {
        instrument: Instrument,
        generation: u64,
        message: String,
    },
    Instruments {
        query: String,
        instruments: Vec<Instrument>,
    },
    Error {
        instrument: Option<Instrument>,
        message: String,
    },
}

enum Command {
    Subscribe {
        instrument: Instrument,
        timeframe: Timeframe,
        generation: u64,
    },
    SearchInstruments {
        query: String,
    },
    UpdateWatchlist {
        instruments: Vec<Instrument>,
    },
    Shutdown,
}

#[derive(Clone)]
pub struct MarketDataHandle {
    commands: tokio_mpsc::UnboundedSender<Command>,
    generation: Arc<AtomicU64>,
}

impl MarketDataHandle {
    /// Starts a chart selection and returns its monotonically increasing generation.
    ///
    /// Consumers should ignore history and kline events from older generations to
    /// prevent delayed responses from updating a newly selected chart.
    pub fn subscribe(&self, instrument: Instrument, timeframe: Timeframe) -> u64 {
        let generation = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
        let _ = self.commands.send(Command::Subscribe {
            instrument,
            timeframe,
            generation,
        });
        generation
    }

    pub fn search_instruments(&self, query: impl Into<String>) {
        let _ = self.commands.send(Command::SearchInstruments {
            query: query.into(),
        });
    }

    pub fn update_watchlist(&self, instruments: Vec<Instrument>) {
        let _ = self.commands.send(Command::UpdateWatchlist { instruments });
    }
}

/// Owns a low-footprint Tokio runtime on a dedicated thread and an event receiver
/// consumed by the UI. A caller can provide additional provider adapters at startup.
pub struct MarketDataClient {
    pub handle: MarketDataHandle,
    pub events: Receiver<MarketDataEvent>,
    worker: Option<thread::JoinHandle<()>>,
}

impl MarketDataClient {
    /// Requests an orderly worker shutdown and waits for its runtime thread to exit.
    ///
    /// The operation is idempotent. Active provider tasks are aborted by the worker
    /// before its Tokio runtime is dropped. Call this only from outside the worker
    /// thread; the client owns that thread and never exposes its join handle.
    pub fn shutdown(&mut self) {
        let _ = self.handle.commands.send(Command::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Drop for MarketDataClient {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl MarketDataClient {
    /// Starts the market-data worker with the application's default providers.
    ///
    /// The returned client owns the worker thread and must remain alive while its
    /// handle and event receiver are in use. Dropping it requests shutdown and
    /// joins the worker.
    pub fn start() -> Self {
        Self::start_with_registry(ProviderRegistry::with_defaults())
    }

    /// Starts the worker with a caller-configured provider registry.
    ///
    /// # Parameters
    ///
    /// - registry: provider adapters available to chart and watchlist requests.
    ///
    /// # Returns
    ///
    /// A client that owns the worker thread, command handle and event receiver.
    pub fn start_with_registry(registry: ProviderRegistry) -> Self {
        let (command_tx, mut command_rx) = tokio_mpsc::unbounded_channel();
        let (event_tx, event_rx): (Sender<MarketDataEvent>, Receiver<MarketDataEvent>) =
            mpsc::channel();
        let handle = MarketDataHandle {
            commands: command_tx,
            generation: Arc::new(AtomicU64::new(0)),
        };

        let worker = thread::Builder::new()
            .name("r-view-market-data".to_owned())
            .spawn(move || {
                let runtime = Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("market data Tokio runtime should initialize");

                runtime.block_on(async move {
                    let mut active_feed: Option<JoinHandle<()>> = None;
                    let mut active_history: Option<JoinHandle<()>> = None;
                    let mut active_chart_quote: Option<JoinHandle<()>> = None;
                    let mut active_search: Option<JoinHandle<()>> = None;
                    let mut active_watchlist_feed: Option<JoinHandle<()>> = None;

                    while let Some(command) = command_rx.recv().await {
                        match command {
                            Command::SearchInstruments { query } => {
                                if let Some(task) = active_search.take() {
                                    task.abort();
                                }
                                let providers = registry.all();
                                let search_events = event_tx.clone();
                                active_search = Some(tokio::spawn(async move {
                                    sleep(Duration::from_millis(250)).await;
                                    let mut instruments = Vec::new();
                                    for provider in providers {
                                        match provider.search_instruments(&query).await {
                                            Ok(mut found) => instruments.append(&mut found),
                                            Err(error) => {
                                                let _ =
                                                    search_events.send(MarketDataEvent::Error {
                                                        instrument: None,
                                                        message: error.to_string(),
                                                    });
                                            }
                                        }
                                    }
                                    let _ = search_events
                                        .send(MarketDataEvent::Instruments { query, instruments });
                                }));
                            }
                            Command::Shutdown => break,
                            Command::UpdateWatchlist { instruments } => {
                                if let Some(task) = active_watchlist_feed.take() {
                                    task.abort();
                                }

                                let mut grouped = HashMap::<String, Vec<Instrument>>::new();
                                for instrument in instruments {
                                    grouped
                                        .entry(instrument.provider.0.clone())
                                        .or_default()
                                        .push(instrument);
                                }

                                let mut provider_groups = Vec::new();
                                for (provider_id, instruments) in grouped {
                                    if let Some(provider) = registry.get(&provider_id) {
                                        provider_groups.push((provider, instruments));
                                    } else {
                                        for instrument in instruments {
                                            let _ = event_tx.send(MarketDataEvent::Error {
                                                instrument: Some(instrument),
                                                message: format!(
                                                    "Unknown market data provider: {provider_id}"
                                                ),
                                            });
                                        }
                                    }
                                }

                                let watchlist_events = event_tx.clone();
                                active_watchlist_feed = Some(tokio::spawn(async move {
                                    let mut tasks = JoinSet::new();
                                    for (provider, instruments) in provider_groups {
                                        let events = watchlist_events.clone();
                                        tasks.spawn(async move {
                                            if let Err(error) = provider
                                                .subscribe_quotes(&instruments, events.clone())
                                                .await
                                            {
                                                for instrument in instruments {
                                                    let _ = events.send(MarketDataEvent::Error {
                                                        instrument: Some(instrument),
                                                        message: error.to_string(),
                                                    });
                                                }
                                            }
                                        });
                                    }
                                    while tasks.join_next().await.is_some() {}
                                }));
                            }
                            Command::Subscribe {
                                instrument,
                                timeframe,
                                generation,
                            } => {
                                let provider_id = instrument.provider.0.clone();
                                if let Some(task) = active_feed.take() {
                                    task.abort();
                                }
                                if let Some(task) = active_history.take() {
                                    task.abort();
                                }
                                if let Some(task) = active_chart_quote.take() {
                                    task.abort();
                                }

                                let Some(provider) = registry.get(&provider_id) else {
                                    let _ = event_tx.send(MarketDataEvent::ChartError {
                                        instrument: instrument.clone(),
                                        generation,
                                        message: format!(
                                            "Unknown market data provider: {provider_id}"
                                        ),
                                    });
                                    continue;
                                };

                                let quote_provider = provider.clone();
                                let quote_events = event_tx.clone();
                                let quote_instrument = instrument.clone();
                                active_chart_quote = Some(tokio::spawn(async move {
                                    match quote_provider.fetch_quote(&quote_instrument).await {
                                        Ok(quote) => {
                                            let _ =
                                                quote_events.send(MarketDataEvent::ChartQuote {
                                                    quote,
                                                    generation,
                                                });
                                        }
                                        Err(error) => {
                                            let _ =
                                                quote_events.send(MarketDataEvent::ChartError {
                                                    instrument: quote_instrument,
                                                    generation,
                                                    message: error.to_string(),
                                                });
                                        }
                                    }
                                }));

                                let history_provider = provider.clone();
                                let history_events = event_tx.clone();
                                let history_instrument = instrument.clone();
                                let history_timeframe = timeframe.clone();
                                let history_interval = timeframe.0.clone();
                                active_history = Some(tokio::spawn(async move {
                                    match history_provider
                                        .fetch_klines(&history_instrument, &history_timeframe, 500)
                                        .await
                                    {
                                        Ok(candles) => {
                                            let _ = history_events.send(MarketDataEvent::History {
                                                instrument: history_instrument,
                                                timeframe: history_interval,
                                                candles,
                                                generation,
                                            });
                                        }
                                        Err(error) => {
                                            let _ =
                                                history_events.send(MarketDataEvent::ChartError {
                                                    instrument: history_instrument,
                                                    generation,
                                                    message: error.to_string(),
                                                });
                                        }
                                    }
                                }));

                                let stream_provider = provider;
                                let stream_events = event_tx.clone();
                                active_feed = Some(tokio::spawn(async move {
                                    let stream_instrument = instrument;
                                    if let Err(error) = stream_provider
                                        .subscribe_klines(
                                            &stream_instrument,
                                            &timeframe,
                                            generation,
                                            stream_events.clone(),
                                        )
                                        .await
                                    {
                                        let _ = stream_events.send(MarketDataEvent::ChartError {
                                            instrument: stream_instrument,
                                            generation,
                                            message: error.to_string(),
                                        });
                                    }
                                }));
                            }
                        }
                    }

                    if let Some(task) = active_feed {
                        task.abort();
                    }
                    if let Some(task) = active_history {
                        task.abort();
                    }
                    if let Some(task) = active_chart_quote {
                        task.abort();
                    }
                    if let Some(task) = active_search {
                        task.abort();
                    }
                    if let Some(task) = active_watchlist_feed {
                        task.abort();
                    }
                });
            })
            .expect("market data worker thread should spawn");

        Self {
            handle,
            events: event_rx,
            worker: Some(worker),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Command, MarketDataClient, MarketDataEvent, MarketDataHandle};
    use crate::market_data::{
        MarketDataError, MarketDataProvider, ProviderRegistry,
        model::{Candle, Instrument, MarketQuote, Timeframe},
    };
    use async_trait::async_trait;
    use std::{
        future::pending,
        sync::{
            Arc,
            atomic::{AtomicU64, AtomicUsize, Ordering},
            mpsc as std_mpsc,
        },
        time::Duration,
    };
    use tokio::sync::mpsc;

    struct CancellationProbe {
        cancelled: Arc<AtomicUsize>,
    }

    impl Drop for CancellationProbe {
        fn drop(&mut self) {
            self.cancelled.fetch_add(1, Ordering::SeqCst);
        }
    }

    struct PendingProvider {
        started: std_mpsc::Sender<&'static str>,
        cancelled: Arc<AtomicUsize>,
    }

    impl PendingProvider {
        async fn wait_forever<T>(&self, operation: &'static str) -> T {
            let _ = self.started.send(operation);
            let _probe = CancellationProbe {
                cancelled: self.cancelled.clone(),
            };
            pending().await
        }
    }

    #[async_trait]
    impl MarketDataProvider for PendingProvider {
        fn id(&self) -> &'static str {
            "test-provider"
        }

        async fn search_instruments(
            &self,
            _query: &str,
        ) -> Result<Vec<Instrument>, MarketDataError> {
            self.wait_forever("search").await
        }

        async fn fetch_klines(
            &self,
            _instrument: &Instrument,
            _timeframe: &Timeframe,
            _limit: u16,
        ) -> Result<Vec<Candle>, MarketDataError> {
            self.wait_forever("history").await
        }

        async fn fetch_quote(
            &self,
            _instrument: &Instrument,
        ) -> Result<MarketQuote, MarketDataError> {
            self.wait_forever("quote").await
        }

        async fn subscribe_klines(
            &self,
            _instrument: &Instrument,
            _timeframe: &Timeframe,
            _generation: u64,
            _events: std_mpsc::Sender<MarketDataEvent>,
        ) -> Result<(), MarketDataError> {
            self.wait_forever("klines").await
        }

        async fn subscribe_quotes(
            &self,
            _instruments: &[Instrument],
            _events: std_mpsc::Sender<MarketDataEvent>,
        ) -> Result<(), MarketDataError> {
            self.wait_forever("watchlist").await
        }
    }

    #[test]
    fn shutdown_is_idempotent_and_closes_the_event_channel() {
        let mut client = MarketDataClient::start();

        client.shutdown();
        client.shutdown();

        assert!(client.worker.is_none());
        assert!(matches!(
            client.events.try_recv(),
            Err(std::sync::mpsc::TryRecvError::Disconnected)
        ));
    }

    #[test]
    fn shutdown_cancels_all_active_provider_operations() {
        let (started_tx, started_rx) = std_mpsc::channel();
        let cancelled = Arc::new(AtomicUsize::new(0));
        let provider = Arc::new(PendingProvider {
            started: started_tx,
            cancelled: cancelled.clone(),
        });
        let mut registry = ProviderRegistry::new();
        registry
            .register(provider)
            .expect("test provider should register");
        let mut client = MarketDataClient::start_with_registry(registry);

        let mut bitcoin = Instrument::binance_spot("BTCUSDT");
        bitcoin.provider.0 = "test-provider".to_owned();
        let mut ethereum = Instrument::binance_spot("ETHUSDT");
        ethereum.provider.0 = "test-provider".to_owned();

        client.handle.search_instruments("BTC");
        client.handle.update_watchlist(vec![ethereum]);
        client.handle.subscribe(bitcoin, Timeframe::new("1m"));

        let mut started = Vec::new();
        for _ in 0..5 {
            started.push(
                started_rx
                    .recv_timeout(Duration::from_secs(2))
                    .expect("every provider operation should start"),
            );
        }
        started.sort_unstable();
        assert_eq!(
            started,
            ["history", "klines", "quote", "search", "watchlist"]
        );

        client.shutdown();

        assert_eq!(
            cancelled.load(Ordering::SeqCst),
            5,
            "shutdown must drop every active provider future"
        );
        assert!(client.events.try_recv().is_err());
    }

    #[test]
    fn rapid_a_b_a_chart_selections_receive_distinct_generations() {
        let (commands, mut receiver) = mpsc::unbounded_channel();
        let handle = MarketDataHandle {
            commands,
            generation: Arc::new(AtomicU64::new(0)),
        };
        let bitcoin = Instrument::binance_spot("BTCUSDT");
        let ethereum = Instrument::binance_spot("ETHUSDT");
        let timeframe = Timeframe::new("1h");

        let first = handle.subscribe(bitcoin.clone(), timeframe.clone());
        let second = handle.subscribe(ethereum, timeframe.clone());
        let third = handle.subscribe(bitcoin, timeframe);

        assert_eq!([first, second, third], [1, 2, 3]);
        for expected_generation in 1..=3 {
            assert!(matches!(
                receiver.try_recv(),
                Ok(Command::Subscribe { generation, .. }) if generation == expected_generation
            ));
        }
        assert!(receiver.try_recv().is_err());
    }
}
