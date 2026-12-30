//! Explicit, user-managed horizontal price lines.

use super::{Chart, PaneId};
use crate::{ChartError, Color, LineStyle, PriceScale, SeriesId};

/// Stable identity for an explicit price line within one chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PriceLineId(u64);

impl PriceLineId {
    /// Returns the opaque identifier for diagnostics and adapter bookkeeping.
    #[must_use]
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

/// Configuration for an explicit horizontal price line.
#[derive(Debug, Clone, PartialEq)]
pub struct PriceLineOptions {
    /// Fixed raw price value.
    pub price: f64,
    /// Line and label color.
    pub color: Color,
    /// Stroke width in logical pixels.
    pub line_width: f64,
    /// Stroke pattern.
    pub line_style: LineStyle,
    /// Optional text displayed with the line and axis label.
    pub title: String,
    /// Whether the horizontal line itself is rendered.
    pub line_visible: bool,
    /// Whether a price label is shown on the price axis.
    pub axis_label_visible: bool,
    /// Whether a price label is shown in the plot area.
    pub price_label_visible: bool,
}

impl Default for PriceLineOptions {
    fn default() -> Self {
        Self {
            price: 0.0,
            color: Color::rgb(41, 155, 245),
            line_width: 1.0,
            line_style: LineStyle::Dashed,
            title: String::new(),
            line_visible: true,
            axis_label_visible: true,
            price_label_visible: true,
        }
    }
}

impl PriceLineOptions {
    /// Returns whether the numeric line configuration is valid.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.price.is_finite() && self.line_width.is_finite() && self.line_width > 0.0
    }
}

/// Stored explicit price line, attached to a series and independent of its last-value line.
#[derive(Debug, Clone, PartialEq)]
pub struct PriceLine {
    id: PriceLineId,
    series_id: SeriesId,
    options: PriceLineOptions,
}

impl PriceLine {
    /// Stable identity.
    #[must_use]
    pub const fn id(&self) -> PriceLineId {
        self.id
    }

    /// Owning series.
    #[must_use]
    pub const fn series_id(&self) -> SeriesId {
        self.series_id
    }

    /// Current configuration.
    #[must_use]
    pub fn options(&self) -> &PriceLineOptions {
        &self.options
    }
}

/// Resolved explicit price line with current pane and scale association.
#[derive(Debug, Clone, PartialEq)]
pub struct PriceLineDescriptor {
    /// Explicit line identity.
    pub id: PriceLineId,
    /// Owning series.
    pub series_id: SeriesId,
    /// Current pane containing the owning series.
    pub pane_id: PaneId,
    /// Current named price scale of the owning series.
    pub price_scale_id: String,
    /// Resolved line configuration.
    pub options: PriceLineOptions,
    /// Price text formatted by the owning price scale.
    pub formatted_price: String,
}

impl Chart {
    /// Creates an explicit price line attached to a series.
    pub fn create_price_line(
        &mut self,
        series_id: SeriesId,
        options: PriceLineOptions,
    ) -> Result<PriceLineId, ChartError> {
        if !options.is_valid() {
            return Err(ChartError::InvalidPriceLineOptions);
        }
        if !self.series.contains_key(&series_id) {
            return Err(ChartError::UnknownSeries);
        }
        let next_price_line_id = self
            .next_price_line_id
            .checked_add(1)
            .ok_or(ChartError::PriceLineIdExhausted)?;
        let id = PriceLineId(self.next_price_line_id);
        self.next_price_line_id = next_price_line_id;
        self.price_lines.insert(
            id,
            PriceLine {
                id,
                series_id,
                options,
            },
        );
        Ok(id)
    }

    /// Replaces the configuration of an explicit price line atomically.
    pub fn apply_price_line_options(
        &mut self,
        id: PriceLineId,
        options: PriceLineOptions,
    ) -> Result<PriceLineOptions, ChartError> {
        if !options.is_valid() {
            return Err(ChartError::InvalidPriceLineOptions);
        }
        let line = self
            .price_lines
            .get_mut(&id)
            .ok_or(ChartError::UnknownPriceLine)?;
        Ok(std::mem::replace(&mut line.options, options))
    }

    /// Removes an explicit price line and returns its previous state.
    pub fn remove_price_line(&mut self, id: PriceLineId) -> Result<PriceLine, ChartError> {
        self.price_lines
            .remove(&id)
            .ok_or(ChartError::UnknownPriceLine)
    }

