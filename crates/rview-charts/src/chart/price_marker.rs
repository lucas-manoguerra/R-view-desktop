//! Price-anchored markers attached to series data points.

use super::{Chart, PaneId};
use crate::{ChartError, Color, MarkerShape, SeriesId, Time};

/// Stable identity for a price marker within one chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PriceMarkerId(u64);

impl PriceMarkerId {
    /// Returns the opaque identifier for diagnostics and adapter bookkeeping.
    #[must_use]
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

/// Configuration for a marker anchored to one data point of a series.
#[derive(Debug, Clone, PartialEq)]
pub struct PriceMarkerOptions {
    /// Timestamp of the owning series data point.
    pub time: Time,
    /// Raw price used as the vertical anchor.
    pub price: f64,
    /// Marker polygon shape.
    pub shape: MarkerShape,
    /// Marker fill color.
    pub color: Color,
    /// Marker width and height in logical pixels.
    pub size: f64,
}

impl PriceMarkerOptions {
    /// Returns whether the marker's numeric configuration is valid.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.time.is_valid() && self.price.is_finite() && self.size.is_finite() && self.size > 0.0
    }
}

/// Stored price marker and its owning series.
#[derive(Debug, Clone, PartialEq)]
pub struct PriceMarker {
    id: PriceMarkerId,
    series_id: SeriesId,
    options: PriceMarkerOptions,
}

impl PriceMarker {
    /// Stable marker identity.
    #[must_use]
    pub const fn id(&self) -> PriceMarkerId {
        self.id
    }

    /// Series to which this marker is attached.
    #[must_use]
    pub const fn series_id(&self) -> SeriesId {
        self.series_id
    }

    /// Current marker configuration.
    #[must_use]
    pub fn options(&self) -> &PriceMarkerOptions {
        &self.options
    }
}

/// Marker resolved against the current chart time index, pane and price scale.
#[derive(Debug, Clone, PartialEq)]
pub struct PriceMarkerDescriptor {
    /// Stable marker identity.
    pub id: PriceMarkerId,
    /// Owning series.
    pub series_id: SeriesId,
    /// Current pane containing the owning series.
    pub pane_id: PaneId,
    /// Current named price scale of the owning series.
    pub price_scale_id: String,
    /// Logical index in the chart-wide time-point union.
    pub logical_index: f64,
    /// Marker style and raw anchor.
    pub options: PriceMarkerOptions,
}

impl Chart {
    /// Creates a marker attached to an existing data point in a series.
    ///
    /// # Parameters
    /// - `series_id`: Series that owns the marker.
    /// - `options`: Timestamp, raw price and visual style.
    ///
    /// # Process
    /// Validates the marker and verifies that its timestamp exists in the
    /// owning series before allocating a monotonically increasing identifier.
    /// No chart state changes when validation or allocation fails.
    ///
    /// # Returns
    /// The new marker identifier, or an error for an unknown series, invalid
    /// options, a timestamp absent from the series, or identifier exhaustion.
    ///
    /// # Example
    /// ```
    /// use rview_charts::{Chart, ChartOptions, Color, MarkerShape, SeriesData, SeriesKind, Time};
    /// use rview_charts::{LineData, PriceMarkerOptions};
    ///
    /// let mut chart = Chart::new(ChartOptions::default());
    /// let series = chart.add_series(SeriesKind::Line);
    /// chart.set_data(series, vec![SeriesData::Line(LineData {
    ///     time: Time::UtcTimestamp(1_735_689_600),
    ///     value: 100.0,
    /// })]).unwrap();
    /// let marker = chart.create_price_marker(series, PriceMarkerOptions {
    ///     time: Time::UtcTimestamp(1_735_689_600),
    ///     price: 100.0,
    ///     shape: MarkerShape::Diamond,
    ///     color: Color::rgb(30, 144, 255),
    ///     size: 8.0,
    /// }).unwrap();
    /// assert_eq!(chart.price_markers()[0].id, marker);
    /// ```
    ///
    /// # Usage and guidance
    /// Create markers after loading the associated series data. Keep marker
    /// coordinates semantic here; map them to pixels in the rendering adapter.
    pub fn create_price_marker(
        &mut self,
        series_id: SeriesId,
        options: PriceMarkerOptions,
    ) -> Result<PriceMarkerId, ChartError> {
        self.validate_marker_target(series_id, &options)?;
        let next_id = self
            .next_price_marker_id
            .checked_add(1)
            .ok_or(ChartError::PriceMarkerIdExhausted)?;
        let id = PriceMarkerId(self.next_price_marker_id);
        self.next_price_marker_id = next_id;
        self.price_markers.insert(
            id,
            PriceMarker {
                id,
                series_id,
                options,
            },
        );
        Ok(id)
    }

    /// Atomically replaces a marker's options while retaining its identity.
    pub fn apply_price_marker_options(
        &mut self,
        id: PriceMarkerId,
        options: PriceMarkerOptions,
    ) -> Result<PriceMarkerOptions, ChartError> {
        let series_id = self
            .price_markers
            .get(&id)
            .ok_or(ChartError::UnknownPriceMarker)?
            .series_id;
        self.validate_marker_target(series_id, &options)?;
        let marker = self
            .price_markers
            .get_mut(&id)
            .expect("marker was validated");
        Ok(std::mem::replace(&mut marker.options, options))
    }

    /// Removes a marker and returns its previous state.
    pub fn remove_price_marker(&mut self, id: PriceMarkerId) -> Result<PriceMarker, ChartError> {
        self.price_markers
            .remove(&id)
            .ok_or(ChartError::UnknownPriceMarker)
    }

