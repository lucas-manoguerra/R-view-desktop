//! Vertical price scales and range mapping.

/// Finite minimum and maximum values visible on a price axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PriceRange {
    /// Minimum visible value.
    pub min: f64,
    /// Maximum visible value.
    pub max: f64,
}

impl PriceRange {
    /// Creates a range with finite, strictly increasing bounds.
    pub fn new(min: f64, max: f64) -> Option<Self> {
        (min.is_finite() && max.is_finite() && max > min && (max - min).is_finite())
            .then_some(Self { min, max })
    }

    /// Returns the visible numeric span.
    #[must_use]
    pub const fn span(self) -> f64 {
        self.max - self.min
    }

    /// Shifts the visible price range by an absolute value delta.
    pub fn shifted(self, delta: f64) -> Option<Self> {
        if !delta.is_finite() {
            return None;
        }
        Self::new(self.min + delta, self.max + delta)
    }

    /// Zooms around an anchor expressed as a fraction from the minimum price.
    pub fn zoomed(self, factor: f64, anchor_fraction: f64) -> Option<Self> {
        if !factor.is_finite() || factor <= 0.0 || !anchor_fraction.is_finite() {
            return None;
        }
        let anchor_fraction = anchor_fraction.clamp(0.0, 1.0);
        let anchor = self.min + self.span() * anchor_fraction;
        let span = (self.span() * factor).clamp(1e-12, 1e100);
        Self::new(
            anchor - span * anchor_fraction,
            anchor + span * (1.0 - anchor_fraction),
        )
    }
}

/// Supported price-scale transformation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PriceScaleMode {
    /// Uniform linear mapping.
    #[default]
    Normal,
    /// Adaptive signed logarithmic mapping, including zero and negative prices.
    Logarithmic,
    /// Percentage change relative to the first value, with the base at zero.
    Percentage,
    /// Index values relative to the first value, with the base at 100.
    IndexedTo100,
}

/// Horizontal placement of a price scale's axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PriceScalePosition {
    /// Render the axis at the left edge of the plot.
    Left,
    /// Render the axis at the right edge of the plot.
    #[default]
    Right,
    /// Keep the scale available for mapping without reserving an axis.
    None,
}

/// Fractional blank space reserved above and below the data range.
///
/// Values are fractions of the pane height. Their sum must be less than one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaleMargins {
    /// Fraction of pane height reserved above the data.
    pub top: f64,
    /// Fraction of pane height reserved below the data.
    pub bottom: f64,
}

impl Default for ScaleMargins {
    fn default() -> Self {
        Self {
            top: 0.0,
            bottom: 0.0,
        }
    }
}

impl ScaleMargins {
    /// Returns whether both margins are finite, non-negative and leave a plot area.
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.top.is_finite()
            && self.bottom.is_finite()
            && self.top >= 0.0
            && self.bottom >= 0.0
            && self.top < 1.0
            && self.bottom < 1.0
            && self.top + self.bottom < 1.0
    }
}

/// Numeric presentation used for values on a price scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PriceFormatKind {
    /// Fixed-point price values.
    #[default]
    Price,
    /// Compact quantities using K, M and B suffixes.
    Volume,
    /// Values displayed with a percent suffix.
    Percent,
    /// Fixed-point values with a caller-defined precision and minimum move.
    Custom,
}

/// Callback that formats one display-unit price as text.
///
/// # Parameters
/// - `price_value`: Finite price after the owning scale's Percentage or
///   IndexedTo100 transformation, when applicable.
///
/// # Returns
/// The complete label to render. The engine does not append a suffix or alter
/// the returned text.
///
/// # Example
///     use rview_charts::PriceFormatterFn;
///     fn currency(value: f64) -> String { format!("${value:.2}") }
///     let formatter: PriceFormatterFn = currency;
///     assert_eq!(formatter(12.5), "$12.50");
pub type PriceFormatterFn = fn(f64) -> String;

/// Callback that formats a complete set of display-unit tick values.
///
/// # Parameters
/// - `price_values`: All generated tick values in display units, in axis order.
///
/// # Returns
/// One label per input value. If the returned length differs, the engine safely
/// falls back to the individual formatter for every tick.
///
/// # Example
///     use rview_charts::TickmarksPriceFormatterFn;
///     fn indexed(values: &[f64]) -> Vec<String> {
///         values.iter().enumerate().map(|(i, value)| format!("{i}: {value:.1}")).collect()
///     }
///     let formatter: TickmarksPriceFormatterFn = indexed;
///     assert_eq!(formatter(&[1.0, 2.0]), vec!["0: 1.0", "1: 2.0"]);
pub type TickmarksPriceFormatterFn = fn(&[f64]) -> Vec<String>;

/// Separators and digit grouping used when rendering numeric price labels.
///
/// This is a lightweight, deterministic number-format policy rather than an
/// operating-system locale lookup. Presets cover common conventions and custom
/// separators can be supplied without adding locale-runtime dependencies.
///
/// # Example
///     use rview_charts::NumberFormat;
///     let format = NumberFormat::es_ar();
///     assert!(format.is_valid());
///     assert_eq!(format.decimal_separator, ',');
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumberFormat {
    /// Character inserted between the integer and fractional parts.
    pub decimal_separator: char,
    /// Optional character inserted between groups of integer digits.
    pub grouping_separator: Option<char>,
    /// Number of digits in each group, counted from the decimal point.
    pub grouping_size: u8,
}

impl NumberFormat {
    /// English (United States): `1,234.56`.
    #[must_use]
    pub const fn en_us() -> Self {
        Self {
            decimal_separator: '.',
            grouping_separator: Some(','),
            grouping_size: 3,
        }
    }

    /// Spanish (Argentina): `1.234,56`.
    #[must_use]
    pub const fn es_ar() -> Self {
        Self {
            decimal_separator: ',',
            grouping_separator: Some('.'),
            grouping_size: 3,
        }
    }

    /// German (Germany): `1.234,56`.
    #[must_use]
    pub const fn de_de() -> Self {
        Self {
            decimal_separator: ',',
            grouping_separator: Some('.'),
            grouping_size: 3,
        }
    }

    /// French (France): `1 234,56` using a narrow no-break space.
    #[must_use]
    pub const fn fr_fr() -> Self {
        Self {
            decimal_separator: ',',
            grouping_separator: Some('\u{202f}'),
            grouping_size: 3,
        }
    }

    /// Returns whether separators are distinct, printable and non-numeric.
    #[must_use]
    pub fn is_valid(self) -> bool {
        let valid_separator = |separator: char| {
            !separator.is_ascii_digit()
                && !matches!(separator, '+' | '-' | 'e' | 'E')
                && !separator.is_control()
        };
        valid_separator(self.decimal_separator)
            && self.grouping_separator.is_none_or(|separator| {
                valid_separator(separator) && separator != self.decimal_separator
            })
            && (1..=9).contains(&self.grouping_size)
    }

