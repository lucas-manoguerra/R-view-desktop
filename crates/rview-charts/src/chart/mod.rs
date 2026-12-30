//! Chart lifecycle, options and series data orchestration.

mod autoscale;
mod pane;
mod pane_model;
mod price_line;
mod price_marker;
mod price_scale;
mod series;
mod time_axis;
pub use pane::{ChartPane, PaneId, PaneOptions};
pub use price_line::{PriceLine, PriceLineDescriptor, PriceLineId, PriceLineOptions};
pub use price_marker::{PriceMarker, PriceMarkerDescriptor, PriceMarkerId, PriceMarkerOptions};
pub use time_axis::{TimeTick, TimeTickKind, format_time_label};

use std::collections::BTreeMap;

use crate::{
    data::SeriesData,
    error::{ChartError, DataError},
    rendering::{PaneLayoutSpec, Rect, layout_panes},
    scales::{
        AutoScaleMargins, LogicalRange, PriceFormat, PriceRange, PriceScale, PriceScaleMode,
        PriceScaleOptions, PriceScalePosition,
    },
    series::{SeriesId, SeriesKind, SeriesOptions},
};

/// Locale presets shared by numeric and calendar labels across a chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChartLocale {
    /// English (United States): month/day/year and comma-grouped decimals.
    #[default]
    EnUs,
    /// Spanish (Argentina): day/month/year and point-grouped decimals.
    EsAr,
    /// German (Germany): day.month.year and point-grouped decimals.
    DeDe,
    /// French (France): day/month/year and narrow-space grouping.
    FrFr,
}

/// Semantic granularity supplied to a custom time-axis tick formatter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeTickMarkType {
    /// Hour, minute and second label for high-frequency intraday data.
    TimeWithSeconds,
    /// Hour and minute label.
    Time,
    /// Day number within a month.
    DayOfMonth,
    /// Localized abbreviated month name.
    Month,
    /// Calendar year.
    Year,
}

/// Formats one semantic time-axis tick.
///
/// The callback receives the original time value, the granularity selected by
/// the engine and the chart locale. Return `None` to use the built-in label.
///
/// # Parameters
/// - `time`: Original timestamp or calendar date represented by the tick.
/// - `mark_type`: Semantic granularity selected for this tick.
/// - `locale`: Locale configured on the chart.
///
/// # Returns
/// A complete custom label, or `None` to fall back to built-in formatting.
///
/// # Example
///     use rview_charts::{ChartLocale, Time, TimeTickMarkType};
///     fn compact_tick(time: &Time, kind: TimeTickMarkType, _: ChartLocale) -> Option<String> {
///         (kind == TimeTickMarkType::Year).then(|| format!("year:{time:?}"))
///     }
///
/// # Usage and guidance
/// Use a named function for reusable formatting. This is a function pointer,
/// so it cannot capture runtime state. Keep labels short enough to avoid
/// collisions; the host remains responsible for measuring and placing text.
pub type TimeTickFormatterFn =
    fn(&crate::time::Time, TimeTickMarkType, ChartLocale) -> Option<String>;

impl ChartLocale {
    /// Returns the numeric separator policy associated with this locale.
    #[must_use]
    pub const fn number_format(self) -> crate::scales::NumberFormat {
        match self {
            Self::EnUs => crate::scales::NumberFormat::en_us(),
            Self::EsAr => crate::scales::NumberFormat::es_ar(),
            Self::DeDe => crate::scales::NumberFormat::de_de(),
            Self::FrFr => crate::scales::NumberFormat::fr_fr(),
        }
    }
}

/// Formats a time value for the crosshair label.
///
/// The callback receives the original typed time value and returns the complete
/// display label, without additional locale or date-pattern processing.
///
/// # Parameters
/// - `time`: Original UTC timestamp, business day or validated ISO calendar date.
///
/// # Returns
/// Complete crosshair label text.
///
/// # Example
///     use rview_charts::{Chart, ChartOptions, Time};
///     fn format_epoch(time: &Time) -> String {
///         match time {
///             Time::UtcTimestamp(seconds) => format!("epoch:{seconds}"),
///             Time::BusinessDay(day) => format!("day:{day:?}"),
///             Time::String(date) => format!("date:{date}"),
///         }
///     }
///     let chart = Chart::new(ChartOptions {
///         time_formatter: Some(format_epoch),
///         ..ChartOptions::default()
///     });
///     assert_eq!(chart.format_time_label(&Time::UtcTimestamp(0), false), "epoch:0");
///
/// # Usage and guidance
/// This is a plain function pointer and cannot capture environment state. Use a
/// named function for reusable formatting logic. The callback is used for the
/// crosshair label only; time-axis tick labels continue to use built-in rules.
pub type TimeFormatterFn = fn(&crate::time::Time) -> String;

