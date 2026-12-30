//! Persistent named price-scale configuration and scale construction.

use super::*;

impl Chart {
    pub(super) fn first_value_for_scale(
        &self,
        pane_id: PaneId,
        price_scale_id: &str,
        visible_range: Option<LogicalRange>,
    ) -> Option<f64> {
        let pane = self.panes.get(&pane_id)?;
        let logical_bounds = if let Some(range) = visible_range {
            if !range.from.is_finite()
                || !range.to.is_finite()
                || range.to <= range.from
                || self.time_points.is_empty()
                || range.to < 0.0
                || range.from > (self.time_points.len() - 1) as f64
            {
                return None;
            }
            Some((
                range.from.floor().max(0.0) as usize,
                (range.to.ceil().max(0.0) as usize).min(self.time_points.len() - 1),
            ))
        } else {
            None
        };
        let mut first: Option<(usize, f64)> = None;
        for series_id in &pane.series_ids {
            let Some(series) = self.series.get(series_id) else {
                continue;
            };
            if !series.options.visible || series.options.price_scale_id != price_scale_id {
                continue;
            }
            for point in &series.data {
                if matches!(point, SeriesData::Whitespace(_)) {
                    continue;
                }
                let timestamp = point.time().unix_seconds()?;
                let logical_index = self
                    .time_points
                    .binary_search_by(|time| {
                        time.unix_seconds()
                            .expect("chart time index contains only validated timestamps")
                            .cmp(&timestamp)
                    })
                    .expect("series data timestamps are present in the chart time index");
                if logical_bounds
                    .is_some_and(|(first, last)| logical_index < first || logical_index > last)
                {
                    continue;
                }
                let value = match point {
                    SeriesData::Candlestick(value) => value.close,
                    SeriesData::Bar(value) => value.close,
                    SeriesData::Line(value) | SeriesData::Area(value) => value.value,
                    SeriesData::Histogram(value) => value.value,
                    SeriesData::Whitespace(_) => continue,
                };
                if first.is_none_or(|(first_index, _)| logical_index < first_index) {
                    first = Some((logical_index, value));
                }
                break;
            }
        }
        first.map(|(_, value)| value)
    }

    /// Builds a configured scale using only points intersecting a logical viewport.
    #[must_use]
    pub fn configured_price_scale_for_range(
        &self,
        pane_id: PaneId,
        price_scale_id: &str,
        height: f64,
        visible_range: LogicalRange,
    ) -> Option<PriceScale> {
        let mut options = self.price_scale_options(pane_id, price_scale_id)?;
        options.price_format =
            self.resolved_price_format(pane_id, price_scale_id, options.price_format);
        if !options.visible {
            return None;
        }
        let range = if options.auto_scale {
            self.autoscale_price_range_in_range(pane_id, price_scale_id, visible_range)?
        } else {
            options.visible_range?
        };
        if matches!(
            options.mode,
            PriceScaleMode::Percentage | PriceScaleMode::IndexedTo100
        ) {
            options.base_value =
                self.first_value_for_scale(pane_id, price_scale_id, Some(visible_range))?;
        }
        PriceScale::with_options(range, height, options)
    }

    /// Builds a scale from an adapter-selected price range and logical viewport.
    ///
    /// # Parameters
    /// - `pane_id`: Pane that owns the named scale.
    /// - `price_scale_id`: Stable scale identifier within the pane.
    /// - `height`: Drawable scale height in logical pixels.
    /// - `price_range`: Price bounds selected by the host's range policy.
    /// - `visible_range`: Logical time interval used for relative-scale reference.
    ///
    /// # Process
    /// Applies the persisted scale options and, for Percentage or IndexedTo100,
    /// resolves the first visible value across the scale's visible series. If the
    /// viewport has no usable value, the configured base value is retained.
    ///
    /// # Returns
    /// The configured scale, or `None` when the pane, scale, range or geometry
    /// cannot produce a valid scale.
    ///
    /// # Example
    ///     use rview_charts::{Chart, ChartOptions, LogicalRange, PriceRange};
    ///     let chart = Chart::new(ChartOptions::default());
    ///     let pane = chart.pane_ids()[0];
    ///     let viewport = LogicalRange::new(0.0, 10.0).expect("valid range");
    ///     let scale = chart.price_scale_with_range(
    ///         pane,
    ///         "right",
    ///         120.0,
    ///         PriceRange::new(0.0, 10.0).expect("valid price range"),
    ///         viewport,
    ///     );
    ///     assert!(scale.is_some());
    ///
    /// # Usage and guidance
    /// Use this when the host owns price-range selection but the engine must
    /// retain responsibility for scale transforms and viewport reference values.
    #[must_use]
    pub fn price_scale_with_range(
        &self,
        pane_id: PaneId,
        price_scale_id: &str,
        height: f64,
        price_range: PriceRange,
        visible_range: LogicalRange,
    ) -> Option<PriceScale> {
        let mut options = self.price_scale_options(pane_id, price_scale_id)?;
        options.price_format =
            self.resolved_price_format(pane_id, price_scale_id, options.price_format);
        if !options.visible {
            return None;
        }
        if matches!(
            options.mode,
            PriceScaleMode::Percentage | PriceScaleMode::IndexedTo100
        ) {
            options.base_value = self
                .first_value_for_scale(pane_id, price_scale_id, Some(visible_range))
                .unwrap_or(options.base_value);
        }
        PriceScale::with_options(price_range, height, options)
    }

