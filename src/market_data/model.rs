use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// Stable provider identity; symbols are not globally unique across exchanges.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MarketProviderId(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarketKind {
    Spot,
    UsdMarginedFutures,
    CoinMarginedFutures,
    Forex,
    Equity,
    Index,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Instrument {
    pub provider: MarketProviderId,
    pub market: MarketKind,
    pub symbol: String,
    pub base_asset: Option<String>,
    pub quote_asset: Option<String>,
    pub display_name: Option<String>,
}

impl Instrument {
    pub fn binance_spot(symbol: impl Into<String>) -> Self {
        Self {
            provider: MarketProviderId("binance".to_owned()),
            market: MarketKind::Spot,
            symbol: symbol.into().to_ascii_uppercase(),
            base_asset: None,
            quote_asset: None,
            display_name: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timeframe(pub String);

impl Timeframe {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Candle {
    pub open_time_ms: i64,
    pub close_time_ms: i64,
    pub open: Decimal,
    pub high: Decimal,
    pub low: Decimal,
    pub close: Decimal,
    pub volume: Decimal,
    pub is_closed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketQuote {
    pub instrument: Instrument,
    pub last_price: Decimal,
    pub price_change_percent: Option<Decimal>,
    pub event_time_ms: i64,
}
