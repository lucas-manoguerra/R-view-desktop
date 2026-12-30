//! CPUI canvas adapter for the chart view.
//!
//! This module owns drawing and pointer/keyboard gesture translation. The
//! reusable chart engine remains independent of CPUI.

use cpui::{Key, Ui};
use rust_decimal::prelude::ToPrimitive;
use rview_charts::{
    ChartLayout, LayoutOptions, LogicalRange, PaneOptions, PriceFormat, PriceFormatKind,
    PriceRange, PriceScale, PriceScaleOptions, SeriesData, SeriesKind, SeriesOptions, TimeScale,
};

use crate::chart_view::interactions::{
    logical_pan_delta, pane_at_position, pane_local_y, transform_price_range, wheel_zoom_factor,
};
use crate::chart_view::overlays::{
    place_price_label_y, price_tick_label_y, resolved_price_line_style,
};
use crate::chart_view::painting::{baseline_commands, draw_chart_command, draw_dashed_line};
use crate::chart_view::price_axis::{
    axis_slot_contains_x, axis_tick_target, axis_width_for_label, crosshair_price_label,
    is_price_axis_hit, price_axis_slot_x, visible_axis_counts,
};
use crate::chart_view::time_axis::crosshair_x;
use crate::chart_view::{ChartViewState, clamp_chart_range, initial_chart_range, to_chart_data};
use r_view_desktop::market_data::Candle;

fn builtin_price_line_visible(series: Option<&rview_charts::ChartSeries>) -> bool {
    series.is_none_or(|series| series.options().visible && series.options().price_line_visible)
}

fn is_intraday_timeframe(timeframe: &str) -> bool {
    matches!(
        timeframe,
        "1m" | "3m" | "5m" | "15m" | "30m" | "1h" | "2h" | "4h" | "6h" | "8h" | "12h"
    )
}

fn sync_engine_chart(
    state: &mut ChartViewState,
    candles: &[rview_charts::CandlestickData],
    kind: SeriesKind,
) {
    if candles.is_empty() {
        state.engine_chart = rview_charts::Chart::new(rview_charts::ChartOptions::default());
        state.engine_volume_series_id = None;
        state.engine_volume_pane_id = None;
        state.engine_series_id = None;
        state.engine_kind = Some(kind);
        state.engine_data_len = 0;
        state.engine_volume_data_len = 0;
        state.engine_first_time = None;
        return;
    }

    let first_time = candles[0].time.clone();
    let rebuild = state.engine_series_id.is_none()
        || state.engine_kind != Some(kind)
        || candles.len() < state.engine_data_len
        || state.engine_first_time.as_ref() != Some(&first_time);

    if rebuild {
        state.engine_chart = rview_charts::Chart::new(rview_charts::ChartOptions::default());
        state.engine_volume_series_id = None;
        state.engine_volume_pane_id = None;
        state.engine_volume_data_len = 0;
        let id = state.engine_chart.add_series(kind);
        let data = engine_data(candles, kind);
        if state.engine_chart.set_data(id, data).is_ok() {
            state.engine_series_id = Some(id);
            state.engine_kind = Some(kind);
            state.engine_data_len = candles.len();
            state.engine_first_time = Some(first_time);
        } else {
            state.engine_series_id = None;
            state.engine_data_len = 0;
            state.engine_volume_data_len = 0;
            state.engine_first_time = None;
        }
        return;
    }

    let Some(id) = state.engine_series_id else {
        return;
    };
    let incoming = engine_data(candles, kind);
    if state
        .engine_chart
        .series(id)
        .is_some_and(|series| series.data() == incoming)
    {
        return;
    }
    let start = state.engine_data_len.saturating_sub(1);
    let historical_data_changed = state.engine_chart.series(id).is_some_and(|series| {
        series.data().len() < start || series.data()[..start] != incoming[..start]
    });
    if historical_data_changed {
        if state.engine_chart.set_data(id, incoming).is_ok() {
            state.engine_data_len = candles.len();
            state.engine_kind = Some(kind);
        } else {
            state.engine_series_id = None;
            state.engine_data_len = 0;
        }
        return;
    }

    // Re-submit the previous tail point so an in-progress candle replaces
    // its previous value; any newly closed candles then append in order.
    for data in incoming.into_iter().skip(start) {
        if state.engine_chart.update(id, data).is_err() {
            // A discontinuous provider history is safer to rebuild atomically.
            state.engine_chart = rview_charts::Chart::new(rview_charts::ChartOptions::default());
            state.engine_volume_series_id = None;
            state.engine_volume_pane_id = None;
            state.engine_volume_data_len = 0;
            let replacement = state.engine_chart.add_series(kind);
            if state
                .engine_chart
                .set_data(replacement, engine_data(candles, kind))
                .is_ok()
            {
                state.engine_series_id = Some(replacement);
                state.engine_data_len = candles.len();
                state.engine_first_time = Some(first_time);
            } else {
                state.engine_series_id = None;
                state.engine_data_len = 0;
                state.engine_first_time = None;
            }
            return;
        }
    }
    state.engine_data_len = candles.len();
    state.engine_kind = Some(kind);
}

fn sync_engine_volume(state: &mut ChartViewState, candles: &[Candle]) {
    if candles.is_empty() || state.engine_series_id.is_none() {
        state.engine_volume_series_id = None;
        state.engine_volume_pane_id = None;
        state.engine_volume_data_len = 0;
        return;
    }

    let data = volume_data(candles);
    let needs_create =
        state.engine_volume_series_id.is_none() || state.engine_volume_pane_id.is_none();
    if needs_create {
        let Ok(pane_id) = state.engine_chart.create_pane(PaneOptions {
            stretch_factor: 0.28,
            visible: true,
        }) else {
            return;
        };
        let Ok(series_id) = state
            .engine_chart
            .add_series_to_pane(SeriesKind::Histogram, pane_id)
        else {
            return;
        };
        if state
            .engine_chart
            .apply_series_options(
                series_id,
                SeriesOptions {
                    visible: true,
                    price_scale_id: String::from("volume"),
                    ..SeriesOptions::default()
                },
            )
            .is_err()
        {
            return;
        }
        if state
            .engine_chart
            .apply_price_scale_options(
                pane_id,
                "volume",
                PriceScaleOptions {
                    price_format: PriceFormat {
                        kind: PriceFormatKind::Volume,
                        ..PriceFormat::default()
                    },
                    ..PriceScaleOptions::default()
                },
            )
            .is_err()
        {
            return;
        }
        if state.engine_chart.set_data(series_id, data.clone()).is_ok() {
            state.engine_volume_series_id = Some(series_id);
            state.engine_volume_pane_id = Some(pane_id);
            state.engine_volume_data_len = data.len();
        }
        return;
    }

    let Some(series_id) = state.engine_volume_series_id else {
        return;
    };
    if state
        .engine_chart
        .series(series_id)
        .is_some_and(|series| series.data() == data)
    {
        return;
    }

    // Price and volume series keep independent cursors because they have
    // separate source mappings. Rebuild if volume history shrank or an older
    // point changed; otherwise replace the live tail and append new points.
    if data.len() < state.engine_volume_data_len {
        if state.engine_chart.set_data(series_id, data.clone()).is_ok() {
            state.engine_volume_data_len = data.len();
        }
        return;
    }

    let start = state
        .engine_volume_data_len
        .saturating_sub(1)
        .min(data.len());
    let historical_data_changed = state.engine_chart.series(series_id).is_some_and(|series| {
        series.data().len() < start || series.data()[..start] != data[..start]
    });
    if historical_data_changed {
        if state.engine_chart.set_data(series_id, data.clone()).is_ok() {
            state.engine_volume_data_len = data.len();
        } else {
            state.engine_volume_series_id = None;
            state.engine_volume_pane_id = None;
            state.engine_volume_data_len = 0;
        }
        return;
    }

    for point in data[start..].iter().cloned() {
        if state.engine_chart.update(series_id, point).is_err() {
            if state.engine_chart.set_data(series_id, data.clone()).is_ok() {
                state.engine_volume_data_len = data.len();
            } else {
                state.engine_volume_series_id = None;
                state.engine_volume_pane_id = None;
                state.engine_volume_data_len = 0;
            }
            return;
        }
    }
    state.engine_volume_data_len = data.len();
}

fn resized_pane_heights(
    upper_height: f64,
    lower_height: f64,
    delta: f64,
    minimum_height: f64,
) -> Option<(f64, f64)> {
    if !upper_height.is_finite()
        || !lower_height.is_finite()
        || !delta.is_finite()
        || !minimum_height.is_finite()
        || upper_height <= 0.0
        || lower_height <= 0.0
        || minimum_height <= 0.0
    {
        return None;
    }
    let total = upper_height + lower_height;
    if !total.is_finite() || total < minimum_height * 2.0 {
        return None;
    }
    let upper = (upper_height + delta).clamp(minimum_height, total - minimum_height);
    Some((upper, total - upper))
}

fn configured_scale_with_manual_range(
    chart: &rview_charts::Chart,
    manual_ranges: &std::collections::BTreeMap<(rview_charts::PaneId, String), PriceRange>,
    pane_id: rview_charts::PaneId,
    scale_id: &str,
    height: f64,
    logical_range: LogicalRange,
) -> Option<PriceScale> {
    let options = chart.price_scale_options(pane_id, scale_id)?;
    if !options.visible {
        return None;
    }
    let range = manual_ranges
        .get(&(pane_id, scale_id.to_owned()))
        .copied()
        .or_else(|| {
            if options.auto_scale {
                chart.autoscale_price_range_in_range(pane_id, scale_id, logical_range)
            } else {
                options.visible_range
            }
        })?;
    chart.price_scale_with_range(pane_id, scale_id, height, range, logical_range)
}

fn price_marker_commands(
    marker: &rview_charts::PriceMarkerDescriptor,
    time_scale: TimeScale,
    price_scale: PriceScale,
) -> Vec<rview_charts::DrawCommand> {
    rview_charts::render_markers(
        &[rview_charts::SeriesMarker {
            logical_index: marker.logical_index,
            price: marker.options.price,
            shape: marker.options.shape,
            color: marker.options.color,
            size: marker.options.size,
        }],
        time_scale,
        price_scale,
    )
}

fn volume_price_range(values: &[f64]) -> Option<PriceRange> {
    let max = values
        .iter()
        .copied()
        .filter(|value| value.is_finite() && *value >= 0.0)
        .fold(0.0_f64, f64::max);
    (max > 0.0)
        .then(|| PriceRange::new(0.0, max * 1.05))
        .flatten()
}

fn volume_data(candles: &[Candle]) -> Vec<SeriesData> {
    candles
        .iter()
        .filter_map(|candle| {
            Some(SeriesData::Histogram(rview_charts::HistogramData {
                time: rview_charts::Time::UtcTimestamp(candle.open_time_ms / 1_000),
                value: candle.volume.to_f64()?,
                color: None,
            }))
        })
        .collect()
}

fn engine_data(candles: &[rview_charts::CandlestickData], kind: SeriesKind) -> Vec<SeriesData> {
    candles
        .iter()
        .map(|candle| match kind {
            SeriesKind::Line => SeriesData::Line(rview_charts::LineData {
                time: candle.time.clone(),
                value: candle.close,
            }),
            SeriesKind::Area => SeriesData::Area(rview_charts::LineData {
                time: candle.time.clone(),
                value: candle.close,
            }),
            SeriesKind::Bar => SeriesData::Bar(rview_charts::BarData {
                time: candle.time.clone(),
                open: candle.open,
                high: candle.high,
                low: candle.low,
                close: candle.close,
            }),
            SeriesKind::Candlestick => SeriesData::Candlestick(candle.clone()),
            SeriesKind::Histogram => SeriesData::Histogram(rview_charts::HistogramData {
                time: candle.time.clone(),
                value: candle.close,
                color: None,
            }),
        })
        .collect()
}

