//! Series lifecycle, options and validated historical/live data mutation.

use super::*;

impl Chart {
    /// Returns the reference baselines configured by visible series.
    ///
    /// # Process
    /// The chart traverses visible panes and their series in stable rendering
    /// order. Hidden series, hidden scales, disabled baselines and scales that
    /// are not Percentage or IndexedTo100 are excluded. Each descriptor combines
    /// the scale's raw reference value with the owning series' stroke options.
    ///
    /// # Returns
    /// One descriptor per eligible series. Multiple series sharing a scale
    /// intentionally retain their own color, width and pattern; the host can
    /// render each descriptor with that series' scale transform.
    ///
    /// # Example
    ///     use rview_charts::{
    ///         Chart, ChartOptions, PriceScaleMode, PriceScaleOptions, SeriesKind,
    ///     };
    ///     let mut chart = Chart::new(ChartOptions::default());
    ///     let pane = chart.pane_ids()[0];
    ///     let series = chart.add_series(SeriesKind::Line);
    ///     chart.apply_price_scale_options(
    ///         pane,
    ///         "right",
    ///         PriceScaleOptions {
    ///             mode: PriceScaleMode::Percentage,
    ///             base_value: 125.0,
    ///             ..PriceScaleOptions::default()
    ///         },
    ///     ).expect("valid relative scale");
    ///     let baselines = chart.base_lines();
    ///     assert_eq!(baselines[0].value, 125.0);
    ///     assert_eq!(baselines[0].series_id, series);
    ///
    /// # Usage and guidance
    /// Use these descriptors to draw a reference line behind the associated
    /// series. Do not infer the baseline from the latest data point: it is the
    /// configured scale reference and must pass through that scale's transform.
    /// Keep text measurement, clipping and backend drawing in the host adapter.
    #[must_use]
    pub fn base_lines(&self) -> Vec<BaseLineDescriptor> {
        self.base_lines_for_range(None)
    }

    /// Returns baseline descriptors using the first value in the visible viewport.
    ///
    /// # Parameters
    /// - `visible_range`: Inclusive logical-index viewport used to select the
    ///   reference value across visible series assigned to each relative scale.
    ///
    /// # Process
    /// Resolves the first non-whitespace point by chart-wide logical index and
    /// keeps each eligible series' own baseline style. If a scale has no usable
    /// point in the viewport, its configured base value is retained.
    ///
    /// # Returns
    /// Baseline descriptors for visible Percentage and IndexedTo100 series.
    ///
    /// # Example
    ///     use rview_charts::{Chart, ChartOptions, LogicalRange, SeriesKind};
    ///     let mut chart = Chart::new(ChartOptions::default());
    ///     chart.add_series(SeriesKind::Line);
    ///     let viewport = LogicalRange::new(0.0, 10.0).expect("valid range");
    ///     let baselines = chart.base_lines_in_range(viewport);
    ///     assert!(baselines.is_empty());
    ///
    /// # Usage and guidance
    /// Pass the same range used to construct the rendered price scales. This
    /// keeps baseline geometry aligned with ticks, crosshair values and labels.
    #[must_use]
    pub fn base_lines_in_range(&self, visible_range: LogicalRange) -> Vec<BaseLineDescriptor> {
        self.base_lines_for_range(Some(visible_range))
    }