/// Initial chart dimensions and layout configuration.
#[derive(Debug, Clone)]
pub struct ChartOptions {
    /// Requested chart width in logical pixels.
    pub width: f64,
    /// Requested chart height in logical pixels.
    pub height: f64,
    /// Whether the host should resize the chart to its container.
    pub auto_size: bool,
    /// Locale used consistently for built-in numeric and calendar labels.
    pub locale: ChartLocale,
    /// Optional date pattern for crosshair and non-intraday time-axis labels, using
    /// `yyyy`, `yy`, `MMMM`, `MMM`, `MM` and `dd`. When absent, the selected
    /// locale's built-in date order and hierarchical time-axis labels are used.
    pub date_format: Option<String>,
    /// Optional custom crosshair formatter; when set, it takes precedence over
    /// `locale` and `date_format` for the crosshair time label only.
    pub time_formatter: Option<TimeFormatterFn>,
    /// Optional time-axis tick formatter. Returning `None` uses the built-in
    /// locale/date-pattern label for that tick.
    pub time_tick_formatter: Option<TimeTickFormatterFn>,
}

impl PartialEq for ChartOptions {
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width
            && self.height == other.height
            && self.auto_size == other.auto_size
            && self.locale == other.locale
            && self.date_format == other.date_format
            && match (self.time_tick_formatter, other.time_tick_formatter) {
                (Some(left), Some(right)) => std::ptr::fn_addr_eq(left, right),
                (None, None) => true,
                _ => false,
            }
            && match (self.time_formatter, other.time_formatter) {
                (Some(left), Some(right)) => std::ptr::fn_addr_eq(left, right),
                (None, None) => true,
                _ => false,
            }
    }
}

impl Default for ChartOptions {
    fn default() -> Self {
        Self {
            width: 0.0,
            height: 0.0,
            auto_size: true,
            locale: ChartLocale::default(),
            date_format: None,
            time_formatter: None,
            time_tick_formatter: None,
        }
    }
}

impl ChartOptions {
    /// Returns whether dimensions and sizing mode form a valid configuration.
    ///
    /// Dimensions must be finite and non-negative. A custom date pattern, when
    /// supplied, must contain non-whitespace text and be at most 128 bytes.
    /// When automatic sizing is disabled, both dimensions must be strictly
    /// positive because the chart must receive an explicit drawable size.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.width.is_finite()
            && self.height.is_finite()
            && self.width >= 0.0
            && self.height >= 0.0
            && self
                .date_format
                .as_ref()
                .is_none_or(|pattern| !pattern.trim().is_empty() && pattern.len() <= 128)
            && (self.auto_size || (self.width > 0.0 && self.height > 0.0))
    }
}

/// A chart series and its ordered data points.
#[derive(Debug, Clone)]
pub struct ChartSeries {
    id: SeriesId,
    kind: SeriesKind,
    options: SeriesOptions,
    data: Vec<SeriesData>,
}

impl ChartSeries {
    /// Returns this series' stable identifier.
    #[must_use]
    pub const fn id(&self) -> SeriesId {
        self.id
    }

    /// Returns the visual type of this series.
    #[must_use]
    pub const fn kind(&self) -> SeriesKind {
        self.kind
    }

    /// Returns the series display and price-scale association options.
    #[must_use]
    pub fn options(&self) -> &SeriesOptions {
        &self.options
    }

    /// Returns the series data in ascending time order.
    #[must_use]
    pub fn data(&self) -> &[SeriesData] {
        &self.data
    }
}

/// Semantic latest-value label for one visible series.
///
/// The engine resolves series visibility, pane membership, scale association,
/// title and numeric formatting. A renderer is responsible only for mapping
/// `value` to its pane coordinate and painting the label.
#[derive(Debug, Clone, PartialEq)]
pub struct LastValueLabel {
    /// Series owning this value.
    pub series_id: SeriesId,
    /// Pane containing the series.
    pub pane_id: PaneId,
    /// Named price scale used by the series.
    pub price_scale_id: String,
    /// Latest raw series value.
    pub value: f64,
    /// Fully formatted display text, including the optional title.
    pub text: String,
    /// Series-derived color used for the axis label background.
    pub color: crate::Color,
}

/// Semantic latest-price line for one visible, populated series.
#[derive(Debug, Clone, PartialEq)]
pub struct LastPriceLine {
    /// Series owning this line.
    pub series_id: SeriesId,
    /// Pane containing the series.
    pub pane_id: PaneId,
    /// Named price scale used by the series.
    pub price_scale_id: String,
    /// Latest raw value to map through the associated scale.
    pub value: f64,
    /// Resolved line color, including the series directional fallback.
    pub color: crate::Color,
    /// Stroke width in logical pixels.
    pub width: f64,
    /// Stroke pattern.
    pub style: crate::LineStyle,
}