    /// Applies grouping and the configured decimal separator to an ASCII number.
    fn format_number(self, value: &str) -> String {
        let (integer, fraction) = value.split_once('.').unwrap_or((value, ""));
        let (sign, digits) = integer
            .strip_prefix('-')
            .map_or(("", integer), |digits| ("-", digits));
        let mut grouped = String::with_capacity(value.len() + value.len() / 3);
        grouped.push_str(sign);
        for (index, digit) in digits.chars().enumerate() {
            if index > 0
                && (digits.len() - index) % usize::from(self.grouping_size) == 0
                && let Some(separator) = self.grouping_separator
            {
                grouped.push(separator);
            }
            grouped.push(digit);
        }
        if !fraction.is_empty() {
            grouped.push(self.decimal_separator);
            grouped.push_str(fraction);
        }
        grouped
    }
}

impl Default for NumberFormat {
    fn default() -> Self {
        Self::en_us()
    }
}

/// Formatting policy for labels generated by a price scale.
///
/// `precision` overrides inferred decimal precision when present, while retaining
/// enough digits to represent the effective minimum increment. `min_move` is the
/// smallest meaningful increment and must be finite and positive when `base` is
/// absent. When `base` is set, it takes precedence and the effective increment is
/// `1 / base`; this supports increments below the reliable range of repeated
/// decimal scaling, such as `1e-18`.
#[derive(Debug, Clone, Copy)]
pub struct PriceFormat {
    /// Presentation family.
    pub kind: PriceFormatKind,
    /// Explicit decimal precision, or inferred precision when absent.
    pub precision: Option<u8>,
    /// Minimum price increment represented by this format.
    pub min_move: f64,
    /// Optional reciprocal increment base; overrides `min_move` when present.
    ///
    /// Useful for very small increments (for example `1e-18`) that cannot be
    /// robustly represented by repeatedly scaling the price.
    pub base: Option<f64>,
    /// Optional callback used for each custom-format value.
    ///
    /// The callback receives the value after the owning scale transformation.
    /// Rust function pointers keep formatting policies cheap to copy; callbacks
    /// therefore cannot capture environment state.
    pub formatter: Option<PriceFormatterFn>,
    /// Optional callback that formats all axis tick values together.
    ///
    /// Receives the complete display-unit tick list and must return an equally
    /// sized list of labels. When absent, formatter is called per value.
    pub tickmarks_formatter: Option<TickmarksPriceFormatterFn>,
    /// Decimal and grouping separators applied to built-in numeric labels.
    /// Custom callbacks return their complete labels and bypass this policy.
    pub number_format: NumberFormat,
}

impl PartialEq for PriceFormat {
    fn eq(&self, other: &Self) -> bool {
        let formatter_eq = match (self.formatter, other.formatter) {
            (Some(left), Some(right)) => std::ptr::fn_addr_eq(left, right),
            (None, None) => true,
            _ => false,
        };
        let tickmarks_formatter_eq = match (self.tickmarks_formatter, other.tickmarks_formatter) {
            (Some(left), Some(right)) => std::ptr::fn_addr_eq(left, right),
            (None, None) => true,
            _ => false,
        };
        self.kind == other.kind
            && self.precision == other.precision
            && self.min_move == other.min_move
            && self.base == other.base
            && self.number_format == other.number_format
            && formatter_eq
            && tickmarks_formatter_eq
    }
}

impl Default for PriceFormat {
    fn default() -> Self {
        Self {
            kind: PriceFormatKind::Price,
            precision: None,
            min_move: 0.01,
            base: None,
            formatter: None,
            tickmarks_formatter: None,
            number_format: NumberFormat::default(),
        }
    }
}

impl PriceFormat {
    /// Returns whether the formatting policy is valid.
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.precision.is_none_or(|precision| precision <= 18)
            && self.number_format.is_valid()
            && self.base.is_none_or(|base| {
                base.is_finite() && base > 0.0 && base.recip().is_finite() && base.recip() > 0.0
            })
            && (self.base.is_some() || (self.min_move.is_finite() && self.min_move > 0.0))
            && (self.kind == PriceFormatKind::Custom
                || (self.formatter.is_none() && self.tickmarks_formatter.is_none()))
            && (self.kind != PriceFormatKind::Custom || self.formatter.is_some())
    }

    /// Formats a raw price using this policy and the owning scale's display units.
    ///
    /// Relative scales convert the raw price to percentage-change or indexed
    /// units before applying precision and suffix rules. Normal and logarithmic
    /// scales retain raw price units.
    ///
    /// # Parameters
    /// - `value`: Raw price represented by the series or explicit line.
    /// - `mode`: Transformation mode of the owning price scale.
    /// - `base_value`: Reference price used by relative scale modes.
    /// - `inferred_precision`: Minimum decimal precision inferred by the caller.
    ///
    /// # Returns
    /// The formatted display value, or an empty string when the relative
    /// reference is invalid or the transformed value is not finite.
    pub(crate) fn format_for_scale(
        self,
        value: f64,
        mode: PriceScaleMode,
        base_value: f64,
        inferred_precision: usize,
    ) -> String {
        if !self.is_valid() {
            return String::new();
        }
        let Some(display_value) = scale_display_value(value, mode, base_value) else {
            return String::new();
        };
        self.format(display_value, inferred_precision)
    }

    /// Formats one raw value using this policy.
    #[must_use]
    pub fn format(self, value: f64, inferred_precision: usize) -> String {
        if !value.is_finite() {
            return String::new();
        }
        if self.kind == PriceFormatKind::Custom {
            return self
                .formatter
                .map_or_else(String::new, |formatter| formatter(value));
        }
        let min_move = self.base.map_or(self.min_move, |base| base.recip());
        let value = round_to_min_move(value, min_move);
        let inferred_min_move_precision = self
            .base
            .map_or_else(|| min_move_precision(self.min_move), base_precision);
        let precision = self
            .precision
            .map_or(
                inferred_precision.max(inferred_min_move_precision),
                usize::from,
            )
            .max(inferred_min_move_precision)
            .min(18);
        let (scaled, suffix) = match self.kind {
            PriceFormatKind::Volume if value.abs() >= 1_000_000_000_000.0 => {
                (value / 1_000_000_000_000.0, "T")
            }
            PriceFormatKind::Volume if value.abs() >= 1_000_000_000.0 => {
                (value / 1_000_000_000.0, "B")
            }
            PriceFormatKind::Volume if value.abs() >= 1_000_000.0 => (value / 1_000_000.0, "M"),
            PriceFormatKind::Volume if value.abs() >= 1_000.0 => (value / 1_000.0, "K"),
            PriceFormatKind::Volume => (value, ""),
            PriceFormatKind::Percent => (value, "%"),
            PriceFormatKind::Price | PriceFormatKind::Custom => (value, ""),
        };
        let mut label = format!("{scaled:.precision$}");
        if self.kind == PriceFormatKind::Volume {
            trim_decimal_zeros(&mut label);
        }
        if label.trim_end_matches('0').trim_end_matches('.') == "-0" || label == "-0" {
            label = String::from("0");
        }
        label = self.number_format.format_number(&label);
        label.push_str(suffix);
        label
    }

    /// Formats a complete tick set, allowing labels to depend on neighboring values.
    ///
    /// A custom tickmarks callback is accepted only when it returns exactly one
    /// label per input value. Invalid callback output falls back to per-value
    /// formatting so axis geometry and labels remain aligned.
    #[must_use]
    pub fn format_tickmarks(self, values: &[f64], inferred_precision: usize) -> Vec<String> {
        if let Some(formatter) = self.tickmarks_formatter {
            let labels = formatter(values);
            if labels.len() == values.len() {
                return labels;
            }
        }
        values
            .iter()
            .map(|value| self.format(*value, inferred_precision))
            .collect()
    }
}