    fn base_lines_for_range(&self, visible_range: Option<LogicalRange>) -> Vec<BaseLineDescriptor> {
        let mut lines = Vec::new();
        for pane in self.panes.values().filter(|pane| pane.options.visible) {
            for series_id in &pane.series_ids {
                let Some(series) = self.series.get(series_id) else {
                    continue;
                };
                if !series.options.visible || !series.options.base_line_visible {
                    continue;
                }
                let Some(scale) =
                    self.price_scale_options(pane.id(), &series.options.price_scale_id)
                else {
                    continue;
                };
                if !scale.visible
                    || !matches!(
                        scale.mode,
                        PriceScaleMode::Percentage | PriceScaleMode::IndexedTo100
                    )
                {
                    continue;
                }
                lines.push(BaseLineDescriptor {
                    series_id: *series_id,
                    pane_id: pane.id(),
                    price_scale_id: series.options.price_scale_id.clone(),
                    value: self
                        .first_value_for_scale(
                            pane.id(),
                            &series.options.price_scale_id,
                            visible_range,
                        )
                        .unwrap_or(scale.base_value),
                    color: series
                        .options
                        .base_line_color
                        .unwrap_or(crate::Color::rgb(178, 181, 190)),
                    width: series.options.base_line_width,
                    style: series.options.base_line_style,
                });
            }
        }
        lines
    }

    /// Returns semantic latest-price lines for visible series with the option enabled.
    /// Scale visibility and pane membership are resolved by the engine; adapters only
    /// map the returned value and style to backend geometry.
    #[must_use]
    pub fn last_price_lines(&self) -> Vec<LastPriceLine> {
        let mut lines = Vec::new();
        for pane in self.panes.values().filter(|pane| pane.options.visible) {
            for series_id in &pane.series_ids {
                let Some(series) = self.series.get(series_id) else {
                    continue;
                };
                if !series.options.visible || !series.options.price_line_visible {
                    continue;
                }
                let Some(latest) = series
                    .data
                    .iter()
                    .rev()
                    .find(|point| !matches!(point, SeriesData::Whitespace(_)))
                else {
                    continue;
                };
                let (value, directional_color) = match latest {
                    SeriesData::Whitespace(_) => continue,
                    SeriesData::Candlestick(point) => (
                        point.close,
                        if point.close >= point.open {
                            series.options.up_color
                        } else {
                            series.options.down_color
                        },
                    ),
                    SeriesData::Bar(point) => (
                        point.close,
                        if point.close >= point.open {
                            series.options.up_color
                        } else {
                            series.options.down_color
                        },
                    ),
                    SeriesData::Line(point) | SeriesData::Area(point) => {
                        (point.value, series.options.color)
                    }
                    SeriesData::Histogram(point) => (
                        point.value,
                        point.color.unwrap_or_else(|| {
                            if point.value >= series.options.histogram.base_value {
                                series
                                    .options
                                    .histogram
                                    .positive_color
                                    .unwrap_or(series.options.up_color)
                            } else {
                                series
                                    .options
                                    .histogram
                                    .negative_color
                                    .unwrap_or(series.options.down_color)
                            }
                        }),
                    ),
                };
                let scale = self
                    .price_scale_options(pane.id(), &series.options.price_scale_id)
                    .unwrap_or_default();
                if !scale.visible || scale.position == PriceScalePosition::None {
                    continue;
                }
                lines.push(LastPriceLine {
                    series_id: *series_id,
                    pane_id: pane.id(),
                    price_scale_id: series.options.price_scale_id.clone(),
                    value,
                    color: series.options.price_line_color.unwrap_or(directional_color),
                    width: series.options.price_line_width,
                    style: series.options.price_line_style,
                });
            }
        }
        lines
    }

