mod binance_spot;
mod client;
mod model;
mod provider;
mod registry;

pub use binance_spot::BinanceSpotProvider;
pub use client::{MarketDataChannel, MarketDataClient, MarketDataEvent, MarketDataHandle};
pub use model::{Candle, Instrument, MarketKind, MarketProviderId, MarketQuote, Timeframe};
pub use provider::{MarketDataError, MarketDataProvider};
pub use registry::{ProviderRegistry, ProviderRegistryError};