    /// Returns visible markers resolved against the chart-wide logical index.
    ///
    /// Markers are returned in stable identifier order. Hidden series, panes
    /// and price scales are omitted. A marker whose time point has since been
    /// removed from its series is retained in the model but not rendered.
    #[must_use]
    pub fn price_markers(&self) -> Vec<PriceMarkerDescriptor> {
        let mut result = Vec::new();
        for marker in self.price_markers.values() {
            let Some(series) = self.series.get(&marker.series_id) else {
                continue;
            };
            if !series.options.visible
                || !series
                    .data
                    .iter()
                    .any(|point| point.time().unix_seconds() == marker.options.time.unix_seconds())
            {
                continue;
            }
            let Some((pane_id, pane)) = self
                .panes
                .iter()
                .find(|(_, pane)| pane.series_ids.contains(&marker.series_id))
            else {
                continue;
            };
            if !pane.options.visible {
                continue;
            }
            let scale_options = self
                .price_scale_options(*pane_id, &series.options.price_scale_id)
                .unwrap_or_default();
            if !scale_options.visible {
                continue;
            }
            let Some(logical_index) = self
                .time_points
                .iter()
                .position(|time| time.unix_seconds() == marker.options.time.unix_seconds())
            else {
                continue;
            };
            result.push(PriceMarkerDescriptor {
                id: marker.id,
                series_id: marker.series_id,
                pane_id: *pane_id,
                price_scale_id: series.options.price_scale_id.clone(),
                logical_index: logical_index as f64,
                options: marker.options.clone(),
            });
        }
        result
    }

    fn validate_marker_target(
        &self,
        series_id: SeriesId,
        options: &PriceMarkerOptions,
    ) -> Result<(), ChartError> {
        if !options.is_valid() {
            return Err(ChartError::InvalidPriceMarkerOptions);
        }
        let series = self
            .series
            .get(&series_id)
            .ok_or(ChartError::UnknownSeries)?;
        let timestamp = options
            .time
            .unix_seconds()
            .ok_or(ChartError::InvalidPriceMarkerOptions)?;
        if !series
            .data
            .iter()
            .any(|point| point.time().unix_seconds() == Some(timestamp))
        {
            return Err(ChartError::InvalidPriceMarkerOptions);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ChartOptions, LineData, SeriesData, SeriesKind};

    fn point(day: i64, value: f64) -> SeriesData {
        SeriesData::Line(LineData {
            time: Time::UtcTimestamp(day * 86_400),
            value,
        })
    }

    fn options(day: i64, price: f64) -> PriceMarkerOptions {
        PriceMarkerOptions {
            time: Time::UtcTimestamp(day * 86_400),
            price,
            shape: MarkerShape::Diamond,
            color: Color::rgb(10, 20, 30),
            size: 8.0,
        }
    }

    #[test]
    fn markers_follow_series_time_union_and_support_atomic_lifecycle() {
        let mut chart = Chart::new(ChartOptions::default());
        let series = chart.add_series(SeriesKind::Line);
        chart
            .set_data(series, vec![point(1, 10.0), point(3, 30.0)])
            .unwrap();
        let other = chart.add_series(SeriesKind::Line);
        chart.set_data(other, vec![point(2, 20.0)]).unwrap();

        let id = chart.create_price_marker(series, options(3, 31.0)).unwrap();
        let descriptor = &chart.price_markers()[0];
        assert_eq!(descriptor.id, id);
        assert_eq!(descriptor.series_id, series);
        assert_eq!(descriptor.logical_index, 2.0);

        let previous = chart
            .apply_price_marker_options(id, options(1, 11.0))
            .unwrap();
        assert_eq!(previous.price, 31.0);
        assert_eq!(chart.price_markers()[0].logical_index, 0.0);
        assert_eq!(chart.price_markers()[0].options.price, 11.0);

        assert_eq!(chart.remove_price_marker(id).unwrap().id(), id);
        assert!(chart.price_markers().is_empty());
        assert_eq!(
            chart.remove_price_marker(id),
            Err(ChartError::UnknownPriceMarker)
        );
    }

    #[test]
    fn marker_validation_and_identifier_exhaustion_do_not_mutate_chart() {
        let mut chart = Chart::new(ChartOptions::default());
        let series = chart.add_series(SeriesKind::Line);
        chart.set_data(series, vec![point(1, 10.0)]).unwrap();

        assert_eq!(
            chart.create_price_marker(series, options(2, 10.0)),
            Err(ChartError::InvalidPriceMarkerOptions)
        );
        let mut invalid = options(1, 10.0);
        invalid.size = f64::INFINITY;
        assert_eq!(
            chart.create_price_marker(series, invalid),
            Err(ChartError::InvalidPriceMarkerOptions)
        );
        assert!(chart.price_markers.is_empty());

        chart.next_price_marker_id = u64::MAX;
        assert_eq!(
            chart.create_price_marker(series, options(1, 10.0)),
            Err(ChartError::PriceMarkerIdExhausted)
        );
        assert!(chart.price_markers.is_empty());
    }

    #[test]
    fn removing_a_series_removes_its_markers() {
        let mut chart = Chart::new(ChartOptions::default());
        let series = chart.add_series(SeriesKind::Line);
        chart.set_data(series, vec![point(1, 10.0)]).unwrap();
        chart.create_price_marker(series, options(1, 10.0)).unwrap();

        chart.remove_series(series).unwrap();
        assert!(chart.price_markers().is_empty());
    }
}