fn min_move_precision(min_move: f64) -> usize {
    if min_move >= 1.0 {
        return 0;
    }
    (0_usize..8)
        .find(|precision| {
            let scaled = min_move * 10.0_f64.powi(*precision as i32);
            (scaled - scaled.round()).abs() < 1e-8
        })
        .unwrap_or(8)
}

/// Infers decimal precision from the reciprocal base without scaling the price.
fn base_precision(base: f64) -> usize {
    let increment = base.recip();
    if increment >= 1.0 {
        return 0;
    }
    (0_usize..=18)
        .find(|precision| {
            let scaled = increment * 10.0_f64.powi(*precision as i32);
            (scaled - scaled.round()).abs() < scaled.abs().max(1e-12) * 1e-8
        })
        .unwrap_or(18)
}

/// Rounds a value to its configured increment without overflowing intermediate units.
fn round_to_min_move(value: f64, min_move: f64) -> f64 {
    let units = value / min_move;
    if units.is_finite() && units.abs() <= 9_007_199_254_740_992.0 {
        let rounded = units.round() * min_move;
        if rounded.is_finite() {
            return rounded;
        }
    }
    value
}

fn trim_decimal_zeros(label: &mut String) {
    if label.contains('.') {
        while label.ends_with('0') {
            label.pop();
        }
        if label.ends_with('.') {
            label.pop();
        }
    }
}

/// Data-relative padding applied by automatic price-range calculation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoScaleMargins {
    /// Fraction of the data span reserved above its maximum.
    pub above: f64,
    /// Fraction of the data span reserved below its minimum.
    pub below: f64,
}

impl Default for AutoScaleMargins {
    fn default() -> Self {
        Self {
            above: 0.05,
            below: 0.05,
        }
    }
}

impl AutoScaleMargins {
    /// Returns whether both data-relative margins are finite and non-negative.
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.above.is_finite() && self.below.is_finite() && self.above >= 0.0 && self.below >= 0.0
    }
}

/// Persistent configuration for one pane's named price scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PriceScaleOptions {
    /// Transformation applied to raw series values.
    pub mode: PriceScaleMode,
    /// Recalculate the visible range from visible series data.
    pub auto_scale: bool,
    /// Data-relative padding used when calculating an automatic range.
    pub auto_scale_margins: AutoScaleMargins,
    /// Whether this scale should be displayed and used for rendering.
    pub visible: bool,
    /// Reverse the vertical direction.
    pub invert_scale: bool,
    /// Fallback reference for percentage and indexed modes; configured chart scales
    /// derive their effective reference from the first value in the selected data range.
    pub base_value: f64,
    /// Explicit visible range, used when autoscaling is disabled.
    pub visible_range: Option<PriceRange>,
    /// Blank-space proportions reserved around the visible data.
    pub scale_margins: ScaleMargins,
    /// Axis placement for this scale.
    pub position: PriceScalePosition,
    /// Numeric label format used by this scale.
    pub price_format: PriceFormat,
}

impl Default for PriceScaleOptions {
    fn default() -> Self {
        Self {
            mode: PriceScaleMode::Normal,
            auto_scale: true,
            auto_scale_margins: AutoScaleMargins::default(),
            visible: true,
            invert_scale: false,
            base_value: 1.0,
            visible_range: None,
            scale_margins: ScaleMargins::default(),
            position: PriceScalePosition::Right,
            price_format: PriceFormat::default(),
        }
    }
}

impl PriceScaleOptions {
    /// Returns whether the configuration is internally consistent.
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.base_value.is_finite()
            && self.auto_scale_margins.is_valid()
            && self.scale_margins.is_valid()
            && self.price_format.is_valid()
            && (!matches!(
                self.mode,
                PriceScaleMode::Percentage | PriceScaleMode::IndexedTo100
            ) || self.base_value > 0.0)
            && (self.auto_scale || self.visible_range.is_some())
    }
}

/// A generated price-axis tick in pane-local logical coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct PriceTick {
    /// Raw price represented by the tick.
    pub value: f64,
    /// Vertical coordinate within the scale's pane.
    pub coordinate: f64,
    /// Default numeric label for the tick.
    pub label: String,
}

/// Adaptive logarithmic conversion parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
struct LogFormula {
    logical_offset: f64,
    coord_offset: f64,
}

impl LogFormula {
    const DEFAULT: Self = Self {
        logical_offset: 4.0,
        coord_offset: 0.0001,
    };

    fn for_range(range: PriceRange) -> Self {
        let difference = range.span().abs();
        if difference >= 1.0 || difference < 1e-15 {
            return Self::DEFAULT;
        }
        let digits = (-difference.log10()).ceil();
        let logical_offset = Self::DEFAULT.logical_offset + digits;
        Self {
            logical_offset,
            coord_offset: 1.0 / 10.0_f64.powf(logical_offset),
        }
    }

    fn forward(self, price: f64) -> f64 {
        let magnitude = price.abs();
        if magnitude < 1e-15 {
            return 0.0;
        }
        let value = (magnitude + self.coord_offset).log10() + self.logical_offset;
        if price < 0.0 { -value } else { value }
    }

    fn inverse(self, logical: f64) -> f64 {
        let magnitude = logical.abs();
        if magnitude < 1e-15 {
            return 0.0;
        }
        let value = 10.0_f64.powf(magnitude - self.logical_offset) - self.coord_offset;
        if logical < 0.0 { -value } else { value }
    }
}

/// Maps raw prices to vertical logical-pixel coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PriceScale {
    range: PriceRange,
    height: f64,
    mode: PriceScaleMode,
    base_value: f64,
    log_formula: LogFormula,
    invert_scale: bool,
    scale_margins: ScaleMargins,
}