    /// Removes a series, its pane membership and its attached price lines.
    ///
    /// # Parameters
    /// - `id`: Stable identifier of the series to remove.
    ///
    /// # Process
    /// Removes the series from the chart registry and every pane membership,
    /// deletes explicit price lines owned by that series, and rebuilds the
    /// chart-wide time index from the remaining data. Named price-scale
    /// configuration is retained because it belongs to the pane, not the
    /// removed series.
    ///
    /// # Returns
    /// The removed series, or `ChartError::UnknownSeries` when `id` is not
    /// present. A failed removal leaves the chart unchanged.
    ///
    /// # Example
    ///     use rview_charts::{Chart, ChartOptions, SeriesKind};
    ///     let mut chart = Chart::new(ChartOptions::default());
    ///     let id = chart.add_series(SeriesKind::Line);
    ///     let removed = chart.remove_series(id).expect("series exists");
    ///     assert_eq!(removed.id(), id);
    ///     assert!(chart.series(id).is_none());
    ///
    /// # Usage and guidance
    /// Remove a series through this method rather than editing pane membership
    /// directly, so dependent overlays and the shared time index stay coherent.
    pub fn remove_series(&mut self, id: SeriesId) -> Result<ChartSeries, ChartError> {
        let series = self.series.remove(&id).ok_or(ChartError::UnknownSeries)?;
        for pane in self.panes.values_mut() {
            pane.series_ids.retain(|series_id| *series_id != id);
        }
        self.price_lines.retain(|_, line| line.series_id() != id);
        self.price_markers
            .retain(|_, marker| marker.series_id() != id);
        self.rebuild_time_points();
        Ok(series)
    }

    /// Adds an empty series to the default pane.
    ///
    /// # Parameters
    /// - `kind`: Built-in visual series type.
    ///
    /// # Returns
    /// A stable identifier unique within this chart instance.
    ///
    /// # Panics
    /// Panics only if the chart has exhausted its series identifier space.
    /// Use `Chart::try_add_series` when that condition must be handled.
    ///
    /// # Example
    ///     use rview_charts::{Chart, ChartOptions, SeriesKind};
    ///     let mut chart = Chart::new(ChartOptions::default());
    ///     let id = chart.add_series(SeriesKind::Line);
    ///     assert_eq!(chart.series(id).expect("series exists").kind(), SeriesKind::Line);
    ///
    /// # Usage and guidance
    /// This is the concise convenience method for the chart's first pane.
    /// Use the fallible variant for code that must not panic on ID exhaustion.
    pub fn add_series(&mut self, kind: SeriesKind) -> SeriesId {
        self.try_add_series(kind)
            .expect("chart series identifier space exhausted")
    }

    /// Adds an empty series to the default pane without panicking.
    ///
    /// # Parameters
    /// - `kind`: Built-in visual series type.
    ///
    /// # Process
    /// Resolves the default pane and delegates to the same validated,
    /// monotonic identifier allocation used by `add_series_to_pane`.
    ///
    /// # Returns
    /// The new series identifier, or `ChartError::SeriesIdExhausted`.
    ///
    /// # Example
    ///     use rview_charts::{Chart, ChartOptions, SeriesKind};
    ///     let mut chart = Chart::new(ChartOptions::default());
    ///     let id = chart.try_add_series(SeriesKind::Line).expect("ID available");
    ///     assert!(chart.series(id).is_some());
    ///
    /// # Usage and guidance
    /// Prefer this method in reusable libraries and long-lived applications
    /// where allocation failure should be propagated rather than panicked.
    pub fn try_add_series(&mut self, kind: SeriesKind) -> Result<SeriesId, ChartError> {
        let pane_id = *self
            .panes
            .keys()
            .next()
            .expect("chart always retains a pane");
        self.add_series_to_pane(kind, pane_id)
    }

