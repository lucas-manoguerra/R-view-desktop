//! Horizontal logical-index scale.

/// Visible logical-index interval. Fractional values allow smooth scrolling.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LogicalRange {
    /// First visible logical index.
    pub from: f64,
    /// Last visible logical index.
    pub to: f64,
}

impl LogicalRange {
    /// Creates a valid non-empty logical range.
    pub fn new(from: f64, to: f64) -> Option<Self> {
        (from.is_finite() && to.is_finite() && to > from).then_some(Self { from, to })
    }

    /// Returns the number of logical units in the interval.
    #[must_use]
    pub fn length(self) -> f64 {
        self.to - self.from
    }

    /// Moves the visible interval by a number of logical bars.
    ///
    /// Positive values move toward later data; negative values move earlier.
    /// Returns None when the delta or resulting range is not finite.
    pub fn shifted(self, delta: f64) -> Option<Self> {
        if !delta.is_finite() {
            return None;
        }
        Self::new(self.from + delta, self.to + delta)
    }

    /// Zooms around an anchor expressed as a fraction of the viewport width.
    ///
    /// A factor below one zooms in; a factor above one zooms out. The anchor
    /// remains at the same relative screen position after zooming.
    /// The resulting span is clamped to a practical range.
    pub fn zoomed(self, factor: f64, anchor_fraction: f64) -> Option<Self> {
        if !factor.is_finite() || factor <= 0.0 || !anchor_fraction.is_finite() {
            return None;
        }
        let anchor_fraction = anchor_fraction.clamp(0.0, 1.0);
        let anchor = self.from + self.length() * anchor_fraction;
        let span = (self.length() * factor).clamp(0.01, 1_000_000_000.0);
        Self::new(
            anchor - span * anchor_fraction,
            anchor + span * (1.0 - anchor_fraction),
        )
    }
}

/// Maps logical time indices to horizontal logical-pixel coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeScale {
    range: LogicalRange,
    width: f64,
    bar_spacing: f64,
    right_offset: f64,
}

impl TimeScale {
    /// Creates a scale for a visible range and viewport width.
    ///
    /// # Parameters
    /// - range: Visible logical index range.
    /// - width: Viewport width in logical pixels; must be finite and positive.
    ///
    /// # Returns
    /// None for invalid dimensions or ranges.
    ///
    /// # Example
    ///     use rview_charts::{LogicalRange, TimeScale};
    ///     let scale = TimeScale::new(LogicalRange::new(10.0, 20.0).unwrap(), 500.0).unwrap();
    ///     assert!((scale.logical_to_coordinate(10.0).unwrap()).abs() < 1e-9);
    pub fn new(range: LogicalRange, width: f64) -> Option<Self> {
        if !width.is_finite() || width <= 0.0 {
            return None;
        }
        Some(Self {
            range,
            width,
            bar_spacing: width / range.length(),
            right_offset: 0.0,
        })
    }

    /// Returns the visible logical range.
    #[must_use]
    pub const fn visible_range(self) -> LogicalRange {
        self.range
    }

    /// Returns the horizontal viewport width.
    #[must_use]
    pub const fn width(self) -> f64 {
        self.width
    }

    /// Converts a logical index to an x coordinate.
    pub fn logical_to_coordinate(self, logical: f64) -> Option<f64> {
        if !logical.is_finite() {
            return None;
        }
        Some((logical - self.range.from) * self.bar_spacing)
    }

    /// Converts an x coordinate to a fractional logical index.
    pub fn coordinate_to_logical(self, x: f64) -> Option<f64> {
        if !x.is_finite() || x < 0.0 || x > self.width {
            return None;
        }
        Some(self.range.from + x / self.bar_spacing)
    }

    /// Returns horizontal spacing per logical bar.
    #[must_use]
    pub const fn bar_spacing(self) -> f64 {
        self.bar_spacing
    }

    /// Returns right offset reserved for future visible-range navigation.
    #[must_use]
    pub const fn right_offset(self) -> f64 {
        self.right_offset
    }
}

/// Configuration for horizontal time-scale navigation and bar density.
///
/// Values are expressed in logical pixels and logical bars. The host can
/// apply this policy before constructing a TimeScale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeScaleOptions {
    /// Preferred distance between adjacent bars.
    pub bar_spacing: f64,
    /// Smallest permitted distance between adjacent bars.
    pub min_bar_spacing: f64,
    /// Largest permitted distance between adjacent bars.
    pub max_bar_spacing: f64,
    /// Empty logical bars reserved to the right of the latest data.
    pub right_offset: f64,
}

impl Default for TimeScaleOptions {
    fn default() -> Self {
        Self {
            bar_spacing: 6.0,
            min_bar_spacing: 2.0,
            max_bar_spacing: 24.0,
            right_offset: 0.0,
        }
    }
}