fn nice_tick_step(raw_step: f64) -> f64 {
    if !raw_step.is_finite() || raw_step <= 0.0 {
        return 1.0;
    }
    let magnitude = 10.0_f64.powf(raw_step.log10().floor());
    let fraction = raw_step / magnitude;
    let epsilon = 1e-12;
    let nice = if fraction <= 1.0 + epsilon {
        1.0
    } else if fraction <= 2.0 + epsilon {
        2.0
    } else if fraction <= 2.5 + epsilon {
        2.5
    } else if fraction <= 5.0 + epsilon {
        5.0
    } else {
        10.0
    };
    nice * magnitude
}

fn logarithmic_tick_span(
    high: f64,
    low: f64,
    max_tick_span: f64,
    base: f64,
    dividers: [f64; 3],
) -> f64 {
    let min_movement = 1.0 / base.max(1.0);
    let mut span = 10.0_f64.powf((high - low).log10().ceil().max(0.0));
    let mut index = 0;
    let mut divider = dividers[0];

    for _ in 0..128 {
        let above_minimum = span > min_movement + 1e-14;
        let dense_enough = span >= max_tick_span * divider - 1e-14;
        if !(above_minimum && dense_enough && span >= 1.0 - 1e-14) {
            break;
        }
        span /= divider;
        index += 1;
        divider = dividers[index % dividers.len()];
    }

    if span <= min_movement + 1e-14 {
        span = min_movement;
    }
    span = span.max(1.0);

    if (span - 1.0).abs() <= 1e-14 {
        index = 0;
        divider = 2.0;
        for _ in 0..128 {
            if span < max_tick_span * divider - 1e-14 || span <= min_movement + 1e-14 {
                break;
            }
            span /= divider;
            index += 1;
            divider = [2.0, 2.5, 2.0][index % 3];
        }
    }

    span
}

fn scale_display_value(value: f64, mode: PriceScaleMode, base_value: f64) -> Option<f64> {
    if !value.is_finite() {
        return None;
    }
    let display_value = match mode {
        PriceScaleMode::Normal | PriceScaleMode::Logarithmic => value,
        PriceScaleMode::Percentage if base_value.is_finite() && base_value > 0.0 => {
            (value / base_value - 1.0) * 100.0
        }
        PriceScaleMode::IndexedTo100 if base_value.is_finite() && base_value > 0.0 => {
            value / base_value * 100.0
        }
        PriceScaleMode::Percentage | PriceScaleMode::IndexedTo100 => return None,
    };
    display_value.is_finite().then_some(display_value)
}

fn tick_precision(values: &[f64]) -> usize {
    let min_step = values
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .filter(|step| *step > 0.0 && step.is_finite())
        .fold(f64::INFINITY, f64::min);
    if !min_step.is_finite() {
        return 2;
    }
    (0_usize..=10)
        .find(|precision| {
            let scaled = min_step * 10.0_f64.powi(*precision as i32);
            (scaled - scaled.round()).abs() <= scaled.abs().max(1.0) * 1e-9
        })
        .unwrap_or(10)
}

impl PriceScale {
    /// Creates a normal linear price scale.
    pub fn new(range: PriceRange, height: f64) -> Option<Self> {
        Self::with_mode(range, height, PriceScaleMode::Normal, 1.0)
    }

    /// Creates a scale with an explicit transformation and reference value.
    ///
    /// Percentage and IndexedTo100 require a finite, positive base value.
    /// Logarithmic accepts any finite, increasing range and applies an
    /// adaptive signed transform. Normal accepts any finite, increasing range.
    pub fn with_mode(
        range: PriceRange,
        height: f64,
        mode: PriceScaleMode,
        base_value: f64,
    ) -> Option<Self> {
        if !height.is_finite() || height <= 0.0 || !base_value.is_finite() {
            return None;
        }
        if matches!(
            mode,
            PriceScaleMode::Percentage | PriceScaleMode::IndexedTo100
        ) && base_value <= 0.0
        {
            return None;
        }
        let scale = Self {
            range,
            height,
            mode,
            base_value,
            log_formula: LogFormula::for_range(range),
            invert_scale: false,
            scale_margins: ScaleMargins::default(),
        };
        let (Some(min), Some(max)) = (scale.transform(range.min), scale.transform(range.max))
        else {
            return None;
        };
        (max > min && (max - min).is_finite()).then_some(scale)
    }

    /// Creates a scale using a persistent options snapshot.
    pub fn with_options(
        range: PriceRange,
        height: f64,
        options: PriceScaleOptions,
    ) -> Option<Self> {
        if !options.is_valid() {
            return None;
        }
        let mut scale = Self::with_mode(range, height, options.mode, options.base_value)?;
        scale.invert_scale = options.invert_scale;
        scale.scale_margins = options.scale_margins;
        Some(scale)
    }

    /// Returns the configured raw-price range.
    #[must_use]
    pub const fn visible_range(self) -> PriceRange {
        self.range
    }

    /// Returns the reference value used by relative modes.
    #[must_use]
    pub const fn base_value(self) -> f64 {
        self.base_value
    }

    /// Converts a raw price to a y coordinate.
    pub fn price_to_coordinate(self, price: f64) -> Option<f64> {
        let value = self.transform(price)?;
        let min = self.transform(self.range.min)?;
        let max = self.transform(self.range.max)?;
        let top = self.height * self.scale_margins.top;
        let plot_height = self.height * (1.0 - self.scale_margins.top - self.scale_margins.bottom);
        let coordinate = (max - value) / (max - min) * plot_height;
        let coordinate = if self.invert_scale {
            top + plot_height - coordinate
        } else {
            top + coordinate
        };
        coordinate.is_finite().then_some(coordinate)
    }

    /// Converts a y coordinate to a raw price.
    pub fn coordinate_to_price(self, y: f64) -> Option<f64> {
        let top = self.height * self.scale_margins.top;
        let plot_height = self.height * (1.0 - self.scale_margins.top - self.scale_margins.bottom);
        let bottom = top + plot_height;
        if !y.is_finite() || y < top || y > bottom {
            return None;
        }
        let min = self.transform(self.range.min)?;
        let max = self.transform(self.range.max)?;
        let offset = if self.invert_scale {
            bottom - y
        } else {
            y - top
        };
        let transformed = max - offset / plot_height * (max - min);
        self.inverse_transform(transformed)
    }

    /// Generates price-axis ticks using transformed-space intervals.
    ///
    /// Logarithmic scales adapt their interval to the available height and
    /// minimum price movement, recalculating spacing while traversing the
    /// transformed range. Tick coordinates include configured margins and inversion.
    #[must_use]
    pub fn ticks(self, target_count: usize) -> Vec<PriceTick> {
        self.ticks_with_format(target_count, PriceFormat::default())
    }