/// Resolved reference baseline for a series on a relative price scale.
#[derive(Debug, Clone, PartialEq)]
pub struct BaseLineDescriptor {
    /// Series whose common options configure this baseline.
    pub series_id: SeriesId,
    /// Pane containing the series.
    pub pane_id: PaneId,
    /// Named price scale used by the series.
    pub price_scale_id: String,
    /// Raw reference value mapped through the configured scale.
    pub value: f64,
    /// Resolved baseline color.
    pub color: crate::Color,
    /// Stroke width in logical pixels.
    pub width: f64,
    /// Stroke pattern.
    pub style: crate::LineStyle,
}

/// Calculated bounds and identity for one visible chart pane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChartPaneLayout {
    /// Stable pane identifier.
    pub pane_id: PaneId,
    /// Plot bounds allocated to this pane.
    pub bounds: Rect,
}

fn autoscaled_range(min: f64, max: f64, margins: AutoScaleMargins) -> Option<PriceRange> {
    let span = max - min;
    if !span.is_finite() || span < 0.0 || !margins.is_valid() {
        return None;
    }
    if span == 0.0 {
        let padding = min.abs().max(1.0) * 0.01;
        return PriceRange::new(min - padding, max + padding);
    }
    PriceRange::new(min - span * margins.below, max + span * margins.above)
}

/// In-memory chart model independent of UI and rendering backends.
///
/// The model owns series and validates data before mutating state. Rendering
/// and input handling are separate subsystems and consume model snapshots.
#[derive(Debug, Clone)]
pub struct Chart {
    options: ChartOptions,
    series: BTreeMap<SeriesId, ChartSeries>,
    next_series_id: u64,
    panes: BTreeMap<PaneId, ChartPane>,
    next_pane_id: u64,
    price_scales: BTreeMap<(PaneId, String), PriceScaleOptions>,
    price_lines: BTreeMap<PriceLineId, PriceLine>,
    next_price_line_id: u64,
    price_markers: BTreeMap<PriceMarkerId, PriceMarker>,
    next_price_marker_id: u64,
    time_points: Vec<crate::time::Time>,
}

impl Chart {
    /// Creates an empty chart using the supplied options.
    ///
    /// # Parameters
    /// - `options`: Initial dimensions and sizing behavior.
    ///
    /// # Returns
    /// A chart with no series and its identifier counter initialized to one.
    ///
    /// # Panics
    /// Panics when `options` contains invalid dimensions. Use
    /// `Chart::try_new` when configuration originates from external input.
    ///
    /// # Example
    ///     use rview_charts::{Chart, ChartOptions};
    ///     let chart = Chart::new(ChartOptions::default());
    ///     assert!(chart.series_ids().is_empty());
    #[must_use]
    pub fn new(options: ChartOptions) -> Self {
        Self::try_new(options).expect("chart options must be valid")
    }

    /// Creates an empty chart after validating its initial options.
    ///
    /// # Parameters
    /// - `options`: Initial dimensions and sizing behavior.
    ///
    /// # Process
    /// Validates dimensions before allocating the initial pane or constructing
    /// any chart state.
    ///
    /// # Returns
    /// A new chart, or `ChartError::InvalidChartOptions` when dimensions are
    /// non-finite, negative, or zero while automatic sizing is disabled.
    ///
    /// # Example
    ///     use rview_charts::{Chart, ChartOptions};
    ///     let chart = Chart::try_new(ChartOptions::default()).expect("valid options");
    ///     assert_eq!(chart.pane_ids().len(), 1);
    ///
    /// # Usage and guidance
    /// Prefer this fallible constructor when dimensions come from user input,
    /// configuration files or a host window.
    pub fn try_new(options: ChartOptions) -> Result<Self, ChartError> {
        if !options.is_valid() {
            return Err(ChartError::InvalidChartOptions);
        }
        let main_pane_id = PaneId::new(1);
        let mut panes = BTreeMap::new();
        panes.insert(
            main_pane_id,
            ChartPane::new(main_pane_id, PaneOptions::default()),
        );
        Ok(Self {
            options,
            series: BTreeMap::new(),
            next_series_id: 1,
            panes,
            next_pane_id: 2,
            price_scales: BTreeMap::new(),
            price_lines: BTreeMap::new(),
            next_price_line_id: 1,
            price_markers: BTreeMap::new(),
            next_price_marker_id: 1,
            time_points: Vec::new(),
        })
    }

    /// Returns the current chart options.
    #[must_use]
    pub fn options(&self) -> &ChartOptions {
        &self.options
    }

