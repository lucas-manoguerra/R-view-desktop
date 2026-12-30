//! Error types shared by the chart model and public API.

use std::fmt;

/// Errors produced while validating or mutating chart data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DataError {
    /// A point contains NaN or an infinite numeric value.
    NonFiniteValue { field: &'static str },
    /// Candle high is below its open or close.
    HighBelowBody,
    /// Candle low is above its open or close.
    LowAboveBody,
    /// Supplied history is not strictly ascending by time.
    NonAscendingTime,
    /// A series mixes UTC timestamps, business days or string time keys.
    MixedTimeRepresentation,
    /// A time key is not a valid timestamp or Gregorian calendar date.
    InvalidTime,
    /// Incremental update is older than the latest stored point.
    UpdateOlderThanLatest,
    /// Histogram value is invalid.
    InvalidValue { field: &'static str },
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteValue { field } => write!(f, "{field} must be finite"),
            Self::HighBelowBody => f.write_str("candle high must be >= open and close"),
            Self::LowAboveBody => f.write_str("candle low must be <= open and close"),
            Self::NonAscendingTime => f.write_str("series data must have strictly ascending times"),
            Self::MixedTimeRepresentation => {
                f.write_str("a series must use one consistent time representation")
            }
            Self::InvalidTime => {
                f.write_str("time must be a valid UTC timestamp or YYYY-MM-DD date")
            }
            Self::UpdateOlderThanLatest => {
                f.write_str("an update cannot be older than the latest data point")
            }
            Self::InvalidValue { field } => write!(f, "invalid numeric value for {field}"),
        }
    }
}

impl std::error::Error for DataError {}

/// Errors returned by chart-level operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChartError {
    /// The requested series identifier does not exist.
    UnknownSeries,
    /// The chart exhausted its monotonically increasing series identifier space.
    SeriesIdExhausted,
    /// The requested pane identifier does not exist.
    UnknownPane,
    /// The chart exhausted its monotonically increasing pane identifier space.
    PaneIdExhausted,
    /// The chart exhausted its monotonically increasing explicit price-line identifier space.
    PriceLineIdExhausted,
    /// The chart exhausted its monotonically increasing price-marker identifier space.
    PriceMarkerIdExhausted,
    /// Chart dimensions or sizing mode are invalid.
    InvalidChartOptions,
    /// A pane cannot be removed while it still contains series.
    PaneNotEmpty,
    /// The final remaining pane cannot be removed.
    LastPane,
    /// Pane layout options contain invalid values.
    InvalidPaneOptions,
    /// Series options contain an invalid price-scale identifier.
    InvalidSeriesOptions,
    /// Price-scale options or their identifier are invalid.
    InvalidPriceScaleOptions,
    /// The requested explicit price-line identifier does not exist.
    UnknownPriceLine,
    /// Explicit price-line options contain invalid values.
    InvalidPriceLineOptions,
    /// The requested price marker does not exist.
    UnknownPriceMarker,
    /// Price-marker options or their associated data point are invalid.
    InvalidPriceMarkerOptions,
    /// The point type does not match the series kind.
    SeriesTypeMismatch,
    /// The data point failed validation.
    InvalidData(DataError),
}

impl fmt::Display for ChartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownSeries => f.write_str("the requested series does not exist"),
            Self::SeriesIdExhausted => {
                f.write_str("the chart cannot allocate another unique series identifier")
            }
            Self::UnknownPane => f.write_str("the requested pane does not exist"),
            Self::PaneIdExhausted => {
                f.write_str("the chart cannot allocate another unique pane identifier")
            }
            Self::PriceLineIdExhausted => {
                f.write_str("the chart cannot allocate another unique price-line identifier")
            }
            Self::PriceMarkerIdExhausted => {
                f.write_str("the chart cannot allocate another unique price-marker identifier")
            }
            Self::InvalidChartOptions => {
                f.write_str("chart dimensions must be finite, non-negative and drawable")
            }
            Self::PaneNotEmpty => f.write_str("a pane containing series cannot be removed"),
            Self::LastPane => f.write_str("a chart must retain at least one pane"),
            Self::InvalidPaneOptions => {
                f.write_str("pane options must contain a finite positive stretch factor")
            }
            Self::InvalidSeriesOptions => {
                f.write_str("series options must contain a non-empty price-scale identifier")
            }
            Self::InvalidPriceScaleOptions => {
                f.write_str("price-scale options or identifier are invalid")
            }
            Self::UnknownPriceLine => f.write_str("the requested price line does not exist"),
            Self::InvalidPriceLineOptions => f.write_str("price-line options are invalid"),
            Self::UnknownPriceMarker => f.write_str("the requested price marker does not exist"),
            Self::InvalidPriceMarkerOptions => f.write_str("price-marker options are invalid or do not reference a data point in the owning series"),
            Self::SeriesTypeMismatch => f.write_str("data point type does not match series kind"),
            Self::InvalidData(error) => write!(f, "invalid chart data: {error}"),
        }
    }
}

impl std::error::Error for ChartError {}

impl From<DataError> for ChartError {
    fn from(error: DataError) -> Self {
        Self::InvalidData(error)
    }
}