    /// Finds the nearest visible explicit price line to a pane-local y coordinate.
    ///
    /// The caller supplies the active scale snapshot so hit testing follows the
    /// exact viewport transform used by rendering (including inversion/margins).
    #[must_use]
    pub fn hit_test_price_line(
        &self,
        pane_id: PaneId,
        price_scale_id: &str,
        coordinate: f64,
        scale: PriceScale,
        tolerance: f64,
    ) -> Option<PriceLineId> {
        if !coordinate.is_finite() || !tolerance.is_finite() || tolerance < 0.0 {
            return None;
        }
        self.price_lines()
            .into_iter()
            .filter(|line| {
                line.pane_id == pane_id
                    && line.price_scale_id == price_scale_id
                    && line.options.line_visible
            })
            .filter_map(|line| {
                let y = scale.price_to_coordinate(line.options.price)?;
                let distance = (y - coordinate).abs();
                // Keep a usable pointer target for hairlines while expanding the
                // target proportionally for thicker strokes.
                let hit_radius = tolerance.max(line.options.line_width * 0.5 + 2.0);
                (distance <= hit_radius).then_some((distance, line.id))
            })
            .min_by(|left, right| {
                left.0
                    .total_cmp(&right.0)
                    .then_with(|| left.1.cmp(&right.1))
            })
            .map(|(_, id)| id)
    }

    /// Moves an explicit price line to a new raw price without changing its style.
    pub fn move_price_line(&mut self, id: PriceLineId, price: f64) -> Result<(), ChartError> {
        if !price.is_finite() {
            return Err(ChartError::InvalidPriceLineOptions);
        }
        let line = self
            .price_lines
            .get_mut(&id)
            .ok_or(ChartError::UnknownPriceLine)?;
        line.options.price = price;
        Ok(())
    }

    /// Returns all explicit lines whose series, pane and price scale are visible.
    #[must_use]
    pub fn price_lines(&self) -> Vec<PriceLineDescriptor> {
        self.price_lines_for_range(None)
    }

    /// Returns explicit price lines formatted against a visible logical viewport.
    ///
    /// # Parameters
    /// - `visible_range`: Inclusive logical-index viewport used to select the
    ///   reference value for relative price scales.
    ///
    /// # Process
    /// Resolves each line's current series, pane and named scale, then formats
    /// its raw configured price against the first valid non-whitespace value
    /// in the viewport. Visibility and style remain owned by the engine.
    ///
    /// # Returns
    /// Visible line descriptors in stable identifier order. If the viewport
    /// contains no usable reference, the configured scale base is retained.
    ///
    /// # Example
    ///     use rview_charts::{Chart, ChartOptions, LogicalRange, SeriesKind};
    ///     let mut chart = Chart::new(ChartOptions::default());
    ///     chart.add_series(SeriesKind::Line);
    ///     let viewport = LogicalRange::new(0.0, 10.0).expect("valid range");
    ///     let lines = chart.price_lines_in_range(viewport);
    ///     assert!(lines.is_empty());
    ///
    /// # Usage and guidance
    /// Use the same viewport as the price scale used to render the line. Keep
    /// pointer hit-testing and geometry in the host adapter.
    #[must_use]
    pub fn price_lines_in_range(
        &self,
        visible_range: crate::LogicalRange,
    ) -> Vec<PriceLineDescriptor> {
        self.price_lines_for_range(Some(visible_range))
    }

    fn price_lines_for_range(
        &self,
        visible_range: Option<crate::LogicalRange>,
    ) -> Vec<PriceLineDescriptor> {
        let mut result = Vec::new();
        for line in self.price_lines.values() {
            let Some(series) = self.series.get(&line.series_id) else {
                continue;
            };
            if !series.options.visible {
                continue;
            }
            let Some((pane_id, pane)) = self
                .panes
                .iter()
                .find(|(_, pane)| pane.series_ids.contains(&line.series_id))
            else {
                continue;
            };
            if !pane.options.visible {
                continue;
            }
            let scale = self
                .price_scale_options(*pane_id, &series.options.price_scale_id)
                .unwrap_or_default();
            if !scale.visible {
                continue;
            }
            let base_value = if matches!(
                scale.mode,
                crate::PriceScaleMode::Percentage | crate::PriceScaleMode::IndexedTo100
            ) {
                self.first_value_for_scale(*pane_id, &series.options.price_scale_id, visible_range)
                    .unwrap_or(scale.base_value)
            } else {
                scale.base_value
            };
            let price_format = self.resolved_price_format(
                *pane_id,
                &series.options.price_scale_id,
                scale.price_format,
            );
            result.push(PriceLineDescriptor {
                id: line.id,
                series_id: line.series_id,
                pane_id: *pane_id,
                price_scale_id: series.options.price_scale_id.clone(),
                formatted_price: price_format.format_for_scale(
                    line.options.price,
                    scale.mode,
                    base_value,
                    2,
                ),
                options: line.options.clone(),
            });
        }
        result
    }
}
