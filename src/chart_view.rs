//! Chart-view state, data adaptation, and rendering integration for the desktop app.
//!
//! The `cpui_adapter` submodule owns canvas rendering and input translation.
//! Persistent viewport policy and the reusable chart engine remain separate
//! from CPUI so another frontend can reuse the chart core.

use std::collections::BTreeMap;

use rust_decimal::prelude::ToPrimitive;
use rview_charts::{
    CandlestickData, Chart, ChartOptions, LogicalRange, PaneId, PriceRange, SeriesId, SeriesKind,
    Time, TimeScaleOptions,
};

use r_view_desktop::market_data::Candle;

pub(crate) mod cpui_adapter;
mod interactions;
mod overlays;
mod painting;
mod price_axis;
mod time_axis;

/// Converts provider candles into the chart engine's validated, decimal-free data model.
pub(crate) fn to_chart_data(candles: &[Candle]) -> Vec<CandlestickData> {
    candles
        .iter()
        .filter_map(|candle| {
            Some(CandlestickData {
                time: Time::UtcTimestamp(candle.open_time_ms / 1_000),
                open: candle.open.to_f64()?,
                high: candle.high.to_f64()?,
                low: candle.low.to_f64()?,
                close: candle.close.to_f64()?,
            })
        })
        .collect()
}

pub(crate) const TIME_SCALE_OPTIONS: TimeScaleOptions = TimeScaleOptions {
    bar_spacing: 6.0,
    min_bar_spacing: 2.0,
    max_bar_spacing: 24.0,
    right_offset: 15.0,
};

#[derive(Debug, Clone)]
pub(crate) struct ChartViewState {
    pub(crate) visible_range: Option<LogicalRange>,
    pub(crate) price_range: Option<PriceRange>,
    pub(crate) volume_price_range: Option<PriceRange>,
    /// Per-pane, per-scale manual ranges for auxiliary named price scales.
    pub(crate) manual_price_ranges: BTreeMap<(PaneId, String), PriceRange>,
    pub(crate) pane_resize_active: bool,
    /// Transient pointer capture for an explicit engine-owned price line.
    pub(crate) selected_price_line: Option<rview_charts::PriceLineId>,
    pub(crate) hovered_price_line: Option<rview_charts::PriceLineId>,
    pub(crate) dragging_price_line: bool,
    /// Draft used by the inline price-line title editor in the canvas context menu.
    pub(crate) price_line_title_draft: String,
    pub(crate) last_pointer: Option<(f32, f32)>,
    pub(crate) engine_chart: Chart,
    pub(crate) engine_series_id: Option<SeriesId>,
    pub(crate) engine_volume_series_id: Option<SeriesId>,
    pub(crate) engine_volume_pane_id: Option<PaneId>,
    pub(crate) engine_kind: Option<SeriesKind>,
    pub(crate) engine_data_len: usize,
    pub(crate) engine_volume_data_len: usize,
    pub(crate) engine_first_time: Option<Time>,
}

impl Default for ChartViewState {
    fn default() -> Self {
        Self {
            visible_range: None,
            price_range: None,
            volume_price_range: None,
            manual_price_ranges: BTreeMap::new(),
            pane_resize_active: false,
            selected_price_line: None,
            hovered_price_line: None,
            dragging_price_line: false,
            price_line_title_draft: String::new(),
            last_pointer: None,
            engine_chart: Chart::new(ChartOptions::default()),
            engine_series_id: None,
            engine_volume_series_id: None,
            engine_volume_pane_id: None,
            engine_kind: None,
            engine_data_len: 0,
            engine_volume_data_len: 0,
            engine_first_time: None,
        }
    }
}

impl ChartViewState {
    /// Clears instrument-bound viewport, engine data, overlays, and gesture state.
    ///
    /// App-level presentation preferences such as chart type and selected drawing
    /// tool intentionally live outside this state and therefore survive a reset.
    pub(crate) fn reset(&mut self) {
        self.visible_range = None;
        self.price_range = None;
        self.volume_price_range = None;
        self.manual_price_ranges.clear();
        self.pane_resize_active = false;
        self.selected_price_line = None;
        self.hovered_price_line = None;
        self.dragging_price_line = false;
        self.price_line_title_draft.clear();
        self.last_pointer = None;
        self.engine_chart = Chart::new(ChartOptions::default());
        self.engine_series_id = None;
        self.engine_volume_series_id = None;
        self.engine_volume_pane_id = None;
        self.engine_kind = None;
        self.engine_data_len = 0;
        self.engine_volume_data_len = 0;
        self.engine_first_time = None;
    }
}

