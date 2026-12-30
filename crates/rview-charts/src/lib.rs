//! Native Rust financial chart engine.
//!
//! The behavioral reference is TradingView Lightweight Charts 5.4.0. This is
//! an idiomatic Rust implementation, not a JavaScript or HTML Canvas wrapper.
//! The crate is independent of market-data providers and desktop UI frameworks.
//!
//! # Quick start
//!
//!     use rview_charts::{Chart, ChartOptions, CandlestickData, SeriesData, SeriesKind, Time};
//!     let mut chart = Chart::new(ChartOptions::default());
//!     let candles = chart.add_series(SeriesKind::Candlestick);
//!     chart.set_data(candles, vec![SeriesData::Candlestick(CandlestickData {
//!         time: Time::UtcTimestamp(1_735_689_600),
//!         open: 100.0, high: 112.0, low: 98.0, close: 108.0,
//!     })]).expect("valid sample data");
//!
//! # Architecture
//!
//! - chart owns chart lifecycle and series orchestration.
//! - data defines provider-neutral time-series values.
//! - series defines series kinds and stable identifiers.
//! - time defines horizontal time values.
//! - scales and rendering are isolated boundaries for future milestones.

pub mod chart;
pub mod data;
pub mod error;
pub mod rendering;
pub mod scales;
pub mod series;
pub mod time;

pub use chart::{
    BaseLineDescriptor, Chart, ChartLocale, ChartOptions, ChartPane, ChartPaneLayout, ChartSeries,
    LastPriceLine, LastValueLabel, PaneId, PaneOptions, PriceLine, PriceLineDescriptor,
    PriceLineId, PriceLineOptions, PriceMarker, PriceMarkerDescriptor, PriceMarkerId,
    PriceMarkerOptions, TimeFormatterFn, TimeTick, TimeTickFormatterFn, TimeTickKind,
    TimeTickMarkType, format_time_label,
};
pub use data::{BarData, CandlestickData, HistogramData, LineData, SeriesData, to_heikin_ashi};
pub use error::{ChartError, DataError};
pub use rendering::{
    AreaStyle, BarStyle, CandlestickStyle, ChartLayout, Color, DrawCommand, HistogramStyle,
    LayoutOptions, MarkerShape, PaneLayoutSpec, Point, PriceLinePattern, PriceLineStyle, Rect,
    SeriesMarker, layout_panes, render_area, render_bars, render_candlesticks, render_crosshair,
    render_histogram, render_line, render_line_styled, render_markers, render_price_line,
    render_series, render_series_with_logical_indices, render_series_with_pixel_ratio,
};
pub use scales::{
    AutoScaleMargins, LogicalRange, NumberFormat, PriceFormat, PriceFormatKind, PriceFormatterFn,
    PriceRange, PriceScale, PriceScaleMode, PriceScaleOptions, PriceScalePosition, PriceTick,
    ScaleMargins, TickmarksPriceFormatterFn, TimeScale, TimeScaleOptions,
};
pub use series::{
    AreaSeriesOptions, HistogramSeriesOptions, LineStyle, SeriesId, SeriesKind, SeriesOptions,
};
pub use time::{BusinessDay, Time, UtcTimestamp};