impl TimeScaleOptions {
    /// Validates the configuration.
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.bar_spacing.is_finite()
            && self.min_bar_spacing.is_finite()
            && self.max_bar_spacing.is_finite()
            && self.right_offset.is_finite()
            && self.min_bar_spacing > 0.0
            && self.max_bar_spacing >= self.min_bar_spacing
            && self.bar_spacing >= self.min_bar_spacing
            && self.bar_spacing <= self.max_bar_spacing
    }

    /// Returns the initial right-aligned range for a viewport and data count.
    pub fn initial_range(self, width: f64, data_count: usize) -> Option<LogicalRange> {
        if !self.is_valid() || !width.is_finite() || width <= 0.0 || data_count == 0 {
            return None;
        }
        let available_span = (data_count as f64 + self.right_offset).max(1.0);
        let span = (width / self.bar_spacing).clamp(1.0, available_span);
        let to = data_count as f64 - 0.5 + self.right_offset;
        LogicalRange::new(to - span, to)
    }

    /// Constrains a range to the configured bar spacing and available history.
    pub fn clamp_range(
        self,
        range: LogicalRange,
        width: f64,
        data_count: usize,
    ) -> Option<LogicalRange> {
        if !self.is_valid() || !width.is_finite() || width <= 0.0 || data_count == 0 {
            return None;
        }
        let min_span = (width / self.max_bar_spacing).max(1.0);
        let max_span = (width / self.min_bar_spacing).max(min_span);
        let span = range
            .length()
            .clamp(min_span, max_span)
            .min((data_count as f64 + self.right_offset).max(1.0));
        let left = -0.5;
        let right = data_count as f64 - 0.5 + self.right_offset;
        let from = range.from.clamp(left, right - span);
        LogicalRange::new(from, from + span)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_scale_options_enforce_bar_spacing_and_history_bounds() {
        let options = TimeScaleOptions::default();
        let initial = options.initial_range(600.0, 1_000).unwrap();
        assert!((initial.length() - 100.0).abs() < 1e-9);
        assert_eq!(initial.to, 999.5);

        let zoomed_in = options
            .clamp_range(LogicalRange::new(500.0, 501.0).unwrap(), 600.0, 1_000)
            .unwrap();
        assert!((600.0 / zoomed_in.length() - 24.0).abs() < 1e-9);

        let zoomed_out = options
            .clamp_range(LogicalRange::new(500.0, 10_000.0).unwrap(), 600.0, 1_000)
            .unwrap();
        assert!((600.0 / zoomed_out.length() - 2.0).abs() < 1e-9);
        assert_eq!(zoomed_out.to, 800.0);
        assert!(zoomed_out.from >= -0.5);
    }

    #[test]
    fn time_scale_options_validate_configuration_and_empty_data() {
        assert!(TimeScaleOptions::default().is_valid());
        assert!(
            TimeScaleOptions::default()
                .initial_range(100.0, 0)
                .is_none()
        );
        let invalid = TimeScaleOptions {
            min_bar_spacing: 0.0,
            ..TimeScaleOptions::default()
        };
        assert!(!invalid.is_valid());
        assert!(invalid.initial_range(100.0, 10).is_none());
    }

    #[test]
    fn logical_coordinate_round_trip() {
        let scale = TimeScale::new(LogicalRange::new(10.0, 30.0).unwrap(), 800.0).unwrap();
        for logical in [10.0, 12.5, 20.0, 30.0] {
            let x = scale.logical_to_coordinate(logical).unwrap();
            assert!((scale.coordinate_to_logical(x).unwrap() - logical).abs() < 1e-9);
        }
    }

    #[test]
    fn rejects_invalid_ranges_and_coordinates() {
        assert!(LogicalRange::new(2.0, 2.0).is_none());
        assert!(TimeScale::new(LogicalRange::new(0.0, 1.0).unwrap(), 0.0).is_none());
        let scale = TimeScale::new(LogicalRange::new(0.0, 1.0).unwrap(), 100.0).unwrap();
        assert!(scale.coordinate_to_logical(101.0).is_none());
    }

    #[test]
    fn shifting_preserves_range_length() {
        let range = LogicalRange::new(10.0, 30.0)
            .unwrap()
            .shifted(-4.5)
            .unwrap();
        assert_eq!(range, LogicalRange::new(5.5, 25.5).unwrap());
        assert_eq!(range.length(), 20.0);
        assert!(
            LogicalRange::new(0.0, 1.0)
                .unwrap()
                .shifted(f64::NAN)
                .is_none()
        );
    }

    #[test]
    fn zoom_keeps_anchor_fixed() {
        let original = LogicalRange::new(0.0, 100.0).unwrap();
        let zoomed = original.zoomed(0.5, 0.25).unwrap();
        assert!((zoomed.from - 12.5).abs() < 1e-9);
        assert!((zoomed.to - 62.5).abs() < 1e-9);
        assert!(original.zoomed(0.0, 0.5).is_none());
    }
}
