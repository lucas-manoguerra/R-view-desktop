use std::{
    collections::HashMap,
    sync::mpsc::{self, Receiver, Sender},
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
    },
    Kline {
        instrument: Instrument,
        timeframe: String,
        candle: Candle,
        event_time_ms: i64,
    },
    Quote(MarketQuote),
    ConnectionStatus {
        instrument: Instrument,
        channel: MarketDataChannel,
        status: String,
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
    },
    SearchInstruments {
        query: String,
    },
    UpdateWatchlist {
        instruments: Vec<Instrument>,
    },
}

#[derive(Clone)]
pub struct MarketDataHandle {
    commands: tokio_mpsc::UnboundedSender<Command>,
}

impl MarketDataHandle {
    pub fn subscribe(&self, instrument: Instrument, timeframe: Timeframe) {
        let _ = self.commands.send(Command::Subscribe {
            instrument,
            timeframe,
        });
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
}

impl MarketDataClient {
    pub fn start() -> Self {
        Self::start_with_registry(ProviderRegistry::with_defaults())
    }

    pub fn start_with_registry(registry: ProviderRegistry) -> Self {
        let (command_tx, mut command_rx) = tokio_mpsc::unbounded_channel();
        let (event_tx, event_rx): (Sender<MarketDataEvent>, Receiver<MarketDataEvent>) =
            mpsc::channel();
        let handle = MarketDataHandle {
            commands: command_tx,
        };

        thread::Builder::new()
            .name("r-view-market-data".to_owned())
            .spawn(move || {
                let runtime = Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("market data Tokio runtime should initialize");

                runtime.block_on(async move {
                    let mut active_feed: Option<JoinHandle<()>> = None;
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
                            } => {
                                let provider_id = instrument.provider.0.clone();
                                if let Some(task) = active_feed.take() {
                                    task.abort();
                                }

                                let Some(provider) = registry.get(&provider_id) else {
                                    let _ = event_tx.send(MarketDataEvent::Error {
                                        instrument: Some(instrument.clone()),
                                        message: format!(
                                            "Unknown market data provider: {provider_id}"
                                        ),
                                    });
                                    continue;
                                };

                                let quote_provider = provider.clone();
                                let quote_events = event_tx.clone();
                                let quote_instrument = instrument.clone();
                                tokio::spawn(async move {
                                    match quote_provider.fetch_quote(&quote_instrument).await {
                                        Ok(quote) => {
                                            let _ =
                                                quote_events.send(MarketDataEvent::Quote(quote));
                                        }
                                        Err(error) => {
                                            let _ = quote_events.send(MarketDataEvent::Error {
                                                instrument: Some(quote_instrument),
                                                message: error.to_string(),
                                            });
                                        }
                                    }
                                });

                                let history_provider = provider.clone();
                                let history_events = event_tx.clone();
                                let history_instrument = instrument.clone();
                                let history_timeframe = timeframe.clone();
                                let history_interval = timeframe.0.clone();
                                tokio::spawn(async move {
                                    match history_provider
                                        .fetch_klines(&history_instrument, &history_timeframe, 500)
                                        .await
                                    {
                                        Ok(candles) => {
                                            let _ = history_events.send(MarketDataEvent::History {
                                                instrument: history_instrument,
                                                timeframe: history_interval,
                                                candles,
                                            });
                                        }
                                        Err(error) => {
                                            let _ = history_events.send(MarketDataEvent::Error {
                                                instrument: Some(history_instrument),
                                                message: error.to_string(),
                                            });
                                        }
                                    }
                                });

                                let stream_provider = provider;
                                let stream_events = event_tx.clone();
                                active_feed = Some(tokio::spawn(async move {
                                    let stream_instrument = instrument;
                                    if let Err(error) = stream_provider
                                        .subscribe_klines(
                                            &stream_instrument,
                                            &timeframe,
                                            stream_events.clone(),
                                        )
                                        .await
                                    {
                                        let _ = stream_events.send(MarketDataEvent::Error {
                                            instrument: Some(stream_instrument),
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
        }
    }
}