pub(crate) fn show(
    ui: &mut Ui<'_>,
    market_candles: &[Candle],
    chart_type: &str,
    timeframe: &str,
    state: &mut ChartViewState,
) {
    let candles = to_chart_data(market_candles);
    let chart_candles = if chart_type == "Heikin Ashi" {
        rview_charts::to_heikin_ashi(&candles).unwrap_or_else(|_| candles.clone())
    } else {
        candles.clone()
    };
    // Keep the provider-neutral model in ChartViewState. Only the changed
    // tail is applied on subsequent frames (including the still-open candle).
    let engine_kind = match chart_type {
        "Line" => SeriesKind::Line,
        "Area" => SeriesKind::Area,
        "Bar" => SeriesKind::Bar,
        "Histogram" => SeriesKind::Histogram,
        _ => SeriesKind::Candlestick,
    };
    sync_engine_chart(state, &chart_candles, engine_kind);
    sync_engine_volume(state, market_candles);
    let engine_series_id = state.engine_series_id;
    let pixel_ratio = f64::from(ui.scale_factor());
    let pointer = ui.pointer();
    let scroll_delta = ui.input().scroll;
    let pointer_down = ui.input().down;
    let middle_down = ui.input().middle_down;
    let pointer_released = ui.input().released || ui.input().middle_released;
    let horizontal_scroll = ui.input().scroll_x;
    let previous_pointer = state.last_pointer;
    let mut updated_range = state.visible_range;
    let mut updated_price_range = state.price_range;
    let mut updated_volume_price_range = state.volume_price_range;
    let mut manual_price_ranges = state.manual_price_ranges.clone();
    let measured_volume_values: Vec<f64> = market_candles
        .iter()
        .map(|candle| candle.volume.to_f64().unwrap_or(f64::NAN))
        .collect();
    let mut measured_axis_width = 64.0_f64;
    let chart_response = ui
        .canvas(cpui::Sizing::FILL, cpui::Sizing::FILL)
        .track_pointer()
        .keys(&[
            Key::Left,
            Key::Right,
            Key::Up,
            Key::Down,
            Key::Home,
            Key::End,
            Key::PageUp,
            Key::PageDown,
            Key::Escape,
            Key::Backspace,
        ])
        .paint(|painter| {
            let (width, height) = painter.size();
            if width <= 80.0 || height <= 60.0 || candles.is_empty() {
                return;
            }
            // Measure the labels actually generated by each visible scale.
            // The widest label determines a shared slot width, preserving
            // aligned plot bounds across panes with different scale contents.
            let (left_axis_count, right_axis_count) = visible_axis_counts(&state.engine_chart);
            // Pane height is independent of horizontal axis-gutter width.
            // Build a provisional layout with the minimum slot width so tick
            // measurement uses the engine's actual stretch factors, hidden-pane
            // filtering and separator reservations.
            let provisional_layout = ChartLayout::new(
                width as f64,
                height as f64,
                LayoutOptions {
                    left_price_axis_width: left_axis_count as f64 * 48.0,
                    right_price_axis_width: right_axis_count as f64 * 48.0,
                    ..LayoutOptions::default()
                },
            );
            let Some(provisional_layout) = provisional_layout else {
                return;
            };
            let Some(provisional_panes) = state
                .engine_chart
                .pane_layouts(provisional_layout.plot, 6.0)
            else {
                return;
            };
            let estimated_plot_width =
                (width as f64 - (left_axis_count + right_axis_count) as f64 * 64.0).max(1.0);
            let measure_range = updated_range
                .unwrap_or_else(|| initial_chart_range(estimated_plot_width, candles.len()));
            let mut widest_label = 0.0_f32;
            let measure_first =
                (measure_range.from.floor().max(0.0) as usize).min(candles.len() - 1);
            let measure_last = (measure_range.to.ceil().max(0.0) as usize)
                .min(candles.len() - 1)
                .max(measure_first);
            let measure_volume_range =
                volume_price_range(&measured_volume_values[measure_first..=measure_last]);
            let volume_range = updated_volume_price_range.or(measure_volume_range);
            for pane_layout in &provisional_panes {
                let pane_id = pane_layout.pane_id;
                let pane_height = pane_layout.bounds.height;
                for scale_id in state.engine_chart.price_scale_ids_in_pane(pane_id) {
                    let range =
                        if Some(pane_id) == state.engine_volume_pane_id && scale_id == "volume" {
                            volume_range
                        } else {
                            let options = state
                                .engine_chart
                                .price_scale_options(pane_id, &scale_id)
                                .unwrap_or_default();
                            manual_price_ranges
                                .get(&(pane_id, scale_id.clone()))
                                .copied()
                                .or_else(|| {
                                    if options.auto_scale {
                                        state.engine_chart.autoscale_price_range_in_range(
                                            pane_id,
                                            &scale_id,
                                            measure_range,
                                        )
                                    } else {
                                        options.visible_range
                                    }
                                })
                        };
                    let Some(range) = range else {
                        continue;
                    };
                    let options = state
                        .engine_chart
                        .price_scale_options(pane_id, &scale_id)
                        .unwrap_or_default();
                    let Some(scale) = state.engine_chart.price_scale_with_range(
                        pane_id,
                        &scale_id,
                        pane_height,
                        range,
                        measure_range,
                    ) else {
                        continue;
                    };
                    let price_format =
                        if Some(pane_id) == state.engine_volume_pane_id && scale_id == "volume" {
                            PriceFormat {
                                kind: PriceFormatKind::Volume,
                                ..PriceFormat::default()
                            }
                        } else {
                            state.engine_chart.resolved_price_format(
                                pane_id,
                                &scale_id,
                                options.price_format,
                            )
                        };
                    let target_ticks = axis_tick_target(pane_height);
                    for tick in scale.ticks_with_format(target_ticks, price_format) {
                        widest_label =
                            widest_label.max(painter.measure(cpui::Font::ui(10.0), &tick.label));
                    }
                    for label in state
                        .engine_chart
                        .last_value_labels_in_range(measure_range)
                        .into_iter()
                        .filter(|label| {
                            label.pane_id == pane_id && label.price_scale_id == scale_id
                        })
                    {
                        widest_label =
                            widest_label.max(painter.measure(cpui::Font::ui(10.0), &label.text));
                    }
                }
            }
            let axis_width = axis_width_for_label(widest_label);
            measured_axis_width = axis_width;
            let Some(layout) = ChartLayout::new(
                width as f64,
                height as f64,
                LayoutOptions {
                    left_price_axis_width: axis_width * left_axis_count as f64,
                    right_price_axis_width: axis_width * right_axis_count as f64,
                    ..LayoutOptions::default()
                },
            ) else {
                return;
            };
            let canvas_rect = painter.response().rect();
            let local_pointer = pointer.map(|(x, y)| rview_charts::Point {
                x: (x - canvas_rect.x) as f64,
                y: (y - canvas_rect.y) as f64,
            });
            let mut pane_layouts = state
                .engine_chart
                .pane_layouts(layout.plot, 6.0)
                .unwrap_or_default();
            if pane_layouts.len() >= 2 {
                let separator_pair = pane_layouts.windows(2).find(|pair| {
                    let separator_top = pair[0].bounds.bottom();
                    let separator_bottom = pair[1].bounds.y;
                    local_pointer.is_some_and(|position| {
                        position.x >= layout.plot.x
                            && position.x <= layout.plot.right()
                            && position.y >= separator_top - 3.0
                            && position.y <= separator_bottom + 3.0
                    })
                });
                // Capture the separator only on the initial press. A held
                // pointer must not switch ownership from an existing gesture.
                if pointer_down && previous_pointer.is_none() && separator_pair.is_some() {
                    state.pane_resize_active = true;
                }
                if state.pane_resize_active && pointer_released {
                    state.pane_resize_active = false;
                } else if state.pane_resize_active
                    && pointer_down
                    && let Some((_, previous_y)) = previous_pointer
                    && let Some(position) = local_pointer
                {
                    // While dragging, keep targeting the nearest separator so
                    // the gesture remains active even when the pointer leaves
                    // the narrow hit area.
                    let pair = pane_layouts.windows(2).min_by(|left, right| {
                        let left_gap =
                            (position.y - (left[0].bounds.bottom() + left[1].bounds.y) * 0.5).abs();
                        let right_gap = (position.y
                            - (right[0].bounds.bottom() + right[1].bounds.y) * 0.5)
                            .abs();
                        left_gap.total_cmp(&right_gap)
                    });
                    if let Some(pair) = pair {
                        let upper = pair[0];
                        let lower = pair[1];
                        let delta = pointer.map_or(0.0, |(_, y)| y - previous_y) as f64;
                        let total_height = upper.bounds.height + lower.bounds.height;
                        let min_height = 60.0_f64.min(total_height / 2.0);
                        if let Some((upper_height, lower_height)) = resized_pane_heights(
                            upper.bounds.height,
                            lower.bounds.height,
                            delta,
                            min_height,
                        ) {
                            for (pane_id, stretch_factor) in
                                [(upper.pane_id, upper_height), (lower.pane_id, lower_height)]
                            {
                                if let Some(pane) = state.engine_chart.pane(pane_id) {
                                    let _ = state.engine_chart.apply_pane_options(
                                        pane_id,
                                        PaneOptions {
                                            stretch_factor,
                                            visible: pane.options().visible,
                                        },
                                    );
                                }
                            }
                            pane_layouts = state
                                .engine_chart
                                .pane_layouts(layout.plot, 6.0)
                                .unwrap_or(pane_layouts);
                        }
                    }
                }
            }
            let scale_gestures_enabled = !state.pane_resize_active && !state.dragging_price_line;
            let main_plot = pane_layouts.first().map_or(layout.plot, |pane| pane.bounds);
            let volume_plot = pane_layouts.get(1).map(|pane| pane.bounds);

            let volume_series_id = state.engine_volume_series_id;
            let mut time_range = updated_range
                .unwrap_or_else(|| initial_chart_range(layout.plot.width, candles.len()));
            time_range = clamp_chart_range(time_range, layout.plot.width, candles.len());
            if scale_gestures_enabled
                && let Some(position) = local_pointer.filter(|point| layout.plot.contains(*point))
                && scroll_delta.abs() > f32::EPSILON
                && let Some(factor) = wheel_zoom_factor(scroll_delta)
                && let Some(zoomed) = time_range.zoomed(
                    factor,
                    ((position.x - layout.plot.x) / layout.plot.width).clamp(0.0, 1.0),
                )
            {
                time_range = clamp_chart_range(zoomed, layout.plot.width, candles.len());
            }
            if scale_gestures_enabled
                && (pointer_down || middle_down)
                && local_pointer.is_some_and(|position| layout.plot.contains(position))
                && let Some((previous_x, _)) = previous_pointer
            {
                let delta_x = pointer.map_or(0.0, |(x, _)| x - previous_x);
                if let Some(shifted) =
                    logical_pan_delta(f64::from(delta_x), layout.plot.width, time_range.length())
                        .and_then(|delta| time_range.shifted(-delta))
                {
                    time_range = clamp_chart_range(shifted, layout.plot.width, candles.len());
                }
            }
            if scale_gestures_enabled
                && horizontal_scroll.abs() > f32::EPSILON
                && local_pointer.is_some_and(|position| layout.plot.contains(position))
                && let Some(delta) = logical_pan_delta(
                    f64::from(horizontal_scroll),
                    layout.plot.width,
                    time_range.length(),
                )
                && let Some(shifted) = time_range.shifted(delta)
            {
                time_range = clamp_chart_range(shifted, layout.plot.width, candles.len());
            }
            updated_range = Some(time_range);
            let Some(time_scale) = TimeScale::new(time_range, layout.plot.width) else {
                return;
            };
            let first_visible = (time_range.from.floor().max(0.0) as usize).min(candles.len() - 1);
            let last_visible = (time_range.to.ceil().max(0.0) as usize)
                .min(candles.len() - 1)
                .max(first_visible);
            let scale_candles = if chart_type == "Heikin Ashi" {
                &chart_candles
            } else {
                &candles
            };
            let scale_visible = &scale_candles[first_visible..=last_visible];
            let min_price = scale_visible
                .iter()
                .map(|candle| candle.low)
                .fold(f64::INFINITY, f64::min);
            let max_price = scale_visible
                .iter()
                .map(|candle| candle.high)
                .fold(f64::NEG_INFINITY, f64::max);
            let span = (max_price - min_price)
                .max(max_price.abs() * 0.001)
                .max(1e-8);
            let (scale_min, scale_max) = if chart_type == "Histogram" {
                (min_price.min(0.0), max_price.max(0.0))
            } else {
                (min_price - span * 0.08, max_price + span * 0.08)
            };
            let main_scale_id = engine_series_id
                .and_then(|id| state.engine_chart.series(id))
                .map_or_else(
                    || String::from("right"),
                    |series| series.options().price_scale_id.clone(),
                );
            let main_pane_id = pane_layouts
                .first()
                .map_or_else(|| state.engine_chart.pane_ids()[0], |pane| pane.pane_id);
            let auto_price_range = state
                .engine_chart
                .autoscale_price_range_in_range(main_pane_id, &main_scale_id, time_range)
                .or_else(|| PriceRange::new(scale_min, scale_max));
            let Some(auto_price_range) = auto_price_range else {
                return;
            };
            let mut price_range = updated_price_range.unwrap_or(auto_price_range);
            if let Some(position) = local_pointer {
                let over_price_axis = price_axis_slot_x(
                    &state.engine_chart,
                    main_pane_id,
                    &main_scale_id,
                    &layout,
                    axis_width,
                )
                .is_some_and(|axis_x| {
                    axis_slot_contains_x(position.x, axis_x, axis_width)
                        && position.y >= main_plot.y
                        && position.y <= main_plot.bottom()
                });
                if scale_gestures_enabled && over_price_axis {
                    let pan_delta_y = (pointer_down || middle_down)
                        .then(|| {
                            previous_pointer
                                .zip(pointer)
                                .map(|((_, previous_y), (_, y))| f64::from(y - previous_y))
                        })
                        .flatten();
                    if let Some(transformed) = transform_price_range(
                        price_range,
                        scroll_delta,
                        Some(position.y),
                        pan_delta_y,
                        main_plot.y,
                        main_plot.height,
                    ) {
                        price_range = transformed;
                        updated_price_range = Some(transformed);
                    }
                }
            }
            let mut main_scale_options = state
                .engine_chart
                .price_scale_options(main_pane_id, &main_scale_id)
                .unwrap_or_default();
            if !main_scale_options.auto_scale
                && updated_price_range.is_none()
                && let Some(manual_range) = main_scale_options.visible_range
            {
                price_range = manual_range;
                updated_price_range = Some(manual_range);
            }
            if let Some(manual_range) = updated_price_range {
                main_scale_options.auto_scale = false;
                main_scale_options.visible_range = Some(manual_range);
                let _ = state.engine_chart.apply_price_scale_options(
                    main_pane_id,
                    &main_scale_id,
                    main_scale_options,
                );
            }
            let Some(price_scale) = state.engine_chart.price_scale_with_range(
                main_pane_id,
                &main_scale_id,
                main_plot.height,
                price_range,
                time_range,
            ) else {
                return;
            };

            let volume_values: Vec<f64> = market_candles
                .iter()
                .map(|candle| candle.volume.to_f64().unwrap_or(f64::NAN))
                .collect();
            let visible_volume_values = &volume_values[first_visible..=last_visible];
            if let Some(volume_plot) = volume_plot
                && let Some(auto_range) = volume_price_range(visible_volume_values)
            {
                let range = updated_volume_price_range.unwrap_or(auto_range);
                if let Some(position) = local_pointer {
                    let over_volume_axis = state.engine_volume_pane_id.is_some_and(|pane_id| {
                        price_axis_slot_x(
                            &state.engine_chart,
                            pane_id,
                            "volume",
                            &layout,
                            axis_width,
                        )
                        .is_some_and(|axis_x| {
                            axis_slot_contains_x(position.x, axis_x, axis_width)
                                && position.y >= volume_plot.y
                                && position.y <= volume_plot.bottom()
                        })
                    });
                    if scale_gestures_enabled && over_volume_axis {
                        let pan_delta_y = if pointer_down || middle_down {
                            previous_pointer
                                .zip(pointer)
                                .map(|((_, previous_y), (_, y))| f64::from(y - previous_y))
                        } else {
                            None
                        };
                        if let Some(transformed) = transform_price_range(
                            range,
                            scroll_delta,
                            Some(position.y),
                            pan_delta_y,
                            volume_plot.y,
                            volume_plot.height,
                        ) {
                            updated_volume_price_range = Some(transformed);
                        }
                    }
                }
            }
            if let (Some(pane_id), Some(manual_range)) =
                (state.engine_volume_pane_id, updated_volume_price_range)
            {
                let options = state
                    .engine_chart
                    .price_scale_options(pane_id, "volume")
                    .unwrap_or_default();
                let _ = state.engine_chart.apply_price_scale_options(
                    pane_id,
                    "volume",
                    rview_charts::PriceScaleOptions {
                        auto_scale: false,
                        visible_range: Some(manual_range),
                        ..options
                    },
                );
            }

            // Every additional named scale owns an independent manual range.
            // Main and volume axes keep their existing dedicated state fields.
            for pane_layout in &pane_layouts {
                for scale_id in state
                    .engine_chart
                    .price_scale_ids_in_pane(pane_layout.pane_id)
                {
                    let Some(axis_x) = price_axis_slot_x(
                        &state.engine_chart,
                        pane_layout.pane_id,
                        &scale_id,
                        &layout,
                        axis_width,
                    ) else {
                        continue;
                    };
                    if pane_layout.pane_id == main_pane_id && scale_id == main_scale_id.as_str() {
                        continue;
                    }
                    if Some(pane_layout.pane_id) == state.engine_volume_pane_id
                        && scale_id == "volume"
                    {
                        continue;
                    }
                    let Some(position) = local_pointer.filter(|position| {
                        axis_slot_contains_x(position.x, axis_x, axis_width)
                            && position.y >= pane_layout.bounds.y
                            && position.y <= pane_layout.bounds.bottom()
                    }) else {
                        continue;
                    };
                    let Some(scale) = configured_scale_with_manual_range(
                        &state.engine_chart,
                        &manual_price_ranges,
                        pane_layout.pane_id,
                        &scale_id,
                        pane_layout.bounds.height,
                        time_range,
                    ) else {
                        continue;
                    };
                    let range = scale.visible_range();
                    let pan_delta_y = if scale_gestures_enabled && (pointer_down || middle_down) {
                        previous_pointer
                            .zip(pointer)
                            .map(|((_, previous_y), (_, y))| f64::from(y - previous_y))
                    } else {
                        None
                    };
                    let transformed = scale_gestures_enabled
                        .then(|| {
                            transform_price_range(
                                range,
                                scroll_delta,
                                Some(position.y),
                                pan_delta_y,
                                pane_layout.bounds.y,
                                pane_layout.bounds.height,
                            )
                        })
                        .flatten();
                    if let Some(range) = transformed {
                        manual_price_ranges.insert((pane_layout.pane_id, scale_id.clone()), range);
                        let options = state
                            .engine_chart
                            .price_scale_options(pane_layout.pane_id, &scale_id)
                            .unwrap_or_default();
                        let _ = state.engine_chart.apply_price_scale_options(
                            pane_layout.pane_id,
                            &scale_id,
                            rview_charts::PriceScaleOptions {
                                auto_scale: false,
                                visible_range: Some(range),
                                ..options
                            },
                        );
                    }
                }
            }

            // Capture and drag explicit price lines using engine hit-testing and
            // scale transforms. CPUI contributes only pointer coordinates.
            if state.selected_price_line.is_none() {
                state.hovered_price_line = None;
            }
            if pointer_released {
                state.dragging_price_line = false;
            }
            if pointer_down && !state.dragging_price_line {
                state.selected_price_line = None;
            }
            if scale_gestures_enabled
                && state.selected_price_line.is_none()
                && let Some(pointer) = local_pointer
            {
                'hit_test: for pane_layout in &pane_layouts {
                    if !pane_layout.bounds.contains(pointer) {
                        continue;
                    }
                    for scale_id in state
                        .engine_chart
                        .price_scale_ids_in_pane(pane_layout.pane_id)
                    {
                        let Some(scale) = configured_scale_with_manual_range(
                            &state.engine_chart,
                            &manual_price_ranges,
                            pane_layout.pane_id,
                            &scale_id,
                            pane_layout.bounds.height,
                            time_range,
                        ) else {
                            continue;
                        };
                        if let Some(local_y) =
                            pane_local_y(pointer.y, pane_layout.bounds.y, pane_layout.bounds.height)
                            && let Some(id) = state.engine_chart.hit_test_price_line(
                                pane_layout.pane_id,
                                &scale_id,
                                local_y,
                                scale,
                                7.0,
                            )
                        {
                            state.hovered_price_line = Some(id);
                            if pointer_down {
                                state.selected_price_line = Some(id);
                                state.dragging_price_line = true;
                            }
                            break 'hit_test;
                        }
                    }
                }
            }
            if !state.pane_resize_active
                && pointer_down
                && state.dragging_price_line
                && let (Some(id), Some(pointer), Some(_previous)) =
                    (state.selected_price_line, local_pointer, previous_pointer)
                && let Some(line) = state
                    .engine_chart
                    .price_lines_in_range(time_range)
                    .into_iter()
                    .find(|line| line.id == id)
                && let Some(pane_layout) = pane_layouts
                    .iter()
                    .find(|pane| pane.pane_id == line.pane_id)
                && pane_layout.bounds.contains(pointer)
                && let Some(local_y) =
                    pane_local_y(pointer.y, pane_layout.bounds.y, pane_layout.bounds.height)
                && let Some(scale) = configured_scale_with_manual_range(
                    &state.engine_chart,
                    &manual_price_ranges,
                    line.pane_id,
                    &line.price_scale_id,
                    pane_layout.bounds.height,
                    time_range,
                )
                && let Some(price) = scale.coordinate_to_price(local_y)
            {
                let _ = state.engine_chart.move_price_line(id, price);
            }

            painter.rect(
                cpui::Rect::new(0.0, 0.0, width, height),
                cpui::Color::hex(0x101418),
            );
            for pair in pane_layouts.windows(2) {
                let upper = pair[0].bounds;
                let lower = pair[1].bounds;
                let separator_top = upper.bottom() as f32;
                let separator_height = (lower.y - upper.bottom()).max(0.0) as f32;
                let hovered = local_pointer.is_some_and(|position| {
                    position.x >= layout.plot.x
                        && position.x <= layout.plot.right()
                        && position.y >= upper.bottom() - 3.0
                        && position.y <= lower.y + 3.0
                });
                painter.rect(
                    cpui::Rect::new(
                        layout.plot.x as f32,
                        separator_top,
                        layout.plot.width as f32,
                        separator_height.max(2.0),
                    ),
                    cpui::Color::hex(if hovered || state.pane_resize_active {
                        0x526579
                    } else {
                        0x303943
                    }),
                );
            }
            let grid = cpui::Color::hex(0x252B32);
            for step in 0..=5 {
                let y = (main_plot.y + main_plot.height * step as f64 / 5.0) as f32;
                painter.line(
                    (layout.plot.x as f32, y),
                    (layout.plot.right() as f32, y),
                    1.0,
                    grid,
                );
            }
            for step in 0..=8 {
                let x = (layout.plot.x + layout.plot.width * step as f64 / 8.0) as f32;
                painter.line(
                    (x, main_plot.y as f32),
                    (x, main_plot.bottom() as f32),
                    1.0,
                    grid,
                );
            }
            let base_lines = state.engine_chart.base_lines_in_range(time_range);
            let logical_indices =
                engine_series_id.and_then(|id| state.engine_chart.logical_indices_for_series(id));
            let mut draw_commands = engine_series_id
                .and_then(|id| state.engine_chart.series(id))
                .zip(logical_indices.as_deref())
                .map_or_else(Vec::new, |(series, indices)| {
                    rview_charts::render_series_with_logical_indices(
                        series,
                        indices,
                        time_scale,
                        price_scale,
                        pixel_ratio,
                    )
                });
            let local_main_plot =
                rview_charts::Rect::new(0.0, 0.0, layout.plot.width, main_plot.height)
                    .expect("validated chart plot bounds");
            if let Some(series_id) = engine_series_id {
                let baselines = baseline_commands(
                    &base_lines,
                    main_pane_id,
                    series_id,
                    local_main_plot,
                    price_scale,
                );
                draw_commands.splice(0..0, baselines);
            }
            let latest_price_line = engine_series_id.and_then(|id| {
                let series = state.engine_chart.series(id);
                if !builtin_price_line_visible(series) {
                    return None;
                }
                state
                    .engine_chart
                    .last_price_lines()
                    .into_iter()
                    .find(|line| line.series_id == id)
            });
            if let Some((last_index, last_candle)) = candles.iter().enumerate().next_back()
                && let Some(line) = latest_price_line
            {
                let local_plot =
                    rview_charts::Rect::new(0.0, 0.0, layout.plot.width, main_plot.height)
                        .expect("validated chart plot bounds");
                draw_commands.extend(rview_charts::render_price_line(
                    line.value,
                    local_plot,
                    price_scale,
                    resolved_price_line_style(line.style, line.color, line.width, false),
                ));
                draw_commands.extend(rview_charts::render_markers(
                    &[rview_charts::SeriesMarker {
                        logical_index: last_index as f64,
                        price: last_candle.close,
                        shape: rview_charts::MarkerShape::Diamond,
                        color: rview_charts::Color::rgb(148, 163, 184),
                        size: 6.0,
                    }],
                    time_scale,
                    price_scale,
                ));
            }
            let main_clip = rview_charts::Rect::new(
                layout.plot.x,
                main_plot.y,
                layout.plot.width,
                main_plot.height,
            )
            .expect("validated main pane bounds");
            for command in draw_commands {
                draw_chart_command(
                    painter,
                    command,
                    main_clip,
                    layout.plot.x,
                    main_plot.y,
                    pixel_ratio,
                );
            }
            // Every non-primary pane is rendered from its actual model
            // membership. No renderer assumes that the pane is "volume".
            for pane_layout in pane_layouts.iter().skip(1) {
                let pane_bounds = pane_layout.bounds;
                painter.rect(
                    cpui::Rect::new(
                        pane_bounds.x as f32,
                        pane_bounds.y as f32,
                        pane_bounds.width as f32,
                        pane_bounds.height as f32,
                    ),
                    cpui::Color::hex(0x101418),
                );
                for step in 0..=8 {
                    let x = pane_bounds.x + pane_bounds.width * step as f64 / 8.0;
                    painter.line(
                        (x as f32, pane_bounds.y as f32),
                        (x as f32, pane_bounds.bottom() as f32),
                        1.0,
                        grid,
                    );
                }
                for step in 0..=2 {
                    let y = pane_bounds.y + pane_bounds.height * step as f64 / 2.0;
                    painter.line(
                        (pane_bounds.x as f32, y as f32),
                        (pane_bounds.right() as f32, y as f32),
                        1.0,
                        grid,
                    );
                }

                let series_ids: Vec<_> = state
                    .engine_chart
                    .series_in_pane(pane_layout.pane_id)
                    .map(|series| series.id())
                    .collect();
                for series_id in series_ids {
                    let Some(series) = state.engine_chart.series(series_id) else {
                        continue;
                    };
                    if !series.options().visible {
                        continue;
                    }
                    let scale_id = series.options().price_scale_id.as_str();
                    let scale = if Some(series_id) == volume_series_id
                        && Some(pane_layout.pane_id) == state.engine_volume_pane_id
                    {
                        updated_volume_price_range
                            .or_else(|| volume_price_range(visible_volume_values))
                            .and_then(|range| PriceScale::new(range, pane_bounds.height))
                    } else {
                        configured_scale_with_manual_range(
                            &state.engine_chart,
                            &manual_price_ranges,
                            pane_layout.pane_id,
                            scale_id,
                            pane_bounds.height,
                            time_range,
                        )
                    };
                    let Some(scale) = scale else {
                        continue;
                    };
                    let Some(logical_indices) =
                        state.engine_chart.logical_indices_for_series(series_id)
                    else {
                        continue;
                    };
                    let mut commands = rview_charts::render_series_with_logical_indices(
                        series,
                        &logical_indices,
                        time_scale,
                        scale,
                        pixel_ratio,
                    );
                    let local_pane_plot =
                        rview_charts::Rect::new(0.0, 0.0, layout.plot.width, pane_bounds.height)
                            .expect("validated pane plot bounds");
                    let baselines = baseline_commands(
                        &base_lines,
                        pane_layout.pane_id,
                        series_id,
                        local_pane_plot,
                        scale,
                    );
                    commands.splice(0..0, baselines);
                    let pane_clip = rview_charts::Rect::new(
                        layout.plot.x,
                        pane_bounds.y,
                        layout.plot.width,
                        pane_bounds.height,
                    )
                    .expect("validated pane bounds");
                    for command in commands {
                        draw_chart_command(
                            painter,
                            command,
                            pane_clip,
                            layout.plot.x,
                            pane_bounds.y,
                            pixel_ratio,
                        );
                    }
                }
            }
            // Price markers are resolved by the engine against the chart-wide
            // time index. The adapter only maps each semantic descriptor to the
            // owning pane's current scale and delegates polygon geometry.
            for marker in state.engine_chart.price_markers() {
                let Some(pane) = pane_layouts
                    .iter()
                    .find(|pane| pane.pane_id == marker.pane_id)
                else {
                    continue;
                };
                let pane_bounds = pane.bounds;
                let scale =
                    if marker.pane_id == main_pane_id && marker.price_scale_id == main_scale_id {
                        Some(price_scale)
                    } else {
                        configured_scale_with_manual_range(
                            &state.engine_chart,
                            &manual_price_ranges,
                            marker.pane_id,
                            &marker.price_scale_id,
                            pane_bounds.height,
                            time_range,
                        )
                    };
                let Some(scale) = scale else {
                    continue;
                };
                let commands = price_marker_commands(&marker, time_scale, scale);
                let Some(pane_clip) = rview_charts::Rect::new(
                    layout.plot.x,
                    pane_bounds.y,
                    layout.plot.width,
                    pane_bounds.height,
                ) else {
                    continue;
                };
                for command in commands {
                    draw_chart_command(
                        painter,
                        command,
                        pane_clip,
                        layout.plot.x,
                        pane_bounds.y,
                        pixel_ratio,
                    );
                }
            }

            // Explicit user-managed price lines are resolved by the engine for
            // every visible pane/scale. Plot tags avoid each other within a pane;
            // axis tags use a separate per-scale region because each scale owns
            // a distinct horizontal slot. Last-value tags are placed later and
            // share that same per-scale axis collision budget.
            let mut placed_price_labels: Vec<(rview_charts::PaneId, f64)> = Vec::new();
            for line in state.engine_chart.price_lines_in_range(time_range) {
                let Some(pane) = pane_layouts
                    .iter()
                    .find(|pane| pane.pane_id == line.pane_id)
                else {
                    continue;
                };
                let pane_bounds = pane.bounds;
                let Some(scale) = configured_scale_with_manual_range(
                    &state.engine_chart,
                    &manual_price_ranges,
                    line.pane_id,
                    &line.price_scale_id,
                    pane_bounds.height,
                    time_range,
                ) else {
                    continue;
                };
                let Some(y) = scale.price_to_coordinate(line.options.price) else {
                    continue;
                };
                let absolute_y = pane_bounds.y + y;
                let highlighted = state.selected_price_line == Some(line.id)
                    || state.hovered_price_line == Some(line.id);
                if line.options.line_visible {
                    let line_style = resolved_price_line_style(
                        line.options.line_style,
                        line.options.color,
                        line.options.line_width,
                        highlighted,
                    );
                    if let Some(plot) = rview_charts::Rect::new(
                        pane_bounds.x,
                        pane_bounds.y,
                        pane_bounds.width,
                        pane_bounds.height,
                    ) {
                        for command in rview_charts::render_price_line(
                            line.options.price,
                            plot,
                            scale,
                            line_style,
                        ) {
                            if let rview_charts::DrawCommand::Line {
                                from,
                                to,
                                color,
                                width,
                            } = command
                            {
                                draw_chart_command(
                                    painter,
                                    rview_charts::DrawCommand::Line {
                                        from,
                                        to,
                                        color,
                                        width,
                                    },
                                    plot,
                                    0.0,
                                    0.0,
                                    pixel_ratio,
                                );
                            }
                        }
                    }
                }
                if line.options.price_label_visible {
                    let label = if line.options.title.is_empty() {
                        line.formatted_price.clone()
                    } else {
                        format!("{}  {}", line.options.title, line.formatted_price)
                    };
                    let label_width = painter.measure(cpui::Font::ui(10.0), &label) + 10.0;
                    let pane_placed_ys: Vec<f64> = placed_price_labels
                        .iter()
                        .filter_map(|(pane_id, y)| (*pane_id == line.pane_id).then_some(*y))
                        .collect();
                    let Some(label_y) = place_price_label_y(
                        absolute_y,
                        pane_bounds.y,
                        pane_bounds.bottom(),
                        16.0,
                        1.0,
                        &pane_placed_ys,
                    ) else {
                        continue;
                    };
                    {
                        placed_price_labels.push((line.pane_id, label_y));
                        painter.rect(
                            cpui::Rect::new(
                                (pane_bounds.x + 4.0) as f32,
                                label_y as f32,
                                label_width,
                                16.0,
                            ),
                            if highlighted {
                                cpui::Color::hex(0xFFBE46)
                            } else {
                                cpui::Color::hex(
                                    (u32::from(line.options.color.r) << 16)
                                        | (u32::from(line.options.color.g) << 8)
                                        | u32::from(line.options.color.b),
                                )
                            },
                        );
                        painter.text(
                            cpui::Font::ui(10.0),
                            ((pane_bounds.x + 9.0) as f32, (label_y + 3.0) as f32),
                            label,
                            cpui::Color::hex(0xFFFFFF),
                        );
                    }
                }
            }

            if let Some(local) = local_pointer
                && local.x >= layout.plot.x
                && local.x <= layout.plot.right()
                && local.y >= layout.plot.y
                && local.y <= layout.plot.bottom()
            {
                let crosshair = cpui::Color::hex(0x94A3B8);
                // One shared vertical guide spans every pane; the horizontal
                // guide remains constrained to the pane under the pointer.
                let snapped_x = crosshair_x(local.x, layout.plot.x, time_scale).unwrap_or(local.x);
                draw_dashed_line(
                    painter,
                    rview_charts::Point {
                        x: snapped_x,
                        y: layout.plot.y,
                    },
                    rview_charts::Point {
                        x: snapped_x,
                        y: layout.plot.bottom(),
                    },
                    crosshair,
                    1.0,
                    5.0,
                    4.0,
                );
                if let Some(active_pane) =
                    pane_at_position(&pane_layouts, local).map(|pane| pane.bounds)
                {
                    draw_dashed_line(
                        painter,
                        rview_charts::Point {
                            x: active_pane.x,
                            y: local.y,
                        },
                        rview_charts::Point {
                            x: active_pane.right(),
                            y: local.y,
                        },
                        crosshair,
                        1.0,
                        5.0,
                        4.0,
                    );
                }
            }
            let axis = cpui::Color::hex(0x9CA3AF);
            for pane_layout in &pane_layouts {
                let pane_bounds = pane_layout.bounds;
                for scale_id in state
                    .engine_chart
                    .price_scale_ids_in_pane(pane_layout.pane_id)
                {
                    let scale = if pane_layout.pane_id == pane_layouts[0].pane_id
                        && scale_id == main_scale_id.as_str()
                    {
                        Some(price_scale)
                    } else if Some(pane_layout.pane_id) == state.engine_volume_pane_id
                        && scale_id == "volume"
                    {
                        updated_volume_price_range
                            .or_else(|| volume_price_range(visible_volume_values))
                            .and_then(|range| PriceScale::new(range, pane_bounds.height))
                    } else {
                        configured_scale_with_manual_range(
                            &state.engine_chart,
                            &manual_price_ranges,
                            pane_layout.pane_id,
                            &scale_id,
                            pane_bounds.height,
                            time_range,
                        )
                    };
                    let Some(scale) = scale else {
                        continue;
                    };
                    let Some(x) = price_axis_slot_x(
                        &state.engine_chart,
                        pane_layout.pane_id,
                        &scale_id,
                        &layout,
                        axis_width,
                    ) else {
                        continue;
                    };
                    let target_ticks = axis_tick_target(pane_bounds.height);
                    let price_format = if Some(pane_layout.pane_id) == state.engine_volume_pane_id
                        && scale_id == "volume"
                    {
                        PriceFormat {
                            kind: PriceFormatKind::Volume,
                            ..PriceFormat::default()
                        }
                    } else {
                        let options = state
                            .engine_chart
                            .price_scale_options(pane_layout.pane_id, &scale_id)
                            .unwrap_or_default();
                        state.engine_chart.resolved_price_format(
                            pane_layout.pane_id,
                            &scale_id,
                            options.price_format,
                        )
                    };
                    let mut previous_label_y: Option<f64> = None;
                    for tick in scale.ticks_with_format(target_ticks, price_format) {
                        let label_y = pane_bounds.y + tick.coordinate;
                        if previous_label_y
                            .is_some_and(|previous| (label_y - previous).abs() < 12.0)
                        {
                            continue;
                        }
                        previous_label_y = Some(label_y);
                        let Some(label_y) =
                            price_tick_label_y(label_y, pane_bounds.y, pane_bounds.bottom())
                        else {
                            continue;
                        };
                        painter.text(
                            cpui::Font::ui(10.0),
                            (x as f32 + 5.0, label_y as f32 + 1.0),
                            tick.label,
                            axis,
                        );
                    }
                    // The engine selects and formats semantic last values; the
                    // adapter only maps them to pane coordinates and paints tags.
                    let mut placed_axis_label_ys: Vec<f64> = Vec::new();
                    for label in state
                        .engine_chart
                        .last_value_labels_in_range(time_range)
                        .into_iter()
                        .filter(|label| {
                            label.pane_id == pane_layout.pane_id && label.price_scale_id == scale_id
                        })
                    {
                        let Some(label_y) = scale
                            .price_to_coordinate(label.value)
                            .map(|coordinate| pane_bounds.y + coordinate)
                            .and_then(|absolute_y| {
                                place_price_label_y(
                                    absolute_y,
                                    pane_bounds.y,
                                    pane_bounds.bottom(),
                                    16.0,
                                    1.0,
                                    &placed_axis_label_ys,
                                )
                            })
                        else {
                            continue;
                        };
                        placed_axis_label_ys.push(label_y);
                        painter.rect(
                            cpui::Rect::new(
                                x as f32 + 1.0,
                                label_y as f32,
                                (axis_width - 2.0) as f32,
                                16.0,
                            ),
                            cpui::Color::hex(
                                (u32::from(label.color.r) << 16)
                                    | (u32::from(label.color.g) << 8)
                                    | u32::from(label.color.b),
                            ),
                        );
                        painter.text(
                            cpui::Font::ui(10.0),
                            (x as f32 + 5.0, label_y as f32 + 3.0),
                            label.text,
                            cpui::Color::hex(0xFFFFFF),
                        );
                    }
                    // Explicit axis labels use engine-formatted price text and
                    // share the scale's vertical collision budget.
                    for line in state
                        .engine_chart
                        .price_lines_in_range(time_range)
                        .into_iter()
                        .filter(|line| {
                            line.pane_id == pane_layout.pane_id
                                && line.price_scale_id == scale_id
                                && line.options.axis_label_visible
                        })
                    {
                        let Some(label_y) = scale
                            .price_to_coordinate(line.options.price)
                            .map(|coordinate| pane_bounds.y + coordinate)
                            .and_then(|absolute_y| {
                                place_price_label_y(
                                    absolute_y,
                                    pane_bounds.y,
                                    pane_bounds.bottom(),
                                    16.0,
                                    1.0,
                                    &placed_axis_label_ys,
                                )
                            })
                        else {
                            continue;
                        };
                        placed_axis_label_ys.push(label_y);
                        let label = if line.options.title.is_empty() {
                            line.formatted_price
                        } else {
                            format!("{} {}", line.options.title, line.formatted_price)
                        };
                        painter.rect(
                            cpui::Rect::new(
                                x as f32 + 1.0,
                                label_y as f32,
                                (axis_width - 2.0) as f32,
                                16.0,
                            ),
                            cpui::Color::hex(
                                (u32::from(line.options.color.r) << 16)
                                    | (u32::from(line.options.color.g) << 8)
                                    | u32::from(line.options.color.b),
                            ),
                        );
                        painter.text(
                            cpui::Font::ui(10.0),
                            (x as f32 + 5.0, label_y as f32 + 3.0),
                            label,
                            cpui::Color::hex(0xFFFFFF),
                        );
                    }
                }
            }
            // A crosshair price tag is rendered for every visible scale in the
            // pane under the pointer, not only for the primary instrument axis.
            if let Some(pointer) = local_pointer
                && let Some(active_pane) = pane_at_position(&pane_layouts, pointer)
            {
                let pane_bounds = active_pane.bounds;
                for scale_id in state
                    .engine_chart
                    .price_scale_ids_in_pane(active_pane.pane_id)
                {
                    let Some(axis_x) = price_axis_slot_x(
                        &state.engine_chart,
                        active_pane.pane_id,
                        &scale_id,
                        &layout,
                        axis_width,
                    ) else {
                        continue;
                    };
                    let is_main =
                        active_pane.pane_id == main_pane_id && scale_id == main_scale_id.as_str();
                    let is_volume = Some(active_pane.pane_id) == state.engine_volume_pane_id
                        && scale_id == "volume";
                    let scale = if is_main {
                        Some(price_scale)
                    } else if is_volume {
                        updated_volume_price_range
                            .or_else(|| volume_price_range(visible_volume_values))
                            .and_then(|range| PriceScale::new(range, pane_bounds.height))
                    } else {
                        configured_scale_with_manual_range(
                            &state.engine_chart,
                            &manual_price_ranges,
                            active_pane.pane_id,
                            &scale_id,
                            pane_bounds.height,
                            time_range,
                        )
                    };
                    let Some(scale) = scale else {
                        continue;
                    };
                    let price_format = if is_volume {
                        PriceFormat {
                            kind: PriceFormatKind::Volume,
                            ..PriceFormat::default()
                        }
                    } else {
                        let options = state
                            .engine_chart
                            .price_scale_options(active_pane.pane_id, &scale_id)
                            .unwrap_or_default();
                        state.engine_chart.resolved_price_format(
                            active_pane.pane_id,
                            &scale_id,
                            options.price_format,
                        )
                    };
                    let Some(label) = pane_local_y(pointer.y, pane_bounds.y, pane_bounds.height)
                        .and_then(|local_y| crosshair_price_label(&scale, local_y, price_format))
                    else {
                        continue;
                    };
                    // Crosshair tags are painted after static axis labels and
                    // intentionally have highest priority at the pointer. Keep
                    // their full height inside the active pane at its edges.
                    let Some(label_y) = place_price_label_y(
                        pointer.y,
                        pane_bounds.y,
                        pane_bounds.bottom(),
                        16.0,
                        0.0,
                        &[],
                    ) else {
                        continue;
                    };
                    let tag_color = cpui::Color::hex(0x2962FF);
                    painter.rect(
                        cpui::Rect::new(
                            axis_x as f32 + 1.0,
                            label_y as f32,
                            (axis_width - 2.0) as f32,
                            16.0,
                        ),
                        tag_color,
                    );
                    painter.text(
                        cpui::Font::ui(10.0),
                        (axis_x as f32 + 5.0, label_y as f32 + 3.0),
                        label,
                        cpui::Color::hex(0xFFFFFF),
                    );
                }
            }
            let time_font = cpui::Font::ui(10.0);
            // Calendar interval selection and contextual formatting belong to the engine.
            // This adapter maps semantic ticks to pixels and resolves label collisions.
            let intraday = is_intraday_timeframe(timeframe);
            let mut minimum_tick_spacing = 80.0_f64;
            let mut time_ticks =
                state
                    .engine_chart
                    .time_ticks(time_range, time_scale.bar_spacing(), intraday);
            // A coarser interval can introduce a wider label (for example a
            // year or a localized month). Refine a bounded number of times so
            // the final semantic interval accounts for the labels it creates.
            for _ in 0..3 {
                let widest_label = time_ticks
                    .iter()
                    .map(|tick| painter.measure(time_font, &tick.label))
                    .fold(0.0_f32, f32::max);
                let required_spacing = f64::from((widest_label + 8.0).max(80.0));
                if required_spacing <= minimum_tick_spacing {
                    break;
                }

                minimum_tick_spacing = required_spacing;
                let refined_ticks = state.engine_chart.time_ticks_with_spacing(
                    time_range,
                    time_scale.bar_spacing(),
                    minimum_tick_spacing,
                    intraday,
                );
                if refined_ticks == time_ticks {
                    break;
                }
                time_ticks = refined_ticks;
            }
            let mut time_label_candidates = Vec::with_capacity(time_ticks.len());
            for tick in time_ticks {
                let logical = tick.logical_index as f64;
                let Some(coordinate) = time_scale.logical_to_coordinate(logical) else {
                    continue;
                };
                let label_width = painter.measure(time_font, &tick.label);
                time_label_candidates.push((tick.kind, coordinate as f32, label_width, tick.label));
            }

            let collision_candidates: Vec<_> = time_label_candidates
                .iter()
                .map(|(kind, center_x, label_width, _)| (*kind, *center_x, *label_width))
                .collect();
            let visible_labels = crate::chart_view::time_axis::select_time_labels(
                &collision_candidates,
                layout.time_axis.width as f32,
            );
            for (index, x) in visible_labels {
                let label = &time_label_candidates[index].3;
                painter.text(
                    time_font,
                    (x, (layout.time_axis.y + 4.0) as f32),
                    label,
                    axis,
                );
            }
            // Resolve the crosshair against the chart-wide logical timeline,
            // not the candle slice's local index (other panes may be sparse).
            if let Some(pointer) = local_pointer
                && pointer.x >= layout.plot.x
                && pointer.x <= layout.plot.right()
                && pointer.y >= layout.plot.y
                && pointer.y <= layout.plot.bottom()
                && let Some(snapped_x) = crosshair_x(pointer.x, layout.plot.x, time_scale)
                && let Some(logical) = time_scale.coordinate_to_logical(snapped_x - layout.plot.x)
                && let Some(time) = state.engine_chart.time_at_logical_index(logical)
            {
                let label = state
                    .engine_chart
                    .format_time_label(time, is_intraday_timeframe(timeframe));
                let label_width = painter.measure(time_font, &label) + 12.0;
                let tag_width = label_width.min(layout.time_axis.width as f32);
                let tag_x = (snapped_x as f32 - tag_width * 0.5).clamp(
                    layout.time_axis.x as f32,
                    layout.time_axis.right() as f32 - tag_width,
                );
                let tag_y = layout.time_axis.y as f32 + 1.0;
                painter.rect(
                    cpui::Rect::new(tag_x, tag_y, tag_width, 18.0),
                    cpui::Color::hex(0x2962FF),
                );
                painter.text(
                    time_font,
                    (tag_x + 6.0, tag_y + 4.0),
                    label,
                    cpui::Color::hex(0xFFFFFF),
                );
            }
        });
    let (left_axis_count, right_axis_count) = visible_axis_counts(&state.engine_chart);
    if chart_response.double_clicked()
        && let Some(pointer) = pointer
    {
        let rect = chart_response.rect();
        let local = (pointer.0 - rect.x, pointer.1 - rect.y);
        if is_price_axis_hit(
            local,
            rect.w,
            left_axis_count,
            right_axis_count,
            measured_axis_width,
        ) && let Some(layout) = ChartLayout::new(
            rect.w as f64,
            rect.h as f64,
            LayoutOptions {
                left_price_axis_width: measured_axis_width * left_axis_count as f64,
                right_price_axis_width: measured_axis_width * right_axis_count as f64,
                ..LayoutOptions::default()
            },
        ) {
            let pane_layouts = state
                .engine_chart
                .pane_layouts(layout.plot, 6.0)
                .unwrap_or_default();
            if let Some(pane) = pane_layouts.iter().find(|pane| {
                local.1 as f64 >= pane.bounds.y && (local.1 as f64) <= pane.bounds.bottom()
            }) {
                for scale_id in state.engine_chart.price_scale_ids_in_pane(pane.pane_id) {
                    let Some(axis_x) = price_axis_slot_x(
                        &state.engine_chart,
                        pane.pane_id,
                        &scale_id,
                        &layout,
                        measured_axis_width,
                    ) else {
                        continue;
                    };
                    if (local.0 as f64) < axis_x || (local.0 as f64) > axis_x + measured_axis_width
                    {
                        continue;
                    }
                    let main_pane = state.engine_chart.pane_ids()[0];
                    let main_scale_id = engine_series_id
                        .and_then(|id| state.engine_chart.series(id))
                        .map_or_else(
                            || String::from("right"),
                            |series| series.options().price_scale_id.clone(),
                        );
                    if pane.pane_id == main_pane && scale_id == main_scale_id.as_str() {
                        updated_price_range = None;
                    } else if Some(pane.pane_id) == state.engine_volume_pane_id
                        && scale_id == "volume"
                    {
                        updated_volume_price_range = None;
                    } else {
                        manual_price_ranges.remove(&(pane.pane_id, scale_id.clone()));
                    }
                    let options = state
                        .engine_chart
                        .price_scale_options(pane.pane_id, &scale_id)
                        .unwrap_or_default();
                    let _ = state.engine_chart.apply_price_scale_options(
                        pane.pane_id,
                        &scale_id,
                        rview_charts::PriceScaleOptions {
                            auto_scale: true,
                            visible_range: None,
                            ..options
                        },
                    );
                    break;
                }
            }
        }
    }
    // Context actions are attached to the canvas response; the adapter only
    // resolves the pointer through the same pane/scale transform as rendering.
    let mut create_price_line_at_pointer = false;
    let mut remove_selected_price_line = false;
    let mut selected_line_style: Option<(rview_charts::PriceLineId, rview_charts::LineStyle)> =
        None;
    let mut toggle_selected_line_visibility = false;
    let mut toggle_axis_label_visibility = false;
    let mut toggle_plot_label_visibility = false;
    let mut selected_line_color: Option<(rview_charts::PriceLineId, rview_charts::Color)> = None;
    let mut selected_line_width: Option<(rview_charts::PriceLineId, f64)> = None;
    let mut apply_price_line_title = false;
    if chart_response.secondary_clicked()
        && let Some(id) = state.selected_price_line
        && let Some(line) = state
            .engine_chart
            .price_lines()
            .into_iter()
            .find(|line| line.id == id)
    {
        state.price_line_title_draft = line.options.title;
    }
    ui.context_menu(&chart_response).children(|menu| {
        if menu.menu_item("Add price line here").clicked() {
            create_price_line_at_pointer = true;
        }
        if let Some(id) = state.selected_price_line {
            menu.menu_separator();
            menu.menu_label("Selected price line");
            menu.text_input(&mut state.price_line_title_draft)
                .placeholder("Price line title")
                .max_length(64);
            if menu.menu_item("Apply title").clicked() {
                apply_price_line_title = true;
            }
            if menu.menu_item("Solid line").clicked() {
                selected_line_style = Some((id, rview_charts::LineStyle::Solid));
            }
            if menu.menu_item("Dashed line").clicked() {
                selected_line_style = Some((id, rview_charts::LineStyle::Dashed));
            }
            if menu.menu_item("Dotted line").clicked() {
                selected_line_style = Some((id, rview_charts::LineStyle::Dotted));
            }
            if menu.menu_item("Blue").clicked() {
                selected_line_color = Some((id, rview_charts::Color::rgb(41, 155, 245)));
            }
            if menu.menu_item("Green").clicked() {
                selected_line_color = Some((id, rview_charts::Color::rgb(38, 166, 154)));
            }
            if menu.menu_item("Red").clicked() {
                selected_line_color = Some((id, rview_charts::Color::rgb(239, 83, 80)));
            }
            if menu.menu_item("Yellow").clicked() {
                selected_line_color = Some((id, rview_charts::Color::rgb(255, 193, 7)));
            }
            if menu.menu_item("Thin (1 px)").clicked() {
                selected_line_width = Some((id, 1.0));
            }
            if menu.menu_item("Medium (2 px)").clicked() {
                selected_line_width = Some((id, 2.0));
            }
            if menu.menu_item("Thick (3 px)").clicked() {
                selected_line_width = Some((id, 3.0));
            }
            if menu.menu_item("Toggle line visibility").clicked() {
                toggle_selected_line_visibility = true;
            }
            if menu.menu_item("Toggle axis label").clicked() {
                toggle_axis_label_visibility = true;
            }
            if menu.menu_item("Toggle plot label").clicked() {
                toggle_plot_label_visibility = true;
            }
            if menu
                .menu_item("Remove selected price line")
                .danger()
                .clicked()
            {
                remove_selected_price_line = true;
            }
        }
    });
    if create_price_line_at_pointer
        && let (Some(pointer), Some(series_id)) = (pointer, engine_series_id)
    {
        let rect = chart_response.rect();
        let local = (f64::from(pointer.0 - rect.x), f64::from(pointer.1 - rect.y));
        let (left_count, right_count) = visible_axis_counts(&state.engine_chart);
        if let Some(layout) = ChartLayout::new(
            f64::from(rect.w),
            f64::from(rect.h),
            LayoutOptions {
                left_price_axis_width: measured_axis_width * left_count as f64,
                right_price_axis_width: measured_axis_width * right_count as f64,
                ..LayoutOptions::default()
            },
        ) && layout.plot.contains(rview_charts::Point {
            x: local.0,
            y: local.1,
        }) {
            let main_pane = state.engine_chart.pane_ids()[0];
            let scale_id = state
                .engine_chart
                .series(series_id)
                .map(|series| series.options().price_scale_id.clone())
                .unwrap_or_else(|| String::from("right"));
            let pane_layouts = state
                .engine_chart
                .pane_layouts(layout.plot, 6.0)
                .unwrap_or_default();
            if let Some(pane) = pane_layouts.iter().find(|pane| pane.pane_id == main_pane)
                && let Some(range) = updated_range
                    .or_else(|| Some(initial_chart_range(layout.plot.width, market_candles.len())))
                && let Some(scale) = configured_scale_with_manual_range(
                    &state.engine_chart,
                    &manual_price_ranges,
                    main_pane,
                    &scale_id,
                    pane.bounds.height,
                    range,
                )
                && let Some(price) = scale.coordinate_to_price(local.1 - pane.bounds.y)
                && let Ok(id) = state.engine_chart.create_price_line(
                    series_id,
                    rview_charts::PriceLineOptions {
                        price,
                        ..rview_charts::PriceLineOptions::default()
                    },
                )
            {
                state.selected_price_line = Some(id);
                state.hovered_price_line = Some(id);
                state.dragging_price_line = false;
            }
        }
    }
    if apply_price_line_title
        && let Some(id) = state.selected_price_line
        && let Some(line) = state
            .engine_chart
            .price_lines()
            .into_iter()
            .find(|line| line.id == id)
    {
        let mut options = line.options;
        options.title = state.price_line_title_draft.trim().to_owned();
        let _ = state.engine_chart.apply_price_line_options(id, options);
    }
    if let Some((id, style)) = selected_line_style
        && let Some(line) = state
            .engine_chart
            .price_lines()
            .into_iter()
            .find(|line| line.id == id)
    {
        let mut options = line.options;
        options.line_style = style;
        let _ = state.engine_chart.apply_price_line_options(id, options);
    }
    if let Some((id, color)) = selected_line_color
        && let Some(line) = state
            .engine_chart
            .price_lines()
            .into_iter()
            .find(|line| line.id == id)
    {
        let mut options = line.options;
        options.color = color;
        let _ = state.engine_chart.apply_price_line_options(id, options);
    }
    if let Some((id, width)) = selected_line_width
        && let Some(line) = state
            .engine_chart
            .price_lines()
            .into_iter()
            .find(|line| line.id == id)
    {
        let mut options = line.options;
        options.line_width = width;
        let _ = state.engine_chart.apply_price_line_options(id, options);
    }
    if toggle_axis_label_visibility
        && let Some(id) = state.selected_price_line
        && let Some(line) = state
            .engine_chart
            .price_lines()
            .into_iter()
            .find(|line| line.id == id)
    {
        let mut options = line.options;
        options.axis_label_visible = !options.axis_label_visible;
        let _ = state.engine_chart.apply_price_line_options(id, options);
    }
    if toggle_plot_label_visibility
        && let Some(id) = state.selected_price_line
        && let Some(line) = state
            .engine_chart
            .price_lines()
            .into_iter()
            .find(|line| line.id == id)
    {
        let mut options = line.options;
        options.price_label_visible = !options.price_label_visible;
        let _ = state.engine_chart.apply_price_line_options(id, options);
    }
    if toggle_selected_line_visibility
        && let Some(id) = state.selected_price_line
        && let Some(line) = state
            .engine_chart
            .price_lines()
            .into_iter()
            .find(|line| line.id == id)
    {
        let mut options = line.options;
        options.line_visible = !options.line_visible;
        let _ = state.engine_chart.apply_price_line_options(id, options);
    }
    if remove_selected_price_line && let Some(id) = state.selected_price_line.take() {
        let _ = state.engine_chart.remove_price_line(id);
        state.hovered_price_line = None;
        state.dragging_price_line = false;
    }
    let cancel_drag = ui.key_pressed_on(&chart_response, Key::Escape);
    let delete_price_line = ui.key_pressed_on(&chart_response, Key::Backspace);
    if cancel_drag {
        state.selected_price_line = None;
        state.dragging_price_line = false;
    }
    if delete_price_line && let Some(id) = state.selected_price_line.take() {
        let _ = state.engine_chart.remove_price_line(id);
        state.hovered_price_line = None;
    }
    let axis_gutter_width = (left_axis_count + right_axis_count) as f64 * measured_axis_width;
    let plot_width = (chart_response.rect().w as f64 - axis_gutter_width).max(1.0);
    if let Some(mut range) = updated_range {
        let step = if ui.input().shift { 10.0 } else { 1.0 };
        let mut delta = 0.0;
        if ui.key_pressed_on(&chart_response, Key::Left) {
            delta -= step;
        }
        if ui.key_pressed_on(&chart_response, Key::Right) {
            delta += step;
        }
        if ui.key_pressed_on(&chart_response, Key::PageUp) {
            delta -= range.length() * 0.8;
        }
        if ui.key_pressed_on(&chart_response, Key::PageDown) {
            delta += range.length() * 0.8;
        }
        if delta != 0.0 {
            range = range.shifted(delta).map_or(range, |next| {
                clamp_chart_range(next, plot_width, candles.len())
            });
        }
        if ui.key_pressed_on(&chart_response, Key::Up) {
            range = range.zoomed(0.8, 0.5).map_or(range, |next| {
                clamp_chart_range(next, plot_width, candles.len())
            });
        }
        if ui.key_pressed_on(&chart_response, Key::Down) {
            range = range.zoomed(1.25, 0.5).map_or(range, |next| {
                clamp_chart_range(next, plot_width, candles.len())
            });
        }
        if ui.key_pressed_on(&chart_response, Key::Home) {
            range = initial_chart_range(plot_width, candles.len());
        }
        if ui.key_pressed_on(&chart_response, Key::End) {
            let earliest = LogicalRange::new(-0.5, -0.5 + range.length()).unwrap_or(range);
            range = clamp_chart_range(earliest, plot_width, candles.len());
        }
        updated_range = Some(range);
    }
    if let Some(pinch) = ui.pinch_on(&chart_response)
        && let Some(range) = updated_range
    {
        let rect = chart_response.rect();
        let (left_axis_count, right_axis_count) = visible_axis_counts(&state.engine_chart);
        let left_gutter = left_axis_count as f64 * measured_axis_width;
        let axis_gutter_width = (left_axis_count + right_axis_count) as f64 * measured_axis_width;
        let plot_width = (rect.w as f64 - axis_gutter_width).max(1.0);
        let center_x = (pinch.center.0 as f64 - left_gutter).clamp(0.0, plot_width);
        if let Some(zoomed) = range.zoomed(1.0 / pinch.factor as f64, center_x / plot_width) {
            updated_range = Some(clamp_chart_range(zoomed, plot_width, candles.len()));
        }
    }
    state.visible_range = updated_range;
    state.price_range = updated_price_range;
    state.volume_price_range = updated_volume_price_range;
    state.manual_price_ranges = manual_price_ranges;
    if cancel_drag || pointer_released {
        state.pane_resize_active = false;
    }
    state.last_pointer = if !cancel_drag && (pointer_down || middle_down) && !pointer_released {
        pointer
    } else {
        None
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart_view::painting::{clip_chart_line, clip_chart_polygon, clip_chart_rect};
    use crate::chart_view::price_axis::{
        axis_slot_contains_x, axis_tick_target, axis_width_for_label, is_price_axis_hit,
        price_axis_slot_x, visible_axis_counts,
    };
    use rview_charts::{
        CandlestickData, Chart, ChartOptions, PriceScalePosition, SeriesOptions, Time,
    };

    #[test]
    fn chart_geometry_clipping_keeps_strokes_and_fills_inside_plot_bounds() {
        let bounds = rview_charts::Rect::new(10.0, 20.0, 100.0, 80.0).unwrap();
        let (from, to) = clip_chart_line(
            rview_charts::Point { x: -20.0, y: 60.0 },
            rview_charts::Point { x: 140.0, y: 60.0 },
            bounds,
        )
        .unwrap();
        assert_eq!(from.x, bounds.x);
        assert_eq!(to.x, bounds.right());
        assert_eq!(from.y, 60.0);
        assert_eq!(to.y, 60.0);

        let clipped = clip_chart_rect(
            rview_charts::Rect::new(0.0, 10.0, 30.0, 30.0).unwrap(),
            bounds,
        )
        .unwrap();
        assert_eq!(
            clipped,
            rview_charts::Rect::new(10.0, 20.0, 20.0, 20.0).unwrap()
        );

        let polygon = clip_chart_polygon(
            &[
                rview_charts::Point { x: 0.0, y: 0.0 },
                rview_charts::Point { x: 80.0, y: 0.0 },
                rview_charts::Point { x: 80.0, y: 60.0 },
                rview_charts::Point { x: 0.0, y: 60.0 },
            ],
            bounds,
        );
        assert!(polygon.len() >= 4);
        assert!(polygon.iter().all(|point| bounds.contains(*point)));
    }

    #[test]
    fn price_marker_adapter_uses_descriptor_anchor_shape_and_style() {
        use rview_charts::{
            Chart, ChartOptions, Color, LineData, MarkerShape, PaneOptions, PriceMarkerOptions,
            PriceRange, SeriesData, SeriesKind, SeriesOptions, TimeScale,
        };

        let mut chart = Chart::new(ChartOptions::default());
        let pane = chart
            .create_pane(PaneOptions {
                stretch_factor: 1.0,
                visible: true,
            })
            .unwrap();
        let series = chart.add_series_to_pane(SeriesKind::Line, pane).unwrap();
        chart
            .apply_series_options(
                series,
                SeriesOptions {
                    price_scale_id: String::from("secondary"),
                    ..SeriesOptions::default()
                },
            )
            .unwrap();
        chart
            .set_data(
                series,
                vec![SeriesData::Line(LineData {
                    time: Time::UtcTimestamp(1_735_689_600),
                    value: 50.0,
                })],
            )
            .unwrap();
        let color = Color::rgb(12, 34, 56);
        chart
            .create_price_marker(
                series,
                PriceMarkerOptions {
                    time: Time::UtcTimestamp(1_735_689_600),
                    price: 50.0,
                    shape: MarkerShape::TriangleDown,
                    color,
                    size: 10.0,
                },
            )
            .unwrap();
        let descriptor = chart.price_markers().remove(0);
        assert_eq!(descriptor.pane_id, pane);
        assert_eq!(descriptor.price_scale_id, "secondary");

        let time = TimeScale::new(LogicalRange::new(0.0, 1.0).unwrap(), 100.0).unwrap();
        let price = PriceScale::new(PriceRange::new(0.0, 100.0).unwrap(), 80.0).unwrap();
        let commands = price_marker_commands(&descriptor, time, price);
        assert_eq!(commands.len(), 1);
        let rview_charts::DrawCommand::FillPolygon {
            points,
            color: rendered_color,
        } = &commands[0]
        else {
            panic!("marker should be rendered as a filled polygon");
        };
        assert_eq!(*rendered_color, color);
        assert_eq!(points.len(), 3);
        assert_eq!(points[0], rview_charts::Point { x: -5.0, y: 35.0 });
        assert_eq!(points[1], rview_charts::Point { x: 5.0, y: 35.0 });
        assert_eq!(points[2], rview_charts::Point { x: 0.0, y: 45.0 });
    }

    #[test]
    fn builtin_price_line_obeys_series_and_price_line_visibility() {
        let mut chart = Chart::new(ChartOptions::default());
        let id = chart.add_series(SeriesKind::Candlestick);
        assert!(builtin_price_line_visible(chart.series(id)));

        chart
            .apply_series_options(
                id,
                SeriesOptions {
                    price_line_visible: false,
                    ..SeriesOptions::default()
                },
            )
            .unwrap();
        assert!(!builtin_price_line_visible(chart.series(id)));

        chart
            .apply_series_options(
                id,
                SeriesOptions {
                    visible: false,
                    ..SeriesOptions::default()
                },
            )
            .unwrap();
        assert!(!builtin_price_line_visible(chart.series(id)));
        assert!(builtin_price_line_visible(None));
    }

    fn candle(timestamp: i64, close: f64) -> CandlestickData {
        CandlestickData {
            time: Time::UtcTimestamp(timestamp),
            open: close - 1.0,
            high: close + 1.0,
            low: close - 2.0,
            close,
        }
    }

    #[test]
    fn axis_width_tracks_measured_label_and_is_bounded() {
        assert_eq!(axis_width_for_label(0.0), 48.0);
        assert_eq!(axis_width_for_label(24.0), 48.0);
        assert_eq!(axis_width_for_label(60.0), 72.0);
        assert_eq!(axis_width_for_label(500.0), 160.0);
        assert_eq!(axis_width_for_label(f32::NAN), 48.0);
        assert_eq!(axis_width_for_label(f32::INFINITY), 48.0);
    }

    #[test]
    fn double_click_hit_testing_targets_only_visible_price_axis_gutters() {
        assert!(is_price_axis_hit((30.0, 80.0), 900.0, 1, 1, 64.0));
        assert!(is_price_axis_hit((850.0, 80.0), 900.0, 1, 1, 64.0));
        assert!(!is_price_axis_hit((450.0, 80.0), 900.0, 1, 1, 64.0));
        assert!(!is_price_axis_hit((30.0, 80.0), 900.0, 0, 1, 64.0));
        assert!(!is_price_axis_hit((f32::NAN, 80.0), 900.0, 1, 1, 64.0));
        assert!(!is_price_axis_hit((30.0, 80.0), 0.0, 1, 1, 64.0));
    }

    #[test]
    fn crosshair_price_labels_use_each_scale_transform_and_format() {
        let scale = PriceScale::new(PriceRange::new(100.0, 200.0).unwrap(), 100.0).unwrap();
        let label = crosshair_price_label(
            &scale,
            50.0,
            PriceFormat {
                kind: PriceFormatKind::Percent,
                precision: Some(1),
                ..PriceFormat::default()
            },
        );
        assert_eq!(label.as_deref(), Some("150.00%"));
        assert!(crosshair_price_label(&scale, -1.0, PriceFormat::default(),).is_none());
    }

    #[test]
    fn named_price_scales_resolve_their_own_axis_slots() {
        use rview_charts::{Chart, ChartOptions, PriceScaleOptions, SeriesKind, SeriesOptions};

        let mut chart = Chart::new(ChartOptions::default());
        let pane = chart.pane_ids()[0];
        let first = chart.add_series(SeriesKind::Line);
        let second = chart.add_series(SeriesKind::Line);
        chart
            .apply_series_options(
                first,
                SeriesOptions {
                    visible: true,
                    price_scale_id: String::from("left-a"),
                    ..SeriesOptions::default()
                },
            )
            .unwrap();
        chart
            .apply_series_options(
                second,
                SeriesOptions {
                    visible: true,
                    price_scale_id: String::from("left-b"),
                    ..SeriesOptions::default()
                },
            )
            .unwrap();
        chart
            .apply_price_scale_options(
                pane,
                "left-a",
                PriceScaleOptions {
                    position: PriceScalePosition::Left,
                    ..PriceScaleOptions::default()
                },
            )
            .unwrap();
        chart
            .apply_price_scale_options(
                pane,
                "left-b",
                PriceScaleOptions {
                    position: PriceScalePosition::Left,
                    ..PriceScaleOptions::default()
                },
            )
            .unwrap();
        let layout = ChartLayout::new(
            800.0,
            400.0,
            LayoutOptions {
                left_price_axis_width: 120.0,
                ..LayoutOptions::default()
            },
        )
        .unwrap();
        assert_eq!(
            price_axis_slot_x(&chart, pane, "left-a", &layout, 60.0),
            Some(0.0)
        );
        assert_eq!(
            price_axis_slot_x(&chart, pane, "left-b", &layout, 60.0),
            Some(60.0)
        );
    }

    #[test]
    fn named_scale_manual_ranges_are_independent_and_reset_to_autoscale() {
        use rview_charts::{Chart, ChartOptions, LineData, SeriesData, SeriesKind, SeriesOptions};

        let mut chart = Chart::new(ChartOptions::default());
        let pane = chart.pane_ids()[0];
        let series = chart.add_series(SeriesKind::Line);
        chart
            .apply_series_options(
                series,
                SeriesOptions {
                    visible: true,
                    price_scale_id: String::from("aux"),
                    ..SeriesOptions::default()
                },
            )
            .unwrap();
        chart
            .set_data(
                series,
                vec![
                    SeriesData::Line(LineData {
                        time: Time::UtcTimestamp(1),
                        value: 10.0,
                    }),
                    SeriesData::Line(LineData {
                        time: Time::UtcTimestamp(2),
                        value: 20.0,
                    }),
                ],
            )
            .unwrap();
        let logical = LogicalRange::new(0.0, 1.0).unwrap();
        let mut manual = std::collections::BTreeMap::new();
        let automatic =
            configured_scale_with_manual_range(&chart, &manual, pane, "aux", 200.0, logical)
                .unwrap()
                .visible_range();
        let chosen = PriceRange::new(0.0, 100.0).unwrap();
        manual.insert((pane, String::from("aux")), chosen);
        assert_eq!(
            configured_scale_with_manual_range(&chart, &manual, pane, "aux", 200.0, logical)
                .unwrap()
                .visible_range(),
            chosen
        );
        manual.remove(&(pane, String::from("aux")));
        assert_eq!(
            configured_scale_with_manual_range(&chart, &manual, pane, "aux", 200.0, logical)
                .unwrap()
                .visible_range(),
            automatic
        );
    }

    #[test]
    fn adjacent_price_axis_slots_have_non_overlapping_hit_regions() {
        assert!(axis_slot_contains_x(10.0, 10.0, 40.0));
        assert!(axis_slot_contains_x(49.999, 10.0, 40.0));
        assert!(!axis_slot_contains_x(50.0, 10.0, 40.0));
        assert!(axis_slot_contains_x(50.0, 50.0, 40.0));
        assert!(!axis_slot_contains_x(10.0, 10.0, 0.0));
        assert!(!axis_slot_contains_x(f64::NAN, 10.0, 40.0));
        assert!(!axis_slot_contains_x(10.0, f64::MAX, f64::MAX));
    }

    #[test]
    fn axis_tick_density_scales_with_pane_height_and_handles_invalid_sizes() {
        assert_eq!(axis_tick_target(f64::NAN), 2);
        assert_eq!(axis_tick_target(0.0), 2);
        assert_eq!(axis_tick_target(23.0), 2);
        assert_eq!(axis_tick_target(72.0), 3);
        assert_eq!(axis_tick_target(10_000.0), 10);
    }

    #[test]
    fn visible_axis_counts_reserve_independent_left_and_right_slots() {
        let mut chart = rview_charts::Chart::new(rview_charts::ChartOptions::default());
        let pane_id = chart.pane_ids()[0];
        let right = chart.add_series(SeriesKind::Line);
        let left_a = chart.add_series(SeriesKind::Line);
        let left_b = chart.add_series(SeriesKind::Line);
        for (series_id, scale_id) in [(left_a, "left-a"), (left_b, "left-b")] {
            chart
                .apply_series_options(
                    series_id,
                    SeriesOptions {
                        price_scale_id: scale_id.to_owned(),
                        ..SeriesOptions::default()
                    },
                )
                .unwrap();
            chart
                .apply_price_scale_options(
                    pane_id,
                    scale_id,
                    rview_charts::PriceScaleOptions {
                        position: PriceScalePosition::Left,
                        ..Default::default()
                    },
                )
                .unwrap();
        }
        assert_eq!(visible_axis_counts(&chart), (2, 1));

        chart
            .apply_price_scale_options(
                pane_id,
                "left-b",
                rview_charts::PriceScaleOptions {
                    visible: false,
                    position: PriceScalePosition::Left,
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(visible_axis_counts(&chart), (1, 1));

        chart
            .apply_price_scale_options(
                pane_id,
                "left-b",
                rview_charts::PriceScaleOptions {
                    position: PriceScalePosition::None,
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(visible_axis_counts(&chart), (1, 1));
        assert!(chart.series(right).is_some());

        let hidden_pane = chart
            .create_pane(PaneOptions {
                stretch_factor: 1.0,
                visible: false,
            })
            .unwrap();
        let hidden_series = chart
            .add_series_to_pane(SeriesKind::Line, hidden_pane)
            .unwrap();
        chart
            .apply_series_options(
                hidden_series,
                SeriesOptions {
                    price_scale_id: String::from("hidden-left"),
                    ..SeriesOptions::default()
                },
            )
            .unwrap();
        chart
            .apply_price_scale_options(
                hidden_pane,
                "hidden-left",
                rview_charts::PriceScaleOptions {
                    position: PriceScalePosition::Left,
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(visible_axis_counts(&chart), (1, 1));
    }

    #[test]
    fn volume_scale_is_zero_based_and_ignores_invalid_values() {
        let range = volume_price_range(&[10.0, 25.0, f64::NAN, -2.0]).unwrap();
        assert_eq!(range.min, 0.0);
        assert!((range.max - 26.25).abs() < f64::EPSILON);
        assert!(volume_price_range(&[0.0, f64::NAN, -1.0]).is_none());
    }

    #[test]
    fn pane_resize_preserves_total_height_and_enforces_minimums() {
        let resized = resized_pane_heights(200.0, 100.0, 50.0, 60.0).unwrap();
        assert_eq!(resized, (240.0, 60.0));
        assert_eq!(
            resized_pane_heights(200.0, 100.0, -500.0, 60.0),
            Some((60.0, 240.0))
        );
        assert!(resized_pane_heights(20.0, 30.0, 0.0, 60.0).is_none());
    }

    #[test]
    fn volume_viewport_supports_independent_zoom_and_pan() {
        let automatic = volume_price_range(&[10.0, 25.0]).unwrap();
        let zoomed = automatic.zoomed(0.5, 0.75).unwrap();
        let panned = zoomed.shifted(3.0).unwrap();

        assert_eq!(automatic, PriceRange::new(0.0, 26.25).unwrap());
        assert!(zoomed.span() < automatic.span());
        assert!(panned.min > zoomed.min);
        assert_ne!(panned, automatic);
    }

    #[test]
    fn manual_price_range_survives_live_updates_while_auto_mode_stays_unset() {
        let candles = vec![candle(1, 10.0), candle(2, 11.0)];
        let manual = PriceRange::new(5.0, 15.0).unwrap();

        let mut manual_state = ChartViewState {
            price_range: Some(manual),
            ..ChartViewState::default()
        };
        sync_engine_chart(&mut manual_state, &candles, SeriesKind::Candlestick);
        let mut updated = candles.clone();
        updated[1] = candle(2, 12.0);
        sync_engine_chart(&mut manual_state, &updated, SeriesKind::Candlestick);
        assert_eq!(manual_state.price_range, Some(manual));

        let mut auto_state = ChartViewState::default();
        sync_engine_chart(&mut auto_state, &candles, SeriesKind::Candlestick);
        sync_engine_chart(&mut auto_state, &updated, SeriesKind::Candlestick);
        assert_eq!(auto_state.price_range, None);
    }

    #[test]
    fn persistent_engine_replaces_live_tail_and_appends_incrementally() {
        let mut state = ChartViewState::default();
        let mut candles = vec![candle(1, 10.0), candle(2, 11.0)];
        sync_engine_chart(&mut state, &candles, SeriesKind::Candlestick);
        let id = state.engine_series_id.unwrap();
        assert_eq!(state.engine_chart.series(id).unwrap().data().len(), 2);

        candles[1] = candle(2, 12.0);
        sync_engine_chart(&mut state, &candles, SeriesKind::Candlestick);
        let series = state.engine_chart.series(id).unwrap();
        assert_eq!(series.data().len(), 2);
        assert!(matches!(
            series.data().last(),
            Some(SeriesData::Candlestick(value)) if value.close == 12.0
        ));

        candles.push(candle(3, 13.0));
        sync_engine_chart(&mut state, &candles, SeriesKind::Candlestick);
        assert_eq!(state.engine_chart.series(id).unwrap().data().len(), 3);
        assert_eq!(state.engine_data_len, 3);
    }

    #[test]
    fn persistent_engine_reloads_when_provider_corrects_older_history() {
        let mut state = ChartViewState::default();
        let mut candles = vec![candle(1, 10.0), candle(2, 11.0), candle(3, 12.0)];
        sync_engine_chart(&mut state, &candles, SeriesKind::Candlestick);
        let id = state.engine_series_id.unwrap();

        candles[0] = candle(1, 15.0);
        sync_engine_chart(&mut state, &candles, SeriesKind::Candlestick);

        let data = state.engine_chart.series(id).unwrap().data();
        assert_eq!(data.len(), 3);
        assert!(matches!(
            data[0],
            SeriesData::Candlestick(ref point) if point.close == 15.0
        ));
        assert_eq!(state.engine_data_len, 3);
    }

    #[test]
    fn volume_series_uses_its_own_pane_and_updates_live_tail() {
        use rust_decimal::Decimal;

        let mut state = ChartViewState::default();
        let price_data = vec![candle(1, 10.0), candle(2, 11.0)];
        let mut market = vec![
            Candle {
                open_time_ms: 1_000,
                close_time_ms: 1_999,
                open: Decimal::new(10, 0),
                high: Decimal::new(11, 0),
                low: Decimal::new(9, 0),
                close: Decimal::new(10, 0),
                volume: Decimal::new(125, 1),
                is_closed: true,
            },
            Candle {
                open_time_ms: 2_000,
                close_time_ms: 2_999,
                open: Decimal::new(11, 0),
                high: Decimal::new(12, 0),
                low: Decimal::new(10, 0),
                close: Decimal::new(11, 0),
                volume: Decimal::new(250, 1),
                is_closed: false,
            },
        ];

        sync_engine_chart(&mut state, &price_data, SeriesKind::Candlestick);
        sync_engine_volume(&mut state, &market);
        let volume_id = state.engine_volume_series_id.unwrap();
        let volume_pane = state.engine_volume_pane_id.unwrap();
        assert_eq!(state.engine_chart.pane_ids().len(), 2);
        assert_eq!(
            state.engine_chart.pane(volume_pane).unwrap().series_ids(),
            &[volume_id]
        );
        assert_eq!(
            state
                .engine_chart
                .series(volume_id)
                .unwrap()
                .options()
                .price_scale_id,
            "volume"
        );
        assert!(matches!(
            state.engine_chart.series(volume_id).unwrap().data()[1],
            SeriesData::Histogram(ref point) if point.value == 25.0
        ));

        market[1].volume = Decimal::new(375, 1);
        sync_engine_chart(&mut state, &price_data, SeriesKind::Candlestick);
        sync_engine_volume(&mut state, &market);
        assert_eq!(state.engine_volume_series_id, Some(volume_id));
        assert!(matches!(
            state.engine_chart.series(volume_id).unwrap().data()[1],
            SeriesData::Histogram(ref point) if point.value == 37.5
        ));

        for (timestamp, volume) in [(3_000, 40), (4_000, 50)] {
            market.push(Candle {
                open_time_ms: timestamp,
                close_time_ms: timestamp + 999,
                open: Decimal::new(12, 0),
                high: Decimal::new(13, 0),
                low: Decimal::new(11, 0),
                close: Decimal::new(12, 0),
                volume: Decimal::new(volume, 1),
                is_closed: true,
            });
        }
        // The main price series did not change length in this sync. The volume
        // series must still append both new bars using its own history cursor.
        sync_engine_chart(&mut state, &price_data, SeriesKind::Candlestick);
        sync_engine_volume(&mut state, &market);
        let volume_data = state.engine_chart.series(volume_id).unwrap().data();
        assert_eq!(volume_data.len(), 4);
        assert!(matches!(
            volume_data[2],
            SeriesData::Histogram(ref point) if point.value == 4.0
        ));
        assert!(matches!(
            volume_data[3],
            SeriesData::Histogram(ref point) if point.value == 5.0
        ));
        assert_eq!(state.engine_volume_data_len, 4);

        // A correction to an older volume bar must not be lost just because
        // the live tail is the only point normally submitted incrementally.
        market[0].volume = Decimal::new(900, 1);
        sync_engine_volume(&mut state, &market);
        let corrected = state.engine_chart.series(volume_id).unwrap().data();
        assert!(matches!(
            corrected[0],
            SeriesData::Histogram(ref point) if point.value == 90.0
        ));
        assert_eq!(state.engine_volume_data_len, 4);
    }

    #[test]
    fn baselines_are_rendered_for_each_series_in_a_shared_pane() {
        let mut chart = Chart::new(ChartOptions::default());
        let pane = chart.pane_ids()[0];
        let first = chart.add_series(SeriesKind::Line);
        let second = chart.add_series(SeriesKind::Line);
        chart
            .apply_price_scale_options(
                pane,
                "right",
                PriceScaleOptions {
                    mode: rview_charts::PriceScaleMode::Percentage,
                    base_value: 50.0,
                    ..PriceScaleOptions::default()
                },
            )
            .unwrap();
        chart
            .apply_series_options(
                first,
                SeriesOptions {
                    base_line_color: Some(rview_charts::Color::rgb(1, 2, 3)),
                    ..SeriesOptions::default()
                },
            )
            .unwrap();
        chart
            .apply_series_options(
                second,
                SeriesOptions {
                    base_line_color: Some(rview_charts::Color::rgb(4, 5, 6)),
                    base_line_style: rview_charts::LineStyle::Dashed,
                    ..SeriesOptions::default()
                },
            )
            .unwrap();

        let baselines = chart.base_lines();
        assert_eq!(baselines.len(), 2);
        let plot = rview_charts::Rect::new(0.0, 0.0, 100.0, 100.0).unwrap();
        let scale =
            PriceScale::new(rview_charts::PriceRange::new(0.0, 100.0).unwrap(), 100.0).unwrap();
        let first_commands = baseline_commands(&baselines, pane, first, plot, scale);
        let second_commands = baseline_commands(&baselines, pane, second, plot, scale);

        assert_eq!(first_commands.len(), 1);
        assert!(second_commands.len() > first_commands.len());
        assert!(matches!(
            first_commands[0],
            rview_charts::DrawCommand::Line { color, .. }
                if color == rview_charts::Color::rgb(1, 2, 3)
        ));
        assert!(second_commands.iter().all(|command| matches!(
            command,
            rview_charts::DrawCommand::Line { color, .. }
                if *color == rview_charts::Color::rgb(4, 5, 6)
        )));
    }

    #[test]
    fn persistent_engine_rebuilds_on_series_kind_or_history_reset() {
        let mut state = ChartViewState::default();
        let candles = vec![candle(1, 10.0), candle(2, 11.0)];
        sync_engine_chart(&mut state, &candles, SeriesKind::Candlestick);
        let id = state.engine_series_id.unwrap();

        sync_engine_chart(&mut state, &candles, SeriesKind::Line);
        assert_eq!(state.engine_kind, Some(SeriesKind::Line));
        assert_eq!(
            state.engine_chart.series(id).unwrap().kind(),
            SeriesKind::Line
        );

        let rebased = vec![candle(100, 20.0)];
        sync_engine_chart(&mut state, &rebased, SeriesKind::Line);
        assert_eq!(state.engine_chart.series(id).unwrap().data().len(), 1);
    }
}