    /// Generates ticks with an explicit numeric presentation policy.
    #[must_use]
    pub fn ticks_with_format(self, target_count: usize, format: PriceFormat) -> Vec<PriceTick> {
        if !format.is_valid() {
            return Vec::new();
        }
        let target_count = target_count.clamp(2, 20);
        let min_move = format.base.map_or(format.min_move, |base| base.recip());
        let mut values = if self.mode == PriceScaleMode::Logarithmic {
            self.logarithmic_ticks(target_count, min_move)
        } else {
            let min = self.transform(self.range.min).unwrap_or(self.range.min);
            let max = self.transform(self.range.max).unwrap_or(self.range.max);
            let raw_step = (max - min) / (target_count - 1) as f64;
            let step = nice_tick_step(raw_step);
            let first = (min / step - 1e-12).ceil();
            let last = (max / step + 1e-12).floor();
            let mut values = Vec::new();
            if first.is_finite() && last.is_finite() && last - first <= 1000.0 {
                for index in (first as i64)..=(last as i64) {
                    let transformed = index as f64 * step;
                    if let Some(value) = self.inverse_transform(transformed) {
                        let tolerance =
                            self.range.min.abs().max(self.range.max.abs()).max(1.0) * 1e-12;
                        if value >= self.range.min - tolerance
                            && value <= self.range.max + tolerance
                        {
                            values.push(value.clamp(self.range.min, self.range.max));
                        }
                    }
                }
            }
            values
        };
        values.sort_by(f64::total_cmp);
        values.dedup_by(|left, right| {
            (*left - *right).abs() <= left.abs().max(right.abs()).max(1.0) * 1e-12
        });
        if values.is_empty() {
            values.extend([self.range.min, self.range.max]);
        }
        let display_values = values
            .iter()
            .map(|value| self.display_value(*value))
            .collect::<Vec<_>>();
        let precision = tick_precision(&display_values);
        let labels = format.format_tickmarks(&display_values, precision);
        values
            .into_iter()
            .zip(labels)
            .filter_map(|(value, label)| {
                let coordinate = self.price_to_coordinate(value)?;
                Some(PriceTick {
                    value,
                    coordinate,
                    label,
                })
            })
            .collect()
    }

    /// Formats a raw price using the value represented by this scale.
    ///
    /// Percentage and IndexedTo100 scales format transformed values; normal
    /// and logarithmic scales retain raw prices. This keeps axis and crosshair
    /// labels consistent with the scale's coordinate mapping.
    #[must_use]
    pub fn format_price(
        self,
        value: f64,
        format: PriceFormat,
        inferred_precision: usize,
    ) -> String {
        if !format.is_valid() {
            return String::new();
        }
        format.format_for_scale(value, self.mode, self.base_value, inferred_precision)
    }

    fn display_value(self, value: f64) -> f64 {
        scale_display_value(value, self.mode, self.base_value).unwrap_or(value)
    }

    /// Returns the selected transformation mode.
    #[must_use]
    pub const fn mode(self) -> PriceScaleMode {
        self.mode
    }

    fn logarithmic_ticks(self, target_count: usize, min_move: f64) -> Vec<f64> {
        let low = self.transform(self.range.min).unwrap_or(f64::NEG_INFINITY);
        let high = self.transform(self.range.max).unwrap_or(f64::INFINITY);
        let transformed_span = high - low;
        if !low.is_finite()
            || !high.is_finite()
            || !transformed_span.is_finite()
            || transformed_span <= 0.0
        {
            return Vec::new();
        }

        let max_tick_span = transformed_span / target_count as f64;
        let base = (1.0 / min_move).round().max(1.0);
        let dividers = [[2.0, 2.5, 2.0], [2.0, 2.0, 2.5], [2.5, 2.0, 2.0]];
        let mut span = dividers
            .iter()
            .map(|sequence| logarithmic_tick_span(high, low, max_tick_span, base, *sequence))
            .fold(f64::INFINITY, f64::min);

        if !span.is_finite() || span <= 0.0 {
            return Vec::new();
        }

        let mut logical = high - high.rem_euclid(span);
        let mut values = Vec::new();
        let minimum_pixel_gap = self.height / target_count as f64 * 0.8;
        let mut previous_coordinate: Option<f64> = None;

        for _ in 0..512 {
            if logical <= low {
                break;
            }
            if let Some(value) = self.inverse_transform(logical)
                && value >= self.range.min
                && value <= self.range.max
                && let Some(coordinate) = self.price_to_coordinate(value)
                && previous_coordinate
                    .is_none_or(|previous| (coordinate - previous).abs() >= minimum_pixel_gap)
            {
                values.push(value);
                previous_coordinate = Some(coordinate);
                span = dividers
                    .iter()
                    .map(|sequence| {
                        logarithmic_tick_span(logical, low, max_tick_span, base, *sequence)
                    })
                    .fold(f64::INFINITY, f64::min);
            }
            if !span.is_finite() || span <= 0.0 {
                break;
            }
            logical -= span;
        }

        values
    }

    fn transform(self, price: f64) -> Option<f64> {
        if !price.is_finite() {
            return None;
        }
        match self.mode {
            PriceScaleMode::Normal => Some(price),
            PriceScaleMode::Logarithmic => {
                let value = self.log_formula.forward(price);
                value.is_finite().then_some(value)
            }
            PriceScaleMode::Percentage | PriceScaleMode::IndexedTo100 => {
                scale_display_value(price, self.mode, self.base_value)
            }
        }
    }

