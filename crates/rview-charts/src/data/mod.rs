//! Time-series data structures accepted by chart series.

mod heikin_ashi;
pub use heikin_ashi::to_heikin_ashi;

use crate::{error::DataError, rendering::Color, time::Time};

/// OHLC values for a candlestick series.
#[derive(Debug, Clone, PartialEq)]
pub struct CandlestickData {
    /// Time of this data point.
    pub time: Time,
    /// Opening price.
    pub open: f64,
    /// Highest price.
    pub high: f64,
    /// Lowest price.
    pub low: f64,
    /// Closing price.
    pub close: f64,
}

impl CandlestickData {
    /// Validates finite values and OHLC ordering.
    ///
    /// # Returns
    /// Ok when the candle is internally consistent, otherwise a DataError.
    pub fn validate(&self) -> Result<(), DataError> {
        for (field, value) in [
            ("open", self.open),
            ("high", self.high),
            ("low", self.low),
            ("close", self.close),
        ] {
            if !value.is_finite() {
                return Err(DataError::NonFiniteValue { field });
            }
        }
        if self.high < self.open.max(self.close) {
            return Err(DataError::HighBelowBody);
        }
        if self.low > self.open.min(self.close) {
            return Err(DataError::LowAboveBody);
        }
        Ok(())
    }
}

/// OHLC values for a bar series.
#[derive(Debug, Clone, PartialEq)]
pub struct BarData {
    /// Time of this data point.
    pub time: Time,
    /// Opening price.
    pub open: f64,
    /// Highest price.
    pub high: f64,
    /// Lowest price.
    pub low: f64,
    /// Closing price.
    pub close: f64,
}

impl BarData {
    /// Validates finite values and OHLC ordering.
    pub fn validate(&self) -> Result<(), DataError> {
        CandlestickData {
            time: self.time.clone(),
            open: self.open,
            high: self.high,
            low: self.low,
            close: self.close,
        }
        .validate()
    }
}

/// A single scalar value for a line series.
#[derive(Debug, Clone, PartialEq)]
pub struct LineData {
    /// Time of this data point.
    pub time: Time,
    /// Y-axis value.
    pub value: f64,
}

impl LineData {
    /// Rejects NaN and infinite values.
    pub fn validate(&self) -> Result<(), DataError> {
        if self.value.is_finite() {
            Ok(())
        } else {
            Err(DataError::NonFiniteValue { field: "value" })
        }
    }
}

/// A single scalar value for a histogram series.
#[derive(Debug, Clone, PartialEq)]
pub struct HistogramData {
    /// Time of this data point.
    pub time: Time,
    /// Histogram value.
    pub value: f64,
    /// Optional per-point color override, taking precedence over series colors.
    pub color: Option<Color>,
}

impl HistogramData {
    /// Rejects NaN and infinite values.
    pub fn validate(&self) -> Result<(), DataError> {
        if self.value.is_finite() {
            Ok(())
        } else {
            Err(DataError::InvalidValue { field: "histogram" })
        }
    }
}

/// Data point accepted by the currently implemented built-in series.
///
/// A missing timestamp is not represented as a point: sparse series therefore
/// connect their adjacent stored values across timestamps contributed by other
/// series. Explicit whitespace points preserve a time slot while interrupting
/// line/area continuity. Whitespace is valid for every series kind and carries
/// no numeric value; use it instead of `NaN` or infinity to represent a gap.
#[derive(Debug, Clone, PartialEq)]
pub enum SeriesData {
    /// Explicit empty time slot. It contributes to the chart-wide time scale,
    /// but has no price/value and breaks line/area continuity.
    Whitespace(Time),
    /// OHLC point rendered as a candle.
    Candlestick(CandlestickData),
    /// OHLC point rendered as an open-high-low-close bar.
    Bar(BarData),
    /// Scalar point rendered as a line.
    Line(LineData),
    /// Scalar point rendered as a filled area.
    Area(LineData),
    /// Scalar point rendered as a histogram column.
    Histogram(HistogramData),
}

impl SeriesData {
    /// Returns the horizontal time key of this point.
    #[must_use]
    pub fn time(&self) -> &Time {
        match self {
            Self::Whitespace(time) => time,
            Self::Candlestick(point) => &point.time,
            Self::Bar(point) => &point.time,
            Self::Line(point) | Self::Area(point) => &point.time,
            Self::Histogram(point) => &point.time,
        }
    }

    /// Checks the numeric invariants for this point.
    pub fn validate(&self) -> Result<(), DataError> {
        if !self.time().is_valid() {
            return Err(DataError::InvalidTime);
        }
        match self {
            Self::Whitespace(_) => Ok(()),
            Self::Candlestick(point) => point.validate(),
            Self::Bar(point) => point.validate(),
            Self::Line(point) | Self::Area(point) => point.validate(),
            Self::Histogram(point) => point.validate(),
        }
    }
}
