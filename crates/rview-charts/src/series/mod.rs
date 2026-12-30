//! Series identities and supported visual series types.

use crate::{rendering::Color, scales::PriceFormat};

/// Stable identifier assigned to a series within one chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SeriesId(u64);

impl SeriesId {
    /// Returns the opaque numeric identifier for diagnostics and adapters.
    #[must_use]
    pub const fn as_u64(self) -> u64 {
        self.0
    }

    pub(crate) const fn new(value: u64) -> Self {
        Self(value)
    }
}

/// Stroke pattern used by line series.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineStyle {
    /// Continuous stroke.
    #[default]
    Solid,
    /// Long strokes separated by gaps.
    Dashed,
    /// Short, dotted strokes.
    Dotted,
}

/// Area-specific colors and baseline configuration.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AreaSeriesOptions {
    /// Fill color above the baseline.
    pub top_color: Color,
    /// Fill color below the baseline.
    pub bottom_color: Color,
    /// Optional outline color; defaults to the common series color.
    pub line_color: Option<Color>,
    /// Baseline price used to close the filled region.
    pub base_value: f64,
}

impl Default for AreaSeriesOptions {
    fn default() -> Self {
        Self {
            top_color: Color {
                a: 64,
                ..Color::rgb(41, 155, 245)
            },
            bottom_color: Color {
                a: 64,
                ..Color::rgb(239, 83, 80)
            },
            line_color: None,
            base_value: 0.0,
        }
    }
}

impl AreaSeriesOptions {
    /// Returns whether the area baseline is finite.
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.base_value.is_finite()
    }
}

/// Histogram-specific colors, baseline and column width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HistogramSeriesOptions {
    /// Value from which each column grows.
    pub base_value: f64,
    /// Optional positive-value color; defaults to the common up color.
    pub positive_color: Option<Color>,
    /// Optional negative-value color; defaults to the common down color.
    pub negative_color: Option<Color>,
    /// Maximum column width in logical pixels; the renderer applies the native
    /// histogram pixel-grid width and one-pixel inter-column gap first.
    pub column_width: f64,
}

impl Default for HistogramSeriesOptions {
    fn default() -> Self {
        Self {
            base_value: 0.0,
            positive_color: None,
            negative_color: None,
            column_width: 24.0,
        }
    }
}

impl HistogramSeriesOptions {
    /// Returns whether the baseline and column width are valid.
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.base_value.is_finite() && self.column_width.is_finite() && self.column_width > 0.0
    }
}

/// Per-series display and price-scale association options.
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesOptions {
    /// Whether the series participates in rendering and autoscaling.
    pub visible: bool,
    /// Whether the latest visible value is labeled on the price axis.
    pub last_value_visible: bool,
    /// Whether the built-in horizontal line for the latest value is displayed.
    pub price_line_visible: bool,
    /// Whether the reference baseline is displayed on relative price scales.
    pub base_line_visible: bool,
    /// Optional baseline stroke color; defaults to the common neutral baseline color.
    pub base_line_color: Option<Color>,
    /// Baseline stroke width in logical pixels.
    pub base_line_width: f64,
    /// Baseline stroke pattern.
    pub base_line_style: LineStyle,
    /// Optional series name displayed alongside its latest-value label.
    pub title: String,
    /// Default line/histogram color and the fallback latest-value label color.
    pub color: Color,
    /// Color for rising candles, bars and histogram values.
    pub up_color: Color,
    /// Color for falling candles, bars and histogram values.
    pub down_color: Color,
    /// Whether candlestick wicks are rendered.
    pub wick_visible: bool,
    /// Whether candlestick body borders are rendered.
    pub border_visible: bool,
    /// Wick color for rising candles.
    pub wick_up_color: Option<Color>,
    /// Wick color for falling candles.
    pub wick_down_color: Option<Color>,
    /// Body border color for rising candles.
    pub border_up_color: Option<Color>,
    /// Body border color for falling candles.
    pub border_down_color: Option<Color>,
    /// Line-series stroke width in logical pixels.
    pub line_width: f64,
    /// Line-series stroke pattern.
    pub line_style: LineStyle,
    /// Optional override for the latest-value price line color.
    pub price_line_color: Option<Color>,
    /// Latest-value price line width in logical pixels.
    pub price_line_width: f64,
    /// Latest-value price line stroke pattern.
    pub price_line_style: LineStyle,
    /// Identifier of the price scale used by this series (for example, `right` or `left`).
    pub price_scale_id: String,
    /// Optional series-owned price format. When several visible series share a
    /// scale, the first visible series in pane order supplies the scale formatter;
    /// the scale-level format is used when that series has no override.
    pub price_format: Option<PriceFormat>,
    /// Rendering options specific to Area series.
    pub area: AreaSeriesOptions,
    /// Rendering options specific to Histogram series.
    pub histogram: HistogramSeriesOptions,
}

impl Default for SeriesOptions {
    fn default() -> Self {
        Self {
            visible: true,
            last_value_visible: true,
            price_line_visible: true,
            base_line_visible: true,
            base_line_color: None,
            base_line_width: 1.0,
            base_line_style: LineStyle::Solid,
            title: String::new(),
            color: Color::rgb(41, 155, 245),
            up_color: Color::rgb(38, 166, 154),
            down_color: Color::rgb(239, 83, 80),
            wick_visible: true,
            border_visible: true,
            wick_up_color: None,
            wick_down_color: None,
            border_up_color: None,
            border_down_color: None,
            line_width: 2.0,
            line_style: LineStyle::Solid,
            price_line_color: None,
            price_line_width: 1.0,
            price_line_style: LineStyle::Dotted,
            price_scale_id: String::from("right"),
            price_format: None,
            area: AreaSeriesOptions::default(),
            histogram: HistogramSeriesOptions::default(),
        }
    }
}

impl SeriesOptions {
    /// Returns whether the configuration contains a usable price-scale identifier.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        !self.price_scale_id.trim().is_empty()
            && self.line_width.is_finite()
            && self.line_width > 0.0
            && self.price_line_width.is_finite()
            && self.price_line_width > 0.0
            && self.base_line_width.is_finite()
            && self.base_line_width > 0.0
            && self.area.is_valid()
            && self.histogram.is_valid()
            && self.price_format.is_none_or(PriceFormat::is_valid)
    }
}

/// Built-in visual series kinds targeted by the compatibility implementation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SeriesKind {
    /// OHLC candlesticks.
    Candlestick,
    /// Open-high-low-close bars.
    Bar,
    /// Connected scalar values.
    Line,
    /// Filled scalar area connected to a configurable baseline.
    Area,
    /// Vertical columns around a baseline.
    Histogram,
}