    /// Adds an empty series to the requested pane.
    ///
    /// # Parameters
    /// - `kind`: Built-in visual series type.
    /// - `pane_id`: Existing pane that will own the new series.
    ///
    /// # Process
    /// Validates the pane and reserves the next monotonically increasing
    /// identifier before mutating either the series registry or pane
    /// membership. Identifier exhaustion is reported without changing state.
    ///
    /// # Returns
    /// The new stable identifier, or `ChartError::UnknownPane` /
    /// `ChartError::SeriesIdExhausted` when creation cannot proceed.
    ///
    /// # Example
    ///     use rview_charts::{Chart, ChartOptions, SeriesKind};
    ///     let mut chart = Chart::new(ChartOptions::default());
    ///     let pane = chart.pane_ids()[0];
    ///     let id = chart.add_series_to_pane(SeriesKind::Line, pane)
    ///         .expect("pane and identifier available");
    ///     assert_eq!(chart.pane(pane).unwrap().series_ids(), &[id]);
    ///
    /// # Usage and guidance
    /// Prefer this method when a series belongs to a non-default pane. Use
    /// `Chart::add_series` for the default pane.
    pub fn add_series_to_pane(
        &mut self,
        kind: SeriesKind,
        pane_id: PaneId,
    ) -> Result<SeriesId, ChartError> {
        if !self.panes.contains_key(&pane_id) {
            return Err(ChartError::UnknownPane);
        }
        let next_series_id = self
            .next_series_id
            .checked_add(1)
            .ok_or(ChartError::SeriesIdExhausted)?;
        let id = SeriesId::new(self.next_series_id);
        let pane = self
            .panes
            .get_mut(&pane_id)
            .ok_or(ChartError::UnknownPane)?;
        self.next_series_id = next_series_id;
        self.series.insert(
            id,
            ChartSeries {
                id,
                kind,
                options: SeriesOptions::default(),
                data: Vec::new(),
            },
        );
        pane.series_ids.push(id);
        Ok(id)
    }

    /// Replaces a series' options and returns the previous configuration.
    pub fn apply_series_options(
        &mut self,
        id: SeriesId,
        options: SeriesOptions,
    ) -> Result<SeriesOptions, ChartError> {
        if !options.is_valid() {
            return Err(ChartError::InvalidSeriesOptions);
        }
        let series = self.series.get_mut(&id).ok_or(ChartError::UnknownSeries)?;
        Ok(std::mem::replace(&mut series.options, options))
    }

    /// Returns an immutable series by identifier.
    #[must_use]
    pub fn series(&self, id: SeriesId) -> Option<&ChartSeries> {
        self.series.get(&id)
    }

    /// Returns all series identifiers in stable order.
    #[must_use]
    pub fn series_ids(&self) -> Vec<SeriesId> {
        self.series.keys().copied().collect()
    }

    /// Returns semantic latest-value labels for visible, populated series.
    ///
    /// Labels are ordered by pane creation and series rendering order. Hidden
    /// panes, hidden series, disabled last-value labels and empty series are
    /// excluded. Formatting is taken from each series' own named price scale.
    #[must_use]
    pub fn last_value_labels(&self) -> Vec<LastValueLabel> {
        self.last_value_labels_for_range(None)
    }

    /// Returns semantic latest-value labels formatted against a visible viewport.
    ///
    /// # Parameters
    /// - `visible_range`: Inclusive logical-index viewport that determines the
    ///   reference value for Percentage and IndexedTo100 scales.
    ///
    /// # Process
    /// Resolves each visible series' latest non-whitespace value, then formats
    /// it with the owning scale's options and first valid value in the viewport.
    /// Normal and logarithmic scales keep their raw-price formatting.
    ///
    /// # Returns
    /// Labels in pane and series rendering order. A viewport without a usable
    /// reference falls back to the scale's configured base value.
    ///
    /// # Example
    ///     use rview_charts::{Chart, ChartOptions, LogicalRange, SeriesKind};
    ///     let mut chart = Chart::new(ChartOptions::default());
    ///     chart.add_series(SeriesKind::Line);
    ///     let viewport = LogicalRange::new(0.0, 10.0).expect("valid range");
    ///     let labels = chart.last_value_labels_in_range(viewport);
    ///     assert!(labels.is_empty());
    ///
    /// # Usage and guidance
    /// Pass the same range used by the renderer's price scale. The method
    /// returns semantic data only; coordinate mapping and painting belong to
    /// the host adapter.
    #[must_use]
    pub fn last_value_labels_in_range(&self, visible_range: LogicalRange) -> Vec<LastValueLabel> {
        self.last_value_labels_for_range(Some(visible_range))
    }