    /// Formats a crosshair timestamp using this chart's configured formatter.
    ///
    /// A custom `time_formatter` takes precedence. Otherwise, the optional date
    /// pattern supports `yyyy`, `yy`, `MMMM`, `MMM`, `MM` and `dd`; when absent,
    /// a locale-specific numeric date order is used. Built-in intraday labels
    /// remain `HH:mm`. Timestamps are interpreted in UTC; formatting does not
    /// apply an exchange timezone or daylight-saving rules.
    #[must_use]
    pub fn format_time_label(&self, time: &crate::time::Time, intraday: bool) -> String {
        self.options.time_formatter.map_or_else(
            || {
                time_axis::format_time_label_for_locale(
                    time,
                    intraday,
                    self.options.locale,
                    self.options.date_format.as_deref(),
                )
            },
            |formatter| formatter(time),
        )
    }

    /// Replaces chart options.
    ///
    /// # Parameters
    /// - `options`: Complete replacement configuration.
    ///
    /// # Returns
    /// The previous options.
    ///
    /// # Panics
    /// Panics when the supplied dimensions are invalid. Use
    /// `Chart::try_apply_options` for externally sourced configuration.
    pub fn apply_options(&mut self, options: ChartOptions) -> ChartOptions {
        self.try_apply_options(options)
            .expect("chart options must be valid")
    }

    /// Validates and atomically replaces chart options.
    ///
    /// # Parameters
    /// - `options`: Complete replacement configuration.
    ///
    /// # Process
    /// Validates all dimensions before replacing the current configuration.
    /// Invalid options leave the existing configuration unchanged.
    ///
    /// # Returns
    /// The previous options, or `ChartError::InvalidChartOptions`.
    ///
    /// # Example
    ///     use rview_charts::{Chart, ChartLocale, ChartOptions};
    ///     let mut chart = Chart::new(ChartOptions::default());
    ///     let previous = chart.try_apply_options(ChartOptions {
    ///         width: 800.0, height: 600.0, auto_size: false,
    ///         locale: ChartLocale::EsAr,
    ///         date_format: Some("dd MMM yyyy".to_owned()),
    ///         time_formatter: None,
    ///         time_tick_formatter: None,
    ///     }).expect("valid fixed dimensions");
    ///     assert!(previous.auto_size);
    ///
    /// # Usage and guidance
    /// Use this method for runtime resizing or configuration updates. The host
    /// remains responsible for observing container changes when auto-size is on.
    pub fn try_apply_options(&mut self, options: ChartOptions) -> Result<ChartOptions, ChartError> {
        if !options.is_valid() {
            return Err(ChartError::InvalidChartOptions);
        }
        Ok(std::mem::replace(&mut self.options, options))
    }

    /// Returns a pane by its stable identifier.
    #[must_use]
    pub fn pane(&self, id: PaneId) -> Option<&ChartPane> {
        self.panes.get(&id)
    }

    /// Returns pane identifiers in creation order.
    #[must_use]
    pub fn pane_ids(&self) -> Vec<PaneId> {
        self.panes.keys().copied().collect()
    }

    fn rebuild_time_points(&mut self) {
        let mut points = BTreeMap::new();
        for point in self.series.values().flat_map(|series| &series.data) {
            if let Some(timestamp) = point.time().unix_seconds() {
                points
                    .entry(timestamp)
                    .or_insert_with(|| point.time().clone());
            }
        }
        self.time_points = points.into_values().collect();
    }

    /// Resolves a fractional logical index to its nearest chart-wide time key.
    ///
    /// Values are rounded to the nearest logical point and clamped to the
    /// available history. Non-finite indices and empty charts return None.
    #[must_use]
    pub fn time_at_logical_index(&self, logical_index: f64) -> Option<&crate::time::Time> {
        if !logical_index.is_finite() || self.time_points.is_empty() {
            return None;
        }
        let index = logical_index
            .round()
            .clamp(0.0, self.time_points.len().saturating_sub(1) as f64)
            as usize;
        self.time_points.get(index)
    }

    /// Returns each point's position in the chart-wide logical timeline.
    ///
    /// # Parameters
    /// - series_id: Stable identifier of the series to resolve.
    ///
    /// # Process
    /// Uses the chart's sorted union of timestamps and binary-searches each
    /// series point, preserving slots contributed by other series. A timestamp
    /// absent from this series does not create a whitespace gap: line and area
    /// renderers connect adjacent stored points across that logical distance.
    ///
    /// # Returns
    /// Logical indices in data order, or `None` for an unknown series.
    #[must_use]
    pub fn logical_indices_for_series(&self, series_id: crate::SeriesId) -> Option<Vec<usize>> {
        let series = self.series.get(&series_id)?;
        series
            .data
            .iter()
            .map(|point| {
                let timestamp = point.time().unix_seconds()?;
                self.time_points
                    .binary_search_by(|time| {
                        time.unix_seconds()
                            .expect("chart time index contains only validated timestamps")
                            .cmp(&timestamp)
                    })
                    .ok()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