    /// Builds an independent price scale from the visible data assigned to it.
    #[must_use]
    pub fn price_scale_for(
        &self,
        pane_id: PaneId,
        price_scale_id: &str,
        height: f64,
        mode: PriceScaleMode,
        base_value: f64,
    ) -> Option<PriceScale> {
        let range = self.autoscale_price_range(pane_id, price_scale_id)?;
        PriceScale::with_mode(range, height, mode, base_value)
    }

    /// Resolves the shared scale formatter from its first visible series.
    ///
    /// # Parameters
    /// - `pane_id`: Pane containing the named price scale.
    /// - `price_scale_id`: Scale whose formatter should be resolved.
    /// - `fallback`: Persisted scale-level format used when the selected series
    ///   does not define an override.
    ///
    /// # Process
    /// Traverses series in stable pane rendering order and selects the first
    /// visible series assigned to the scale. Its optional format takes precedence.
    /// Hidden series are skipped, matching upstream formatter-source selection.
    ///
    /// # Returns
    /// The selected series format or `fallback` when no override is available.
    ///
    /// # Example
    ///     use rview_charts::{Chart, ChartOptions, PriceFormat, SeriesKind};
    ///     let chart = Chart::new(ChartOptions::default());
    ///     let pane = chart.pane_ids()[0];
    ///     let format = chart.resolved_price_format(pane, "right", PriceFormat::default());
    ///     assert_eq!(format, PriceFormat::default());
    ///
    /// # Usage and guidance
    /// Use the same resolved format for axis ticks and crosshair labels. The
    /// scale-level fallback remains the single source of truth when no series
    /// override is configured.
    pub fn resolved_price_format(
        &self,
        pane_id: PaneId,
        price_scale_id: &str,
        fallback: PriceFormat,
    ) -> PriceFormat {
        let mut resolved = self
            .panes
            .get(&pane_id)
            .and_then(|pane| {
                pane.series_ids
                    .iter()
                    .filter_map(|series_id| self.series.get(series_id))
                    .find(|series| {
                        series.options.visible && series.options.price_scale_id == price_scale_id
                    })
                    .and_then(|series| series.options.price_format)
            })
            .unwrap_or(fallback);
        resolved.number_format = self.options.locale.number_format();
        resolved
    }

    /// Returns the options for a named scale in a pane, using defaults when unset.
    #[must_use]
    pub fn price_scale_options(
        &self,
        pane_id: PaneId,
        price_scale_id: &str,
    ) -> Option<PriceScaleOptions> {
        if !self.panes.contains_key(&pane_id) || price_scale_id.trim().is_empty() {
            return None;
        }
        Some(
            self.price_scales
                .get(&(pane_id, price_scale_id.to_owned()))
                .copied()
                .unwrap_or_default(),
        )
    }

    /// Replaces the persistent options for a named scale in a pane.
    ///
    /// Options are isolated by both pane and scale identifier. Invalid
    /// configurations are rejected without changing the previous value.
    pub fn apply_price_scale_options(
        &mut self,
        pane_id: PaneId,
        price_scale_id: &str,
        options: PriceScaleOptions,
    ) -> Result<PriceScaleOptions, ChartError> {
        if !options.is_valid() || price_scale_id.trim().is_empty() {
            return Err(ChartError::InvalidPriceScaleOptions);
        }
        if !self.panes.contains_key(&pane_id) {
            return Err(ChartError::UnknownPane);
        }
        Ok(self
            .price_scales
            .insert((pane_id, price_scale_id.to_owned()), options)
            .unwrap_or_default())
    }

    /// Returns the configured axis placement for a named scale.
    #[must_use]
    pub fn price_scale_position(
        &self,
        pane_id: PaneId,
        price_scale_id: &str,
    ) -> Option<PriceScalePosition> {
        self.price_scale_options(pane_id, price_scale_id)
            .filter(|options| options.visible)
            .map(|options| options.position)
    }

    /// Builds a scale using its persisted configuration and selected data range.
    ///
    /// An explicit visible range is required when autoscaling is disabled.
    #[must_use]
    pub fn configured_price_scale_for(
        &self,
        pane_id: PaneId,
        price_scale_id: &str,
        height: f64,
    ) -> Option<PriceScale> {
        let mut options = self.price_scale_options(pane_id, price_scale_id)?;
        options.price_format =
            self.resolved_price_format(pane_id, price_scale_id, options.price_format);
        if !options.visible {
            return None;
        }
        let range = if options.auto_scale {
            self.autoscale_price_range(pane_id, price_scale_id)?
        } else {
            options.visible_range?
        };
        if matches!(
            options.mode,
            PriceScaleMode::Percentage | PriceScaleMode::IndexedTo100
        ) {
            options.base_value = self.first_value_for_scale(pane_id, price_scale_id, None)?;
        }
        PriceScale::with_options(range, height, options)
    }
}