pub(crate) fn clamp_chart_range(range: LogicalRange, width: f64, count: usize) -> LogicalRange {
    TIME_SCALE_OPTIONS
        .clamp_range(range, width, count)
        .unwrap_or(range)
}

pub(crate) fn initial_chart_range(width: f64, count: usize) -> LogicalRange {
    TIME_SCALE_OPTIONS
        .initial_range(width, count)
        .unwrap_or_else(|| LogicalRange::new(-0.5, count as f64 - 0.5).unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_range_uses_default_spacing_and_right_aligns() {
        let range = initial_chart_range(600.0, 1_000);
        assert!((range.length() - 100.0).abs() < f64::EPSILON);
        assert!((600.0 / range.length() - TIME_SCALE_OPTIONS.bar_spacing).abs() < f64::EPSILON);
        assert_eq!(range.to, 1_014.5);
    }

    #[test]
    fn initial_range_keeps_all_short_history_and_reserves_fifteen_right_slots() {
        let range = initial_chart_range(600.0, 20);
        assert_eq!(range.from, -0.5);
        assert_eq!(range.to, 34.5);
        let scale = rview_charts::TimeScale::new(range, 600.0).unwrap();
        let latest_candle_x = scale.logical_to_coordinate(19.0).unwrap();
        let right_edge_gap = 600.0 - latest_candle_x;
        assert!((right_edge_gap / scale.bar_spacing() - 15.5).abs() < 1e-9);
    }

    #[test]
    fn range_clamps_bar_spacing_and_stays_inside_history() {
        let narrow = clamp_chart_range(LogicalRange::new(500.0, 501.0).unwrap(), 600.0, 1_000);
        assert!((600.0 / narrow.length() - TIME_SCALE_OPTIONS.max_bar_spacing).abs() < 1e-9);

        let wide = clamp_chart_range(LogicalRange::new(500.0, 10_000.0).unwrap(), 600.0, 1_000);
        assert!((600.0 / wide.length() - TIME_SCALE_OPTIONS.min_bar_spacing).abs() < 1e-9);
        assert_eq!(wide.to, 800.0);
        assert!(wide.from >= -0.5);
    }

    #[test]
    fn converts_provider_candles_without_losing_timestamp_or_decimal_values() {
        use rust_decimal::Decimal;

        let source = [Candle {
            open_time_ms: 1_700_000_000_000,
            close_time_ms: 1_700_000_059_999,
            open: Decimal::new(42_123, 3),
            high: Decimal::new(42_500, 3),
            low: Decimal::new(41_900, 3),
            close: Decimal::new(42_250, 3),
            volume: Decimal::new(12_345, 2),
            is_closed: true,
        }];

        let converted = to_chart_data(&source);
        assert_eq!(converted.len(), 1);
        assert_eq!(converted[0].time, Time::UtcTimestamp(1_700_000_000));
        assert_eq!(converted[0].open, 42.123);
        assert_eq!(converted[0].high, 42.5);
        assert_eq!(converted[0].low, 41.9);
        assert_eq!(converted[0].close, 42.25);
    }

    #[test]
    fn formats_utc_dates_across_epoch_and_leap_day_boundaries() {
        assert_eq!(
            rview_charts::format_time_label(&Time::UtcTimestamp(0), false),
            "1970-01-01"
        );
        assert_eq!(
            rview_charts::format_time_label(&Time::UtcTimestamp(-1), false),
            "1969-12-31"
        );
        assert_eq!(
            rview_charts::format_time_label(&Time::UtcTimestamp(1_709_164_800), false),
            "2024-02-29"
        );
    }

    #[test]
    fn reset_clears_viewport_and_pointer_state() {
        let mut state = ChartViewState {
            visible_range: Some(LogicalRange::new(10.0, 20.0).unwrap()),
            price_range: Some(PriceRange::new(10.0, 20.0).unwrap()),
            volume_price_range: Some(PriceRange::new(0.0, 100.0).unwrap()),
            last_pointer: Some((100.0, 80.0)),
            ..ChartViewState::default()
        };
        state.pane_resize_active = true;
        state.engine_data_len = 12;
        state.engine_volume_data_len = 9;
        state.engine_kind = Some(SeriesKind::Candlestick);
        state.reset();
        assert_eq!(state.visible_range, None);
        assert_eq!(state.price_range, None);
        assert_eq!(state.volume_price_range, None);
        assert!(state.manual_price_ranges.is_empty());
        assert!(!state.pane_resize_active);
        assert_eq!(state.last_pointer, None);
        assert_eq!(state.engine_series_id, None);
        assert_eq!(state.engine_kind, None);
        assert_eq!(state.engine_data_len, 0);
        assert_eq!(state.engine_volume_data_len, 0);
        assert!(state.engine_chart.series_ids().is_empty());
    }
}