    fn inverse_transform(self, value: f64) -> Option<f64> {
        let price = match self.mode {
            PriceScaleMode::Normal => value,
            PriceScaleMode::Logarithmic => self.log_formula.inverse(value),
            PriceScaleMode::Percentage => (value / 100.0 + 1.0) * self.base_value,
            PriceScaleMode::IndexedTo100 => value / 100.0 * self.base_value,
        };
        price.is_finite().then_some(price)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn custom_value_formatter(value: f64) -> String {
        format!("value:{value:.1}")
    }

    fn custom_tickmarks_formatter(values: &[f64]) -> Vec<String> {
        values
            .iter()
            .enumerate()
            .map(|(index, value)| format!("tick{index}:{value:.1}"))
            .collect()
    }

    fn invalid_tickmarks_formatter(_values: &[f64]) -> Vec<String> {
        vec![String::from("wrong-length")]
    }

    #[test]
    fn linear_price_ticks_use_nice_steps_and_stable_decimal_precision() {
        let scale = PriceScale::new(PriceRange::new(0.0, 1.0).unwrap(), 100.0).unwrap();
        let ticks = scale.ticks(5);
        assert_eq!(
            ticks
                .iter()
                .map(|tick| tick.label.as_str())
                .collect::<Vec<_>>(),
            vec!["0.00", "0.25", "0.50", "0.75", "1.00"]
        );
        assert!(
            ticks
                .windows(2)
                .all(|pair| pair[0].coordinate > pair[1].coordinate)
        );
    }

    #[test]
    fn number_formats_apply_locale_separators_and_grouping_consistently() {
        let argentina = PriceFormat {
            precision: Some(2),
            number_format: NumberFormat::es_ar(),
            ..PriceFormat::default()
        };
        assert_eq!(argentina.format(1_234_567.89, 2), "1.234.567,89");
        assert_eq!(argentina.format(-12_345.6, 2), "-12.345,60");
        let scale = PriceScale::new(PriceRange::new(1.0, 2.0).unwrap(), 100.0).unwrap();
        let ticks = scale.ticks_with_format(3, argentina);
        assert!(ticks.iter().any(|tick| tick.label.contains(',')));
        assert!(ticks.iter().all(|tick| !tick.label.contains('.')));

        let german_volume = PriceFormat {
            kind: PriceFormatKind::Volume,
            number_format: NumberFormat::de_de(),
            ..PriceFormat::default()
        };
        assert_eq!(german_volume.format(1_250_000.0, 0), "1,25M");
        assert_eq!(german_volume.format(12_500.0, 0), "12,5K");

        let french = PriceFormat {
            precision: Some(2),
            number_format: NumberFormat::fr_fr(),
            ..PriceFormat::default()
        };
        assert_eq!(french.format(12_345.6, 2), "12\u{202f}345,60");

        let ungrouped = PriceFormat {
            number_format: NumberFormat {
                grouping_separator: None,
                ..NumberFormat::es_ar()
            },
            ..PriceFormat::default()
        };
        assert_eq!(ungrouped.format(12_345.6, 2), "12345,60");

        assert!(
            !NumberFormat {
                decimal_separator: '.',
                grouping_separator: Some('.'),
                grouping_size: 3,
            }
            .is_valid()
        );
        assert!(
            !NumberFormat {
                grouping_size: 0,
                ..NumberFormat::default()
            }
            .is_valid()
        );
    }

    #[test]
    fn price_formats_support_precision_min_move_percent_and_compact_volume() {
        let scale = PriceScale::new(PriceRange::new(0.0, 100.0).unwrap(), 100.0).unwrap();
        let fractional = PriceFormat {
            min_move: 0.0001,
            ..PriceFormat::default()
        };
        assert_eq!(fractional.format(1.2345, 2), "1.2345");

        let fixed = PriceFormat {
            precision: Some(3),
            min_move: 0.001,
            ..PriceFormat::default()
        };
        assert_eq!(fixed.format(1.2, 2), "1.200");

        let percent = PriceFormat {
            kind: PriceFormatKind::Percent,
            precision: Some(2),
            ..PriceFormat::default()
        };
        assert_eq!(percent.format(-1.25, 2), "-1.25%");

        let volume = PriceFormat {
            kind: PriceFormatKind::Volume,
            ..PriceFormat::default()
        };
        assert_eq!(volume.format(1_250.0, 0), "1.25K");
        assert_eq!(volume.format(2_500_000.0, 0), "2.5M");
        assert_eq!(volume.format(3_000_000_000.0, 0), "3B");
        assert_eq!(volume.format(1_250_000_000_000.0, 0), "1.25T");
        assert_eq!(fractional.format(1.23456, 2), "1.2346");
        assert_eq!(fractional.format(-0.00001, 2), "0");

        let quarter_tick = PriceFormat {
            min_move: 0.25,
            ..PriceFormat::default()
        };
        assert_eq!(quarter_tick.format(12.5, 0), "12.50");
        assert_eq!(quarter_tick.format(12.625, 0), "12.75");

        let nickel_tick = PriceFormat {
            min_move: 0.05,
            ..PriceFormat::default()
        };
        assert_eq!(nickel_tick.format(12.5, 0), "12.50");
        assert_eq!(nickel_tick.format(12.53, 0), "12.55");
        assert_eq!(PriceFormat::default().format(12.5, 0), "12.50");

        let tiny_increment = PriceFormat {
            min_move: 0.0,
            base: Some(1e18),
            ..PriceFormat::default()
        };
        assert!(tiny_increment.is_valid());
        assert_eq!(tiny_increment.format(1.234e-18, 0), "0.000000000000000001");
        assert_eq!(tiny_increment.format(1.6e-18, 0), "0.000000000000000002");
        assert_eq!(
            PriceFormat {
                base: Some(100.0),
                min_move: 0.25,
                ..PriceFormat::default()
            }
            .format(1.239, 0),
            "1.24"
        );

        let relative_scale = PriceScale::with_mode(
            PriceRange::new(90.0, 110.0).unwrap(),
            120.0,
            PriceScaleMode::Percentage,
            100.0,
        )
        .unwrap();
        let ticks = relative_scale.ticks_with_format(5, percent);
        assert_eq!(
            ticks
                .iter()
                .map(|tick| tick.label.as_str())
                .collect::<Vec<_>>(),
            vec!["-10.00%", "-5.00%", "0.00%", "5.00%", "10.00%"]
        );
        assert_eq!(relative_scale.format_price(105.0, percent, 2), "5.00%");

        let indexed_scale = PriceScale::with_mode(
            PriceRange::new(90.0, 110.0).unwrap(),
            120.0,
            PriceScaleMode::IndexedTo100,
            100.0,
        )
        .unwrap();
        assert_eq!(
            indexed_scale.format_price(105.0, PriceFormat::default(), 2),
            "105.00"
        );

        let ticks = scale.ticks_with_format(5, percent);
        assert!(ticks.iter().all(|tick| tick.label.ends_with('%')));
    }

    #[test]
    fn custom_price_format_supports_value_and_batch_tick_callbacks() {
        let format = PriceFormat {
            kind: PriceFormatKind::Custom,
            formatter: Some(custom_value_formatter),
            tickmarks_formatter: Some(custom_tickmarks_formatter),
            ..PriceFormat::default()
        };
        assert!(format.is_valid());
        assert_eq!(format.format(12.34, 2), "value:12.3");
        assert_eq!(
            format.format_tickmarks(&[1.0, 2.5, 3.0], 2),
            vec!["tick0:1.0", "tick1:2.5", "tick2:3.0"]
        );

        let scale = PriceScale::new(PriceRange::new(0.0, 10.0).unwrap(), 100.0).unwrap();
        let ticks = scale.ticks_with_format(5, format);
        assert_eq!(ticks.len(), 5);
        assert_eq!(ticks.first().unwrap().label, "tick0:0.0");
        assert_eq!(ticks.last().unwrap().label, "tick4:10.0");

        let fallback = PriceFormat {
            tickmarks_formatter: Some(invalid_tickmarks_formatter),
            ..format
        };
        assert_eq!(
            fallback.format_tickmarks(&[1.0, 2.0], 2),
            vec!["value:1.0", "value:2.0"]
        );
    }

    #[test]
    fn invalid_price_format_is_rejected_by_scale_options() {
        for format in [
            PriceFormat {
                min_move: 0.0,
                ..PriceFormat::default()
            },
            PriceFormat {
                min_move: f64::NAN,
                ..PriceFormat::default()
            },
            PriceFormat {
                precision: Some(19),
                ..PriceFormat::default()
            },
            PriceFormat {
                kind: PriceFormatKind::Custom,
                ..PriceFormat::default()
            },
            PriceFormat {
                base: Some(0.0),
                ..PriceFormat::default()
            },
            PriceFormat {
                base: Some(f64::INFINITY),
                ..PriceFormat::default()
            },
        ] {
            assert!(!format.is_valid());
            let options = PriceScaleOptions {
                price_format: format,
                ..PriceScaleOptions::default()
            };
            assert!(!options.is_valid());
        }
    }

    #[test]
    fn logarithmic_price_ticks_follow_transformed_space_density() {
        let scale = PriceScale::with_mode(
            PriceRange::new(1.0, 100.0).unwrap(),
            200.0,
            PriceScaleMode::Logarithmic,
            1.0,
        )
        .unwrap();
        let ticks = scale.ticks(6);
        let dense_ticks = scale.ticks(12);
        assert!(ticks.len() >= 3 && ticks.len() <= 6);
        assert!(dense_ticks.len() >= ticks.len());
        assert!(
            ticks
                .iter()
                .all(|tick| tick.value >= 1.0 && tick.value <= 100.0)
        );
        assert!(
            ticks
                .windows(2)
                .all(|pair| pair[0].coordinate > pair[1].coordinate)
        );
        let transformed_steps = ticks
            .windows(2)
            .map(|pair| {
                (scale.log_formula.forward(pair[1].value)
                    - scale.log_formula.forward(pair[0].value))
                .abs()
            })
            .collect::<Vec<_>>();
        assert!(
            transformed_steps
                .iter()
                .all(|step| *step >= 0.49 && *step <= 1.01)
        );
    }

    #[test]
    fn relative_scale_ticks_are_labeled_in_transformed_units() {
        let scale = PriceScale::with_mode(
            PriceRange::new(90.0, 110.0).unwrap(),
            100.0,
            PriceScaleMode::Percentage,
            100.0,
        )
        .unwrap();
        let ticks = scale.ticks_with_format(
            5,
            PriceFormat {
                kind: PriceFormatKind::Percent,
                ..PriceFormat::default()
            },
        );
        assert!(
            ticks
                .iter()
                .any(|tick| (tick.value - 100.0).abs() < 1e-9 && tick.label == "0.00%")
        );
        assert!(ticks.iter().all(|tick| tick.coordinate.is_finite()));
    }

    #[test]
    fn tick_coordinates_respect_margins_and_inversion() {
        let options = PriceScaleOptions {
            invert_scale: true,
            scale_margins: ScaleMargins {
                top: 0.1,
                bottom: 0.2,
            },
            ..PriceScaleOptions::default()
        };
        let scale =
            PriceScale::with_options(PriceRange::new(0.0, 100.0).unwrap(), 200.0, options).unwrap();
        let ticks = scale.ticks(5);
        assert!(
            ticks
                .iter()
                .all(|tick| tick.coordinate >= 20.0 && tick.coordinate <= 160.0)
        );
        assert!(
            ticks
                .windows(2)
                .all(|pair| pair[0].coordinate < pair[1].coordinate)
        );
    }

    #[test]
    fn inverted_scale_reverses_coordinates_and_round_trips() {
        let options = PriceScaleOptions {
            invert_scale: true,
            ..PriceScaleOptions::default()
        };
        let scale =
            PriceScale::with_options(PriceRange::new(10.0, 30.0).unwrap(), 200.0, options).unwrap();
        assert_eq!(scale.price_to_coordinate(10.0), Some(0.0));
        assert_eq!(scale.price_to_coordinate(30.0), Some(200.0));
        for price in [10.0, 15.0, 20.0, 30.0] {
            let y = scale.price_to_coordinate(price).unwrap();
            assert!((scale.coordinate_to_price(y).unwrap() - price).abs() < 1e-9);
        }
    }

    #[test]
    fn scale_margins_reserve_top_and_bottom_space_and_round_trip() {
        let options = PriceScaleOptions {
            scale_margins: ScaleMargins {
                top: 0.1,
                bottom: 0.2,
            },
            ..PriceScaleOptions::default()
        };
        let scale =
            PriceScale::with_options(PriceRange::new(10.0, 30.0).unwrap(), 200.0, options).unwrap();
        assert!((scale.price_to_coordinate(30.0).unwrap() - 20.0).abs() < 1e-9);
        assert!((scale.price_to_coordinate(10.0).unwrap() - 160.0).abs() < 1e-9);
        assert!(scale.coordinate_to_price(0.0).is_none());
        assert!(scale.coordinate_to_price(180.0).is_none());
        for price in [10.0, 15.0, 20.0, 30.0] {
            let y = scale.price_to_coordinate(price).unwrap();
            assert!((scale.coordinate_to_price(y).unwrap() - price).abs() < 1e-9);
        }
    }

    #[test]
    fn inverted_scale_with_margins_round_trips() {
        let options = PriceScaleOptions {
            invert_scale: true,
            scale_margins: ScaleMargins {
                top: 0.1,
                bottom: 0.2,
            },
            ..PriceScaleOptions::default()
        };
        let scale =
            PriceScale::with_options(PriceRange::new(10.0, 30.0).unwrap(), 200.0, options).unwrap();
        assert!((scale.price_to_coordinate(10.0).unwrap() - 20.0).abs() < 1e-9);
        assert!((scale.price_to_coordinate(30.0).unwrap() - 160.0).abs() < 1e-9);
        for price in [10.0, 15.0, 20.0, 30.0] {
            let y = scale.price_to_coordinate(price).unwrap();
            assert!((scale.coordinate_to_price(y).unwrap() - price).abs() < 1e-9);
        }
    }

    #[test]
    fn invalid_scale_margins_are_rejected() {
        for margins in [
            ScaleMargins {
                top: -0.1,
                bottom: 0.0,
            },
            ScaleMargins {
                top: f64::NAN,
                bottom: 0.0,
            },
            ScaleMargins {
                top: 0.7,
                bottom: 0.3,
            },
            ScaleMargins {
                top: 1.0,
                bottom: 0.0,
            },
        ] {
            assert!(!margins.is_valid());
            let options = PriceScaleOptions {
                scale_margins: margins,
                ..PriceScaleOptions::default()
            };
            assert!(!options.is_valid());
            assert!(
                PriceScale::with_options(PriceRange::new(1.0, 2.0).unwrap(), 100.0, options)
                    .is_none()
            );
        }
    }

    #[test]
    fn price_ranges_reject_overflowing_spans() {
        assert!(PriceRange::new(-f64::MAX, f64::MAX).is_none());
        assert!(PriceRange::new(1.0, f64::MAX).is_some());
        assert!(PriceRange::new(f64::NEG_INFINITY, 1.0).is_none());

        let range = PriceRange::new(1.0, f64::MAX).unwrap();
        assert!(range.span().is_finite());
        assert!(range.zoomed(2.0, 0.5).is_none());
    }

    #[test]
    fn relative_scales_reject_overflowing_transformed_spans() {
        let range = PriceRange::new(1.0, f64::MAX).unwrap();
        assert!(PriceScale::with_mode(range, 100.0, PriceScaleMode::Percentage, 1e-300).is_none());
        assert!(
            PriceScale::with_mode(range, 100.0, PriceScaleMode::IndexedTo100, 1e-300).is_none()
        );
    }

    #[test]
    fn price_coordinate_round_trip() {
        let scale = PriceScale::new(PriceRange::new(10.0, 30.0).unwrap(), 600.0).unwrap();
        for price in [10.0, 12.5, 20.0, 30.0] {
            let y = scale.price_to_coordinate(price).unwrap();
            assert!((scale.coordinate_to_price(y).unwrap() - price).abs() < 1e-9);
        }
    }

    #[test]
    fn price_range_shift_and_zoom_preserve_expected_geometry() {
        let original = PriceRange::new(100.0, 200.0).unwrap();
        assert_eq!(original.shifted(25.0), PriceRange::new(125.0, 225.0));
        let zoomed = original.zoomed(0.5, 0.25).unwrap();
        assert_eq!(zoomed, PriceRange::new(112.5, 162.5).unwrap());
        assert!(original.zoomed(0.0, 0.5).is_none());
        assert!(original.shifted(f64::NAN).is_none());
    }

    #[test]
    fn higher_prices_map_to_smaller_y_coordinates() {
        let scale = PriceScale::new(PriceRange::new(0.0, 100.0).unwrap(), 500.0).unwrap();
        assert!(
            scale.price_to_coordinate(90.0).unwrap() < scale.price_to_coordinate(10.0).unwrap()
        );
    }

    #[test]
    fn logarithmic_scale_round_trips_orders_of_magnitude() {
        let scale = PriceScale::with_mode(
            PriceRange::new(1.0, 1000.0).unwrap(),
            300.0,
            PriceScaleMode::Logarithmic,
            1.0,
        )
        .unwrap();
        assert!((scale.price_to_coordinate(100.0).unwrap() - 100.0).abs() < 0.01);
        for price in [1.0, 10.0, 100.0, 1000.0] {
            let y = scale.price_to_coordinate(price).unwrap();
            assert!((scale.coordinate_to_price(y).unwrap() / price - 1.0).abs() < 1e-10);
        }
        assert!(scale.price_to_coordinate(0.0).is_some());
    }

    #[test]
    fn adaptive_logarithmic_scale_round_trips_signed_and_small_ranges() {
        let mixed = PriceScale::with_mode(
            PriceRange::new(-1000.0, 1000.0).unwrap(),
            400.0,
            PriceScaleMode::Logarithmic,
            1.0,
        )
        .unwrap();
        for price in [-1000.0, -10.0, -0.001, 0.0, 0.001, 10.0, 1000.0] {
            let coordinate = mixed.price_to_coordinate(price).unwrap();
            let actual = mixed.coordinate_to_price(coordinate).unwrap();
            let tolerance = price.abs().max(1.0) * 1e-10;
            assert!((actual - price).abs() <= tolerance, "{price}: {actual}");
        }
        assert!(
            mixed.price_to_coordinate(-10.0).unwrap() > mixed.price_to_coordinate(10.0).unwrap()
        );

        let narrow_range = PriceRange::new(0.000_01, 0.000_09).unwrap();
        let narrow =
            PriceScale::with_mode(narrow_range, 240.0, PriceScaleMode::Logarithmic, 1.0).unwrap();
        assert_eq!(narrow.log_formula.logical_offset, 9.0);
        for price in [0.000_01, 0.000_02, 0.000_05, 0.000_09] {
            let coordinate = narrow.price_to_coordinate(price).unwrap();
            let actual = narrow.coordinate_to_price(coordinate).unwrap();
            assert!((actual / price - 1.0).abs() < 1e-9);
        }

        let negative = PriceScale::with_mode(
            PriceRange::new(-100.0, -1.0).unwrap(),
            240.0,
            PriceScaleMode::Logarithmic,
            1.0,
        )
        .unwrap();
        for price in [-100.0, -10.0, -1.0] {
            let coordinate = negative.price_to_coordinate(price).unwrap();
            let actual = negative.coordinate_to_price(coordinate).unwrap();
            assert!((actual / price - 1.0).abs() < 1e-9);
        }
    }

    #[test]
    fn adaptive_logarithmic_ticks_support_negative_and_positive_values() {
        let scale = PriceScale::with_mode(
            PriceRange::new(-100.0, 100.0).unwrap(),
            300.0,
            PriceScaleMode::Logarithmic,
            1.0,
        )
        .unwrap();
        let ticks = scale.ticks(8);
        assert!(ticks.iter().any(|tick| tick.value < 0.0));
        assert!(ticks.iter().any(|tick| tick.value > 0.0));
        assert!(ticks.iter().all(|tick| tick.coordinate.is_finite()));
    }

    #[test]
    fn percentage_scale_uses_base_value_as_zero() {
        let scale = PriceScale::with_mode(
            PriceRange::new(80.0, 120.0).unwrap(),
            200.0,
            PriceScaleMode::Percentage,
            100.0,
        )
        .unwrap();
        assert_eq!(scale.price_to_coordinate(100.0), Some(100.0));
        assert!((scale.coordinate_to_price(100.0).unwrap() - 100.0).abs() < 1e-10);
        assert!(
            scale.price_to_coordinate(110.0).unwrap() < scale.price_to_coordinate(90.0).unwrap()
        );
    }

    #[test]
    fn indexed_scale_uses_base_value_as_one_hundred() {
        let scale = PriceScale::with_mode(
            PriceRange::new(50.0, 150.0).unwrap(),
            200.0,
            PriceScaleMode::IndexedTo100,
            100.0,
        )
        .unwrap();
        assert_eq!(scale.price_to_coordinate(100.0), Some(100.0));
        assert!((scale.coordinate_to_price(100.0).unwrap() - 100.0).abs() < 1e-10);
    }

    #[test]
    fn rejects_invalid_mode_configuration() {
        assert!(
            PriceScale::with_mode(
                PriceRange::new(-1.0, 10.0).unwrap(),
                100.0,
                PriceScaleMode::Logarithmic,
                1.0
            )
            .is_some()
        );
        assert!(
            PriceScale::with_mode(
                PriceRange::new(1.0, 10.0).unwrap(),
                100.0,
                PriceScaleMode::Percentage,
                0.0
            )
            .is_none()
        );
        assert!(
            PriceScale::with_mode(
                PriceRange::new(1.0, 10.0).unwrap(),
                100.0,
                PriceScaleMode::IndexedTo100,
                f64::NAN
            )
            .is_none()
        );
    }
}