    fn last_value_labels_for_range(
        &self,
        visible_range: Option<LogicalRange>,
    ) -> Vec<LastValueLabel> {
        let mut labels = Vec::new();
        for pane in self.panes.values().filter(|pane| pane.options.visible) {
            for series_id in &pane.series_ids {
                let Some(series) = self.series.get(series_id) else {
                    continue;
                };
                if !series.options.visible || !series.options.last_value_visible {
                    continue;
                }
                let Some(latest) = series
                    .data
                    .iter()
                    .rev()
                    .find(|point| !matches!(point, SeriesData::Whitespace(_)))
                else {
                    continue;
                };
                let (value, color) = match latest {
                    SeriesData::Whitespace(_) => continue,
                    SeriesData::Candlestick(point) => (
                        point.close,
                        if point.close >= point.open {
                            series.options.up_color
                        } else {
                            series.options.down_color
                        },
                    ),
                    SeriesData::Bar(point) => (
                        point.close,
                        if point.close >= point.open {
                            series.options.up_color
                        } else {
                            series.options.down_color
                        },
                    ),
                    SeriesData::Line(point) | SeriesData::Area(point) => {
                        (point.value, series.options.color)
                    }
                    SeriesData::Histogram(point) => (
                        point.value,
                        point.color.unwrap_or_else(|| {
                            if point.value >= series.options.histogram.base_value {
                                series
                                    .options
                                    .histogram
                                    .positive_color
                                    .unwrap_or(series.options.up_color)
                            } else {
                                series
                                    .options
                                    .histogram
                                    .negative_color
                                    .unwrap_or(series.options.down_color)
                            }
                        }),
                    ),
                };
                let scale_options = self
                    .price_scale_options(pane.id(), &series.options.price_scale_id)
                    .unwrap_or_default();
                if !scale_options.visible || scale_options.position == PriceScalePosition::None {
                    continue;
                }
                let base_value = if matches!(
                    scale_options.mode,
                    PriceScaleMode::Percentage | PriceScaleMode::IndexedTo100
                ) {
                    self.first_value_for_scale(
                        pane.id(),
                        &series.options.price_scale_id,
                        visible_range,
                    )
                    .unwrap_or(scale_options.base_value)
                } else {
                    scale_options.base_value
                };
                let price_format = self.resolved_price_format(
                    pane.id(),
                    &series.options.price_scale_id,
                    scale_options.price_format,
                );
                let formatted =
                    price_format.format_for_scale(value, scale_options.mode, base_value, 2);
                let text = if series.options.title.is_empty() {
                    formatted
                } else {
                    format!("{}  {formatted}", series.options.title)
                };
                labels.push(LastValueLabel {
                    series_id: *series_id,
                    pane_id: pane.id(),
                    price_scale_id: series.options.price_scale_id.clone(),
                    value,
                    text,
                    color,
                });
            }
        }
        labels
    }

    /// Replaces all data for a series after validating the complete input.
    ///
    /// # Parameters
    /// - id: Target series identifier.
    /// - data: Complete history, strictly ascending by time.
    ///
    /// # Process
    /// Each point is checked for a matching series kind and valid numeric
    /// values. Timestamps must be strictly ascending. Existing data is
    /// replaced only after the entire input passes validation (atomic update).
    ///
    /// # Returns
    /// Ok on success. Returns UnknownSeries, SeriesTypeMismatch or InvalidData
    /// on failure; previous series data remains unchanged.
    ///
    /// # Example
    ///     use rview_charts::{Chart, ChartOptions, LineData, SeriesData, SeriesKind, Time};
    ///     let mut chart = Chart::new(ChartOptions::default());
    ///     let id = chart.add_series(SeriesKind::Line);
    ///     chart.set_data(id, vec![SeriesData::Line(LineData {
    ///         time: Time::UtcTimestamp(100), value: 42.0,
    ///     })]).expect("valid line data");
    ///     assert_eq!(chart.series(id).expect("series").data().len(), 1);
    pub fn set_data(&mut self, id: SeriesId, data: Vec<SeriesData>) -> Result<(), ChartError> {
        let series = self.series.get(&id).ok_or(ChartError::UnknownSeries)?;
        validate_series_data(series.kind, &data)?;
        self.series
            .get_mut(&id)
            .ok_or(ChartError::UnknownSeries)?
            .data = data;
        self.rebuild_time_points();
        Ok(())
    }

    /// Inserts or replaces the latest point in a series.
    ///
    /// # Parameters
    /// - id: Target series identifier.
    /// - point: New point of the matching series type.
    ///
    /// # Process
    /// The point is validated before mutation. Equal time replaces the latest
    /// point (live candle update); later time appends. Older time is rejected.
    ///
    /// # Returns
    /// Ok when applied, or a ChartError without changing the series.
    ///
    /// # Example
    ///     use rview_charts::{Chart, ChartOptions, CandlestickData, SeriesData, SeriesKind, Time};
    ///     let mut chart = Chart::new(ChartOptions::default());
    ///     let id = chart.add_series(SeriesKind::Candlestick);
    ///     let candle = |close| SeriesData::Candlestick(CandlestickData {
    ///         time: Time::UtcTimestamp(100), open: 10.0, high: 12.0,
    ///         low: 9.0, close,
    ///     });
    ///     chart.update(id, candle(11.0)).expect("first update");
    ///     chart.update(id, candle(11.5)).expect("replace live candle");
    ///     assert_eq!(chart.series(id).expect("series").data().len(), 1);
    pub fn update(&mut self, id: SeriesId, point: SeriesData) -> Result<(), ChartError> {
        let series = self.series.get(&id).ok_or(ChartError::UnknownSeries)?;
        validate_point_kind(series.kind, &point)?;
        point.validate()?;

        if let Some(latest) = series.data.last()
            && !latest.time().same_representation(point.time())
        {
            return Err(DataError::MixedTimeRepresentation.into());
        }
        if let Some(latest) = series.data.last()
            && point.time() < latest.time()
        {
            return Err(DataError::UpdateOlderThanLatest.into());
        }

        let adds_time_point = !series
            .data
            .last()
            .is_some_and(|latest| latest.time() == point.time());
        let series = self.series.get_mut(&id).ok_or(ChartError::UnknownSeries)?;
        if adds_time_point {
            series.data.push(point);
        } else if let Some(latest) = series.data.last_mut() {
            *latest = point;
        }
        if adds_time_point {
            self.rebuild_time_points();
        }
        Ok(())
    }
}

fn validate_series_data(kind: SeriesKind, data: &[SeriesData]) -> Result<(), ChartError> {
    let mut previous: Option<&crate::time::Time> = None;
    for point in data {
        validate_point_kind(kind, point)?;
        point.validate()?;
        if let Some(time) = previous {
            if !time.same_representation(point.time()) {
                return Err(DataError::MixedTimeRepresentation.into());
            }
            if time >= point.time() {
                return Err(DataError::NonAscendingTime.into());
            }
        }
        previous = Some(point.time());
    }
    Ok(())
}

fn validate_point_kind(kind: SeriesKind, point: &SeriesData) -> Result<(), ChartError> {
    let matches = matches!(point, SeriesData::Whitespace(_))
        || matches!(
            (kind, point),
            (SeriesKind::Candlestick, SeriesData::Candlestick(_))
                | (SeriesKind::Bar, SeriesData::Bar(_))
                | (SeriesKind::Line, SeriesData::Line(_))
                | (SeriesKind::Area, SeriesData::Area(_))
                | (SeriesKind::Histogram, SeriesData::Histogram(_))
        );
    if matches {
        Ok(())
    } else {
        Err(ChartError::SeriesTypeMismatch)
    }
}
