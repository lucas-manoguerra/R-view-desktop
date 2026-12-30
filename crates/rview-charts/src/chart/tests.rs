use super::*;
use crate::{CandlestickData, LineData, PriceFormat, PriceFormatKind, Time};

fn series_price_formatter(value: f64) -> String {
    format!("series:{value:.1}")
}

fn alternate_series_price_formatter(value: f64) -> String {
    format!("alternate:{value:.1}")
}

fn custom_time_formatter(time: &Time) -> String {
    format!("custom:{}", time.unix_seconds().unwrap_or_default())
}

fn alternate_time_formatter(_time: &Time) -> String {
    String::from("alternate time")
}

fn candle(time: i64, close: f64) -> SeriesData {
    SeriesData::Candlestick(CandlestickData {
        time: Time::UtcTimestamp(time),
        open: 10.0,
        high: 12.0,
        low: 9.0,
        close,
    })
}

#[test]
fn chart_locale_controls_resolved_numeric_and_time_labels() {
    let chart = Chart::new(ChartOptions {
        locale: ChartLocale::EsAr,
        ..ChartOptions::default()
    });
    let pane = chart.pane_ids()[0];
    let format = chart.resolved_price_format(pane, "right", PriceFormat::default());
    assert_eq!(format.number_format, crate::NumberFormat::es_ar());
    assert_eq!(format.format(1_234.5, 2), "1.234,50");
    assert_eq!(
        chart.format_time_label(&Time::UtcTimestamp(1_709_164_800), false),
        "29/02/2024"
    );
    let custom = Chart::new(ChartOptions {
        locale: ChartLocale::EsAr,
        date_format: Some("dd MMMM yyyy".to_owned()),
        ..ChartOptions::default()
    });
    assert_eq!(
        custom.format_time_label(&Time::UtcTimestamp(1_709_164_800), false),
        "29 febrero 2024"
    );
    let abbreviated = Chart::new(ChartOptions {
        locale: ChartLocale::EnUs,
        date_format: Some("MMM dd, yy".to_owned()),
        ..ChartOptions::default()
    });
    assert_eq!(
        abbreviated.format_time_label(&Time::UtcTimestamp(1_709_164_800), false),
        "Feb 29, 24"
    );
}

#[test]
fn custom_time_formatter_overrides_locale_and_date_pattern_for_crosshair_only() {
    let chart = Chart::new(ChartOptions {
        locale: ChartLocale::EsAr,
        date_format: Some("dd MMMM yyyy".to_owned()),
        time_formatter: Some(custom_time_formatter),
        ..ChartOptions::default()
    });
    let time = Time::UtcTimestamp(1_709_164_800);

    assert_eq!(chart.format_time_label(&time, false), "custom:1709164800");
    assert_eq!(chart.format_time_label(&time, true), "custom:1709164800");

    let same_formatter = ChartOptions {
        time_formatter: Some(custom_time_formatter),
        ..ChartOptions::default()
    };
    let different_formatter = ChartOptions {
        time_formatter: Some(alternate_time_formatter),
        ..ChartOptions::default()
    };
    assert_eq!(
        same_formatter,
        ChartOptions {
            time_formatter: Some(custom_time_formatter),
            ..ChartOptions::default()
        }
    );
    assert_ne!(same_formatter, different_formatter);
}

#[test]
fn shared_price_scale_uses_first_visible_series_formatter_override() {
    let mut chart = Chart::new(ChartOptions::default());
    let pane = chart.pane_ids()[0];
    let first = chart.add_series(SeriesKind::Line);
    let second = chart.add_series(SeriesKind::Line);
    let first_format = PriceFormat {
        kind: PriceFormatKind::Custom,
        formatter: Some(series_price_formatter),
        ..PriceFormat::default()
    };
    let second_format = PriceFormat {
        kind: PriceFormatKind::Custom,
        formatter: Some(alternate_series_price_formatter),
        ..PriceFormat::default()
    };
    chart
        .apply_series_options(
            first,
            SeriesOptions {
                price_format: Some(first_format),
                ..SeriesOptions::default()
            },
        )
        .unwrap();
    chart
        .apply_series_options(
            second,
            SeriesOptions {
                price_format: Some(second_format),
                ..SeriesOptions::default()
            },
        )
        .unwrap();

    let fallback = PriceFormat {
        precision: Some(3),
        ..PriceFormat::default()
    };
    assert_eq!(
        chart.resolved_price_format(pane, "right", fallback),
        first_format
    );

    let mut hidden_first = chart.series(first).unwrap().options().clone();
    hidden_first.visible = false;
    chart.apply_series_options(first, hidden_first).unwrap();
    assert_eq!(
        chart.resolved_price_format(pane, "right", fallback),
        second_format
    );

    let mut visible_without_override = chart.series(second).unwrap().options().clone();
    visible_without_override.price_format = None;
    chart
        .apply_series_options(second, visible_without_override)
        .unwrap();
    assert_eq!(
        chart.resolved_price_format(pane, "right", fallback),
        fallback
    );
}

#[test]
fn price_scale_options_are_persistent_and_isolated_by_pane_and_id() {
    let mut chart = Chart::new(ChartOptions::default());
    let main = chart.pane_ids()[0];
    let secondary = chart.create_pane(PaneOptions::default()).unwrap();
    let options = PriceScaleOptions {
        mode: PriceScaleMode::Percentage,
        base_value: 100.0,
        invert_scale: true,
        ..PriceScaleOptions::default()
    };
    assert_eq!(
        chart.apply_price_scale_options(main, "left", options),
        Ok(PriceScaleOptions::default())
    );
    assert_eq!(chart.price_scale_options(main, "left"), Some(options));
    assert_eq!(
        chart.price_scale_options(main, "right"),
        Some(PriceScaleOptions::default())
    );
    assert_eq!(
        chart.price_scale_options(secondary, "left"),
        Some(PriceScaleOptions::default())
    );
    assert_eq!(
        chart.apply_price_scale_options(
            main,
            "left",
            PriceScaleOptions {
                mode: PriceScaleMode::Logarithmic,
                base_value: f64::NAN,
                ..PriceScaleOptions::default()
            }
        ),
        Err(ChartError::InvalidPriceScaleOptions)
    );
    assert_eq!(chart.price_scale_options(main, "left"), Some(options));
}

#[test]
fn named_scales_keep_independent_axis_positions_and_hidden_scales_are_omitted() {
    let mut chart = Chart::new(ChartOptions::default());
    let pane = chart.pane_ids()[0];
    let left = chart.add_series(SeriesKind::Line);
    let right = chart.add_series(SeriesKind::Line);
    chart
        .apply_series_options(
            left,
            SeriesOptions {
                visible: true,
                price_scale_id: String::from("left-custom"),
                ..SeriesOptions::default()
            },
        )
        .unwrap();
    chart
        .apply_series_options(
            right,
            SeriesOptions {
                visible: true,
                price_scale_id: String::from("right-custom"),
                ..SeriesOptions::default()
            },
        )
        .unwrap();
    let left_options = PriceScaleOptions {
        position: PriceScalePosition::Left,
        ..PriceScaleOptions::default()
    };
    chart
        .apply_price_scale_options(pane, "left-custom", left_options)
        .unwrap();
    assert_eq!(
        chart.price_scale_position(pane, "left-custom"),
        Some(PriceScalePosition::Left)
    );
    assert_eq!(
        chart.price_scale_position(pane, "right-custom"),
        Some(PriceScalePosition::Right)
    );
    assert_eq!(
        chart.price_scale_ids_in_pane(pane),
        vec![String::from("left-custom"), String::from("right-custom")]
    );

    chart
        .apply_price_scale_options(
            pane,
            "left-custom",
            PriceScaleOptions {
                visible: false,
                ..left_options
            },
        )
        .unwrap();
    assert_eq!(chart.price_scale_position(pane, "left-custom"), None);
    assert_eq!(
        chart.price_scale_ids_in_pane(pane),
        vec![String::from("right-custom")]
    );
}

#[test]
fn manual_price_scale_range_is_used_when_autoscale_is_disabled() {
    let mut chart = Chart::new(ChartOptions::default());
    let pane = chart.pane_ids()[0];
    let series = chart.add_series(SeriesKind::Line);
    chart
        .set_data(
            series,
            vec![
                SeriesData::Line(LineData {
                    time: Time::UtcTimestamp(1),
                    value: 50.0,
                }),
                SeriesData::Line(LineData {
                    time: Time::UtcTimestamp(2),
                    value: 60.0,
                }),
            ],
        )
        .unwrap();
    let options = PriceScaleOptions {
        auto_scale: false,
        visible_range: Some(PriceRange::new(0.0, 100.0).unwrap()),
        ..PriceScaleOptions::default()
    };
    chart
        .apply_price_scale_options(pane, "right", options)
        .unwrap();
    let scale = chart
        .configured_price_scale_for(pane, "right", 200.0)
        .unwrap();
    assert_eq!(scale.visible_range(), PriceRange::new(0.0, 100.0).unwrap());
    chart
        .apply_price_scale_options(
            pane,
            "right",
            PriceScaleOptions {
                visible: false,
                ..options
            },
        )
        .unwrap();
    assert!(
        chart
            .configured_price_scale_for(pane, "right", 200.0)
            .is_none()
    );
}

#[test]
fn chart_time_lookup_uses_global_union_across_sparse_series_and_panes() {
    let mut chart = Chart::new(ChartOptions::default());
    let main = chart.pane_ids()[0];
    let lower = chart.create_pane(PaneOptions::default()).unwrap();
    let first = chart.add_series(SeriesKind::Line);
    let sparse = chart.add_series_to_pane(SeriesKind::Line, lower).unwrap();
    chart
        .set_data(
            first,
            [10_i64, 30]
                .into_iter()
                .map(|time| {
                    SeriesData::Line(LineData {
                        time: Time::UtcTimestamp(time),
                        value: time as f64,
                    })
                })
                .collect(),
        )
        .unwrap();
    chart
        .set_data(
            sparse,
            vec![SeriesData::Line(LineData {
                time: Time::UtcTimestamp(20),
                value: 20.0,
            })],
        )
        .unwrap();
    chart
        .apply_series_options(
            sparse,
            SeriesOptions {
                visible: false,
                ..SeriesOptions::default()
            },
        )
        .unwrap();

    assert_eq!(
        chart.time_at_logical_index(0.0),
        Some(&Time::UtcTimestamp(10))
    );
    assert_eq!(
        chart.time_at_logical_index(0.6),
        Some(&Time::UtcTimestamp(20))
    );
    assert_eq!(
        chart.time_at_logical_index(1.6),
        Some(&Time::UtcTimestamp(30))
    );
    assert_eq!(
        chart.time_at_logical_index(-20.0),
        Some(&Time::UtcTimestamp(10))
    );
    assert_eq!(
        chart.time_at_logical_index(20.0),
        Some(&Time::UtcTimestamp(30))
    );
    assert!(chart.time_at_logical_index(f64::NAN).is_none());
    assert_eq!(chart.pane_ids(), vec![main, lower]);
}

#[test]
fn chart_options_validate_dimensions_and_preserve_previous_configuration() {
    let invalid_options = [
        ChartOptions {
            date_format: Some("   ".to_owned()),
            ..ChartOptions::default()
        },
        ChartOptions {
            width: f64::NAN,
            height: 100.0,
            auto_size: true,
            ..ChartOptions::default()
        },
        ChartOptions {
            width: 100.0,
            height: f64::INFINITY,
            auto_size: true,
            ..ChartOptions::default()
        },
        ChartOptions {
            width: -1.0,
            height: 100.0,
            auto_size: true,
            ..ChartOptions::default()
        },
        ChartOptions {
            width: 0.0,
            height: 100.0,
            auto_size: false,
            ..ChartOptions::default()
        },
        ChartOptions {
            width: 100.0,
            height: 0.0,
            auto_size: false,
            ..ChartOptions::default()
        },
    ];

    for options in invalid_options {
        assert!(matches!(
            Chart::try_new(options),
            Err(ChartError::InvalidChartOptions)
        ));
    }

    let mut chart = Chart::new(ChartOptions::default());
    let previous = chart.options().clone();
    assert_eq!(
        chart.try_apply_options(ChartOptions {
            width: 800.0,
            height: f64::NAN,
            auto_size: false,
            ..ChartOptions::default()
        }),
        Err(ChartError::InvalidChartOptions)
    );
    assert_eq!(chart.options(), &previous);

    let applied = ChartOptions {
        width: 800.0,
        height: 600.0,
        auto_size: false,
        ..ChartOptions::default()
    };
    assert_eq!(chart.try_apply_options(applied.clone()), Ok(previous));
    assert_eq!(chart.options(), &applied);
}

#[test]
fn series_identifier_exhaustion_fails_without_mutating_chart_state() {
    let mut chart = Chart::new(ChartOptions::default());
    let pane_id = chart.pane_ids()[0];
    chart.next_series_id = u64::MAX;

    assert_eq!(
        chart.add_series_to_pane(SeriesKind::Line, pane_id),
        Err(ChartError::SeriesIdExhausted)
    );
    assert!(chart.series_ids().is_empty());
    assert!(chart.pane(pane_id).unwrap().series_ids().is_empty());
    assert_eq!(chart.next_series_id, u64::MAX);
}

#[test]
fn pane_identifier_exhaustion_does_not_mutate_chart() {
    let mut chart = Chart::new(ChartOptions::default());
    chart.next_pane_id = u64::MAX;
    let existing_panes = chart.pane_ids();

    assert_eq!(
        chart.create_pane(PaneOptions::default()),
        Err(ChartError::PaneIdExhausted)
    );
    assert_eq!(chart.pane_ids(), existing_panes);
    assert_eq!(chart.next_pane_id, u64::MAX);
}

#[test]
fn chart_starts_with_one_default_pane_and_add_series_uses_it() {
    let mut chart = Chart::new(ChartOptions::default());
    let pane_id = chart.pane_ids()[0];
    assert_eq!(
        chart.pane(pane_id).unwrap().options(),
        PaneOptions::default()
    );
    let series_id = chart.add_series(SeriesKind::Line);
    assert_eq!(chart.pane(pane_id).unwrap().series_ids(), &[series_id]);
    assert_eq!(
        chart.series(series_id).unwrap().options(),
        &SeriesOptions::default()
    );
}

#[test]
fn creates_panes_assigns_and_moves_series_without_losing_data() {
    let mut chart = Chart::new(ChartOptions::default());
    let main = chart.pane_ids()[0];
    let lower = chart
        .create_pane(PaneOptions {
            stretch_factor: 2.0,
            visible: true,
        })
        .unwrap();
    let series_id = chart.add_series(SeriesKind::Candlestick);
    chart.update(series_id, candle(10, 11.0)).unwrap();
    chart.move_series_to_pane(series_id, lower).unwrap();
    assert!(chart.pane(main).unwrap().series_ids().is_empty());
    assert_eq!(chart.pane(lower).unwrap().series_ids(), &[series_id]);
    assert_eq!(chart.series(series_id).unwrap().data(), &[candle(10, 11.0)]);

    // Moving to the current pane is idempotent and never duplicates membership.
    chart.move_series_to_pane(series_id, lower).unwrap();
    assert_eq!(chart.pane(lower).unwrap().series_ids(), &[series_id]);

    chart.move_series_to_pane(series_id, main).unwrap();
    assert_eq!(chart.pane(lower).unwrap().series_ids(), &[]);
    assert_eq!(chart.pane(main).unwrap().series_ids(), &[series_id]);
    assert_eq!(chart.series(series_id).unwrap().data(), &[candle(10, 11.0)]);
}

#[test]
fn pane_layouts_follow_stretch_and_exclude_hidden_panes() {
    let mut chart = Chart::new(ChartOptions::default());
    let main = chart.pane_ids()[0];
    let lower = chart
        .create_pane(PaneOptions {
            stretch_factor: 2.0,
            visible: true,
        })
        .unwrap();
    let hidden = chart
        .create_pane(PaneOptions {
            stretch_factor: 5.0,
            visible: false,
        })
        .unwrap();
    let plot = Rect::new(0.0, 0.0, 300.0, 210.0).unwrap();
    let layouts = chart.pane_layouts(plot, 10.0).unwrap();
    assert_eq!(layouts.len(), 2);
    assert_eq!(layouts[0].pane_id, main);
    assert_eq!(layouts[1].pane_id, lower);
    assert!((layouts[0].bounds.height - 200.0 / 3.0).abs() < 1e-10);
    assert!((layouts[1].bounds.height - 400.0 / 3.0).abs() < 1e-10);
    assert!(layouts.iter().all(|layout| layout.pane_id != hidden));
}

#[test]
fn series_options_are_independent_and_validated() {
    let mut chart = Chart::new(ChartOptions::default());
    let first = chart.add_series(SeriesKind::Line);
    let second = chart.add_series(SeriesKind::Line);
    let previous = chart
        .apply_series_options(
            first,
            SeriesOptions {
                visible: false,
                price_scale_id: String::from("left"),
                ..SeriesOptions::default()
            },
        )
        .unwrap();
    assert_eq!(previous, SeriesOptions::default());
    assert!(!chart.series(first).unwrap().options().visible);
    assert_eq!(
        chart.series(first).unwrap().options().price_scale_id,
        "left"
    );
    assert_eq!(
        chart.series(second).unwrap().options(),
        &SeriesOptions::default()
    );
    assert_eq!(
        chart.apply_series_options(
            first,
            SeriesOptions {
                visible: true,
                price_scale_id: String::from("  "),
                ..SeriesOptions::default()
            }
        ),
        Err(ChartError::InvalidSeriesOptions)
    );
}

#[test]
fn pane_series_and_scale_ids_preserve_render_order() {
    let mut chart = Chart::new(ChartOptions::default());
    let pane = chart.pane_ids()[0];
    let candles = chart.add_series(SeriesKind::Candlestick);
    let volume = chart.add_series(SeriesKind::Histogram);
    let overlay = chart.add_series(SeriesKind::Line);
    chart
        .apply_series_options(
            volume,
            SeriesOptions {
                visible: true,
                price_scale_id: String::from("volume"),
                ..SeriesOptions::default()
            },
        )
        .unwrap();
    chart
        .apply_series_options(
            overlay,
            SeriesOptions {
                visible: false,
                price_scale_id: String::from("left"),
                ..SeriesOptions::default()
            },
        )
        .unwrap();

    let ordered: Vec<_> = chart.series_in_pane(pane).map(ChartSeries::id).collect();
    assert_eq!(ordered, vec![candles, volume, overlay]);
    assert_eq!(
        chart.price_scale_ids_in_pane(pane),
        vec![String::from("right"), String::from("volume")]
    );
    assert!(chart.series_in_pane(PaneId::new(999)).next().is_none());

    chart
        .apply_pane_options(
            pane,
            PaneOptions {
                visible: false,
                ..PaneOptions::default()
            },
        )
        .unwrap();
    assert!(chart.series_in_pane(pane).next().is_none());
    assert!(chart.price_scale_ids_in_pane(pane).is_empty());
}

#[test]
fn autoscale_ranges_are_independent_by_pane_scale_and_visibility() {
    use crate::{HistogramData, PriceScaleMode};

    let mut chart = Chart::new(ChartOptions::default());
    let main = chart.pane_ids()[0];
    let lower = chart.create_pane(PaneOptions::default()).unwrap();
    let candles = chart.add_series(SeriesKind::Candlestick);
    let overlay = chart.add_series(SeriesKind::Line);
    let volume = chart
        .add_series_to_pane(SeriesKind::Histogram, main)
        .unwrap();
    let lower_line = chart.add_series_to_pane(SeriesKind::Line, lower).unwrap();

    chart.set_data(candles, vec![candle(1, 12.0)]).unwrap();
    chart
        .set_data(
            overlay,
            vec![SeriesData::Line(LineData {
                time: Time::UtcTimestamp(1),
                value: 15.0,
            })],
        )
        .unwrap();
    chart
        .set_data(
            volume,
            vec![SeriesData::Histogram(HistogramData {
                time: Time::UtcTimestamp(1),
                value: 9000.0,
                color: None,
            })],
        )
        .unwrap();
    chart
        .set_data(
            lower_line,
            vec![SeriesData::Line(LineData {
                time: Time::UtcTimestamp(1),
                value: 2.0,
            })],
        )
        .unwrap();

    chart
        .apply_series_options(
            volume,
            SeriesOptions {
                visible: true,
                price_scale_id: String::from("volume"),
                ..SeriesOptions::default()
            },
        )
        .unwrap();
    chart
        .apply_series_options(
            lower_line,
            SeriesOptions {
                visible: true,
                price_scale_id: String::from("right"),
                ..SeriesOptions::default()
            },
        )
        .unwrap();

    let price = chart.autoscale_price_range(main, "right").unwrap();
    assert!(price.min < 9.0 && price.max > 15.0);
    let volume_range = chart.autoscale_price_range(main, "volume").unwrap();
    assert!(volume_range.min < 9000.0 && volume_range.max > 9000.0);
    let lower_range = chart.autoscale_price_range(lower, "right").unwrap();
    assert!(lower_range.min < 2.0 && lower_range.max > 2.0);

    chart
        .apply_series_options(
            overlay,
            SeriesOptions {
                visible: false,
                price_scale_id: String::from("right"),
                ..SeriesOptions::default()
            },
        )
        .unwrap();
    let hidden_overlay_range = chart.autoscale_price_range(main, "right").unwrap();
    assert!(hidden_overlay_range.max < price.max);

    let scale = chart
        .price_scale_for(main, "volume", 100.0, PriceScaleMode::Normal, 1.0)
        .unwrap();
    assert!(scale.visible_range().min < 9000.0);
    assert!(chart.autoscale_price_range(main, "missing").is_none());
    assert!(chart.autoscale_price_range(main, "").is_none());
}

#[test]
fn hidden_series_and_hidden_scales_restore_without_losing_autoscale_data() {
    let mut chart = Chart::new(ChartOptions::default());
    let pane = chart.pane_ids()[0];
    let series = chart.add_series(SeriesKind::Line);
    chart
        .apply_series_options(
            series,
            SeriesOptions {
                price_scale_id: String::from("custom"),
                ..SeriesOptions::default()
            },
        )
        .unwrap();
    chart
        .set_data(
            series,
            vec![SeriesData::Line(LineData {
                time: Time::UtcTimestamp(1),
                value: 25.0,
            })],
        )
        .unwrap();

    let visible_range = chart.autoscale_price_range(pane, "custom").unwrap();
    assert_eq!(
        chart.price_scale_ids_in_pane(pane),
        vec![String::from("custom")]
    );

    // Hiding an axis suppresses its presentation, not the series' data range.
    chart
        .apply_price_scale_options(
            pane,
            "custom",
            PriceScaleOptions {
                visible: false,
                ..PriceScaleOptions::default()
            },
        )
        .unwrap();
    assert!(chart.price_scale_ids_in_pane(pane).is_empty());
    assert_eq!(
        chart.autoscale_price_range(pane, "custom"),
        Some(visible_range)
    );
    assert!(
        chart
            .configured_price_scale_for(pane, "custom", 120.0)
            .is_none()
    );

    // Restoring the axis exposes the same data-derived range again.
    chart
        .apply_price_scale_options(pane, "custom", PriceScaleOptions::default())
        .unwrap();
    assert_eq!(
        chart.price_scale_ids_in_pane(pane),
        vec![String::from("custom")]
    );
    assert_eq!(
        chart.autoscale_price_range(pane, "custom"),
        Some(visible_range)
    );

    // Hiding the only contributing series removes its axis and autoscale range.
    chart
        .apply_series_options(
            series,
            SeriesOptions {
                visible: false,
                price_scale_id: String::from("custom"),
                ..SeriesOptions::default()
            },
        )
        .unwrap();
    assert!(chart.price_scale_ids_in_pane(pane).is_empty());
    assert_eq!(chart.autoscale_price_range(pane, "custom"), None);

    // Showing it again restores both without reloading historical data.
    chart
        .apply_series_options(
            series,
            SeriesOptions {
                visible: true,
                price_scale_id: String::from("custom"),
                ..SeriesOptions::default()
            },
        )
        .unwrap();
    assert_eq!(
        chart.price_scale_ids_in_pane(pane),
        vec![String::from("custom")]
    );
    assert_eq!(
        chart.autoscale_price_range(pane, "custom"),
        Some(visible_range)
    );
}

#[test]
fn histogram_baseline_participates_in_historical_and_viewport_autoscale() {
    let mut chart = Chart::new(ChartOptions::default());
    let pane = chart.pane_ids()[0];
    let histogram = chart.add_series(SeriesKind::Histogram);
    chart
        .apply_series_options(
            histogram,
            SeriesOptions {
                histogram: crate::HistogramSeriesOptions {
                    base_value: 100.0,
                    ..crate::HistogramSeriesOptions::default()
                },
                ..SeriesOptions::default()
            },
        )
        .unwrap();
    chart
        .set_data(
            histogram,
            vec![
                SeriesData::Histogram(crate::HistogramData {
                    time: Time::UtcTimestamp(1),
                    value: 110.0,
                    color: None,
                }),
                SeriesData::Histogram(crate::HistogramData {
                    time: Time::UtcTimestamp(2),
                    value: 120.0,
                    color: None,
                }),
            ],
        )
        .unwrap();

    let historical = chart.autoscale_price_range(pane, "right").unwrap();
    let viewport = chart
        .autoscale_price_range_in_range(pane, "right", LogicalRange::new(0.0, 1.0).unwrap())
        .unwrap();
    assert!(historical.min < 100.0 && historical.max > 120.0);
    assert!(viewport.min < 100.0 && viewport.max > 110.0);
    assert_eq!(
        chart.apply_series_options(
            histogram,
            SeriesOptions {
                histogram: crate::HistogramSeriesOptions {
                    base_value: f64::INFINITY,
                    ..crate::HistogramSeriesOptions::default()
                },
                ..SeriesOptions::default()
            }
        ),
        Err(ChartError::InvalidSeriesOptions)
    );
}

#[test]
fn histogram_point_color_is_used_by_last_value_label_and_price_line() {
    let mut chart = Chart::new(ChartOptions::default());
    let histogram = chart.add_series(SeriesKind::Histogram);
    let point_color = crate::Color::rgb(120, 30, 90);
    chart
        .set_data(
            histogram,
            vec![SeriesData::Histogram(crate::HistogramData {
                time: Time::UtcTimestamp(1),
                value: 5.0,
                color: Some(point_color),
            })],
        )
        .unwrap();
    assert_eq!(chart.last_value_labels()[0].color, point_color);
    assert_eq!(chart.last_price_lines()[0].color, point_color);
}

#[test]
fn visible_range_autoscale_ignores_offscreen_extrema_and_respects_manual_range() {
    let mut chart = Chart::new(ChartOptions::default());
    let pane = chart.pane_ids()[0];
    let series = chart.add_series(SeriesKind::Line);
    chart
        .set_data(
            series,
            (0..5)
                .map(|index| {
                    SeriesData::Line(LineData {
                        time: Time::UtcTimestamp(index),
                        value: [10.0, 12.0, 300.0, 14.0, 16.0][index as usize],
                    })
                })
                .collect(),
        )
        .unwrap();

    let historical = chart.autoscale_price_range(pane, "right").unwrap();
    let visible = chart
        .autoscale_price_range_in_range(pane, "right", crate::LogicalRange::new(0.0, 1.0).unwrap())
        .unwrap();
    assert!(historical.max > 300.0);
    assert!(visible.max < 20.0);
    assert!(visible.min < 10.0);
    assert!(
        chart
            .autoscale_price_range_in_range(
                pane,
                "right",
                crate::LogicalRange::new(3.0, 4.0).unwrap(),
            )
            .unwrap()
            .max
            < 20.0
    );

    let manual = PriceRange::new(5.0, 25.0).unwrap();
    chart
        .apply_price_scale_options(
            pane,
            "right",
            PriceScaleOptions {
                auto_scale: false,
                visible_range: Some(manual),
                ..PriceScaleOptions::default()
            },
        )
        .unwrap();
    let scale = chart
        .configured_price_scale_for_range(
            pane,
            "right",
            200.0,
            crate::LogicalRange::new(0.0, 1.0).unwrap(),
        )
        .unwrap();
    assert_eq!(scale.visible_range(), manual);
}

#[test]
fn viewport_autoscale_uses_chart_wide_logical_time_indices_and_rejects_disjoint_ranges() {
    let mut chart = Chart::new(ChartOptions::default());
    let pane = chart.pane_ids()[0];
    let target = chart.add_series(SeriesKind::Line);
    let timeline = chart.add_series(SeriesKind::Line);
    chart
        .set_data(
            target,
            [10, 30, 50]
                .into_iter()
                .zip([10.0, 300.0, 50.0])
                .map(|(time, value)| {
                    SeriesData::Line(LineData {
                        time: Time::UtcTimestamp(time),
                        value,
                    })
                })
                .collect(),
        )
        .unwrap();
    chart
        .set_data(
            timeline,
            [20, 40]
                .into_iter()
                .map(|time| {
                    SeriesData::Line(LineData {
                        time: Time::UtcTimestamp(time),
                        value: 1.0,
                    })
                })
                .collect(),
        )
        .unwrap();

    let visible = chart
        .autoscale_price_range_in_range(pane, "right", crate::LogicalRange::new(1.0, 2.0).unwrap())
        .unwrap();
    assert!(visible.min < 300.0 && visible.max > 300.0);
    assert!(
        chart
            .autoscale_price_range_in_range(
                pane,
                "right",
                crate::LogicalRange::new(4.1, 5.0).unwrap()
            )
            .is_none()
    );
    assert!(
        chart
            .autoscale_price_range_in_range(
                pane,
                "right",
                crate::LogicalRange::new(-5.0, -1.0).unwrap(),
            )
            .is_none()
    );
}

#[test]
fn autoscale_margins_are_independent_and_configurable_per_scale() {
    let mut chart = Chart::new(ChartOptions::default());
    let pane = chart.pane_ids()[0];
    let series = chart.add_series(SeriesKind::Line);
    chart
        .set_data(
            series,
            [10.0, 30.0]
                .into_iter()
                .enumerate()
                .map(|(index, value)| {
                    SeriesData::Line(LineData {
                        time: Time::UtcTimestamp(index as i64),
                        value,
                    })
                })
                .collect(),
        )
        .unwrap();

    let mut options = PriceScaleOptions {
        auto_scale_margins: AutoScaleMargins {
            above: 0.2,
            below: 0.1,
        },
        ..PriceScaleOptions::default()
    };
    chart
        .apply_price_scale_options(pane, "right", options)
        .unwrap();
    assert_eq!(
        chart.autoscale_price_range(pane, "right"),
        PriceRange::new(8.0, 34.0)
    );
    assert_eq!(
        chart.autoscale_price_range_in_range(pane, "right", LogicalRange::new(0.0, 1.0).unwrap(),),
        PriceRange::new(8.0, 34.0)
    );

    options.auto_scale_margins.above = f64::NAN;
    assert_eq!(
        chart.apply_price_scale_options(pane, "right", options),
        Err(ChartError::InvalidPriceScaleOptions)
    );
    assert_eq!(
        chart
            .price_scale_options(pane, "right")
            .unwrap()
            .auto_scale_margins,
        AutoScaleMargins {
            above: 0.2,
            below: 0.1,
        }
    );
}

#[test]
fn pane_removal_requires_empty_pane_and_preserves_one_pane() {
    let mut chart = Chart::new(ChartOptions::default());
    let main = chart.pane_ids()[0];
    let lower = chart.create_pane(PaneOptions::default()).unwrap();
    let series = chart.add_series(SeriesKind::Line);
    assert_eq!(chart.remove_pane(main), Err(ChartError::PaneNotEmpty));
    chart.remove_series(series).unwrap();
    chart.remove_pane(lower).unwrap();
    assert_eq!(chart.remove_pane(main), Err(ChartError::LastPane));
}

#[test]
fn pane_scale_options_are_isolated_across_moves_and_removed_with_the_pane() {
    let mut chart = Chart::new(ChartOptions::default());
    let source = chart.pane_ids()[0];
    let target = chart.create_pane(PaneOptions::default()).unwrap();
    let series = chart.add_series(SeriesKind::Line);
    chart
        .set_data(
            series,
            vec![SeriesData::Line(LineData {
                time: Time::UtcTimestamp(10),
                value: 42.0,
            })],
        )
        .unwrap();
    chart
        .apply_series_options(
            series,
            SeriesOptions {
                price_scale_id: String::from("custom"),
                ..SeriesOptions::default()
            },
        )
        .unwrap();

    let source_options = PriceScaleOptions {
        auto_scale: false,
        visible_range: Some(PriceRange::new(1.0, 2.0).unwrap()),
        ..PriceScaleOptions::default()
    };
    let target_options = PriceScaleOptions {
        auto_scale: false,
        visible_range: Some(PriceRange::new(10.0, 20.0).unwrap()),
        ..PriceScaleOptions::default()
    };
    chart
        .apply_price_scale_options(source, "custom", source_options)
        .unwrap();
    chart
        .apply_price_scale_options(target, "custom", target_options)
        .unwrap();

    chart.move_series_to_pane(series, target).unwrap();
    assert_eq!(chart.pane(source).unwrap().series_ids(), &[]);
    assert_eq!(chart.pane(target).unwrap().series_ids(), &[series]);
    assert_eq!(
        chart.price_scale_options(source, "custom"),
        Some(source_options)
    );
    assert_eq!(
        chart.price_scale_options(target, "custom"),
        Some(target_options)
    );
    let target_range = chart.autoscale_price_range(target, "custom").unwrap();
    assert!(target_range.min < 42.0 && target_range.max > 42.0);
    assert_eq!(chart.autoscale_price_range(source, "custom"), None);
    let configured = chart
        .configured_price_scale_for(target, "custom", 200.0)
        .unwrap();
    assert_eq!(
        configured.visible_range(),
        target_options.visible_range.unwrap()
    );

    // Pane-owned configuration remains isolated after the series moves away.
    chart.remove_pane(source).unwrap();
    assert_eq!(chart.price_scale_options(source, "custom"), None);
    assert_eq!(
        chart.price_scale_options(target, "custom"),
        Some(target_options)
    );
}

#[test]
fn rejects_invalid_pane_options_and_unknown_targets() {
    let mut chart = Chart::new(ChartOptions::default());
    assert_eq!(
        chart.create_pane(PaneOptions {
            stretch_factor: f64::NAN,
            visible: true
        }),
        Err(ChartError::InvalidPaneOptions)
    );
    let series = chart.add_series(SeriesKind::Line);
    assert_eq!(
        chart.move_series_to_pane(series, PaneId::new(999)),
        Err(ChartError::UnknownPane)
    );
    assert_eq!(
        chart.apply_pane_options(PaneId::new(999), PaneOptions::default()),
        Err(ChartError::UnknownPane)
    );
}

#[test]
fn replaces_same_timestamp_and_appends_new_timestamp() {
    let mut chart = Chart::new(ChartOptions::default());
    let id = chart.add_series(SeriesKind::Candlestick);
    chart.update(id, candle(10, 11.0)).expect("initial point");
    chart
        .update(id, candle(10, 11.5))
        .expect("replace current candle");
    chart
        .update(id, candle(20, 12.0))
        .expect("append next candle");
    let data = chart.series(id).expect("series exists").data();
    assert_eq!(data.len(), 2);
    assert_eq!(data[0], candle(10, 11.5));
}

#[test]
fn rejects_out_of_order_history_without_replacing_existing_data() {
    let mut chart = Chart::new(ChartOptions::default());
    let id = chart.add_series(SeriesKind::Candlestick);
    chart
        .set_data(id, vec![candle(10, 11.0)])
        .expect("initial history");
    let result = chart.set_data(id, vec![candle(20, 12.0), candle(10, 11.0)]);
    assert_eq!(
        result,
        Err(ChartError::InvalidData(DataError::NonAscendingTime))
    );
    assert_eq!(chart.series(id).expect("series").data().len(), 1);
}

#[test]
fn rejects_mixed_time_representations() {
    let mut chart = Chart::new(ChartOptions::default());
    let id = chart.add_series(SeriesKind::Candlestick);
    let result = chart.set_data(
        id,
        vec![
            candle(10, 11.0),
            SeriesData::Candlestick(CandlestickData {
                time: crate::BusinessDay::new(2025, 1, 1)
                    .expect("valid date")
                    .into(),
                open: 10.0,
                high: 12.0,
                low: 9.0,
                close: 11.0,
            }),
        ],
    );
    assert_eq!(
        result,
        Err(ChartError::InvalidData(DataError::MixedTimeRepresentation))
    );
}

#[test]
fn rejects_older_incremental_updates() {
    let mut chart = Chart::new(ChartOptions::default());
    let id = chart.add_series(SeriesKind::Candlestick);
    chart.update(id, candle(20, 11.0)).expect("latest point");
    assert_eq!(
        chart.update(id, candle(10, 11.0)),
        Err(ChartError::InvalidData(DataError::UpdateOlderThanLatest))
    );
}

#[test]
fn rejects_wrong_series_type_and_non_finite_values() {
    let mut chart = Chart::new(ChartOptions::default());
    let id = chart.add_series(SeriesKind::Line);
    assert_eq!(
        chart.update(id, candle(10, 11.0)),
        Err(ChartError::SeriesTypeMismatch)
    );
    let invalid = SeriesData::Line(LineData {
        time: Time::UtcTimestamp(10),
        value: f64::NAN,
    });
    assert!(matches!(
        chart.update(id, invalid),
        Err(ChartError::InvalidData(DataError::NonFiniteValue { .. }))
    ));
}

#[test]
fn last_value_labels_respect_visibility_pane_scale_format_and_title() {
    use crate::{PriceFormat, PriceFormatKind};

    let mut chart = Chart::new(ChartOptions::default());
    let main = chart.pane_ids()[0];
    let lower = chart.create_pane(PaneOptions::default()).unwrap();
    let candles = chart.add_series(SeriesKind::Candlestick);
    let overlay = chart.add_series(SeriesKind::Line);
    let hidden = chart.add_series_to_pane(SeriesKind::Line, lower).unwrap();

    chart.set_data(candles, vec![candle(10, 11.345)]).unwrap();
    chart
        .set_data(
            overlay,
            vec![SeriesData::Line(LineData {
                time: Time::UtcTimestamp(10),
                value: 1_250.0,
            })],
        )
        .unwrap();
    chart
        .set_data(
            hidden,
            vec![SeriesData::Line(LineData {
                time: Time::UtcTimestamp(10),
                value: 7.0,
            })],
        )
        .unwrap();
    chart
        .apply_series_options(
            candles,
            SeriesOptions {
                title: String::from("BTC"),
                up_color: crate::Color::rgb(1, 2, 3),
                ..SeriesOptions::default()
            },
        )
        .unwrap();
    chart
        .apply_series_options(
            overlay,
            SeriesOptions {
                title: String::from("Volume"),
                price_scale_id: String::from("volume"),
                ..SeriesOptions::default()
            },
        )
        .unwrap();
    chart
        .apply_series_options(
            hidden,
            SeriesOptions {
                visible: false,
                ..SeriesOptions::default()
            },
        )
        .unwrap();
    chart
        .apply_price_scale_options(
            main,
            "volume",
            PriceScaleOptions {
                price_format: PriceFormat {
                    kind: PriceFormatKind::Volume,
                    ..PriceFormat::default()
                },
                ..PriceScaleOptions::default()
            },
        )
        .unwrap();

    let labels = chart.last_value_labels();
    assert_eq!(labels.len(), 2);
    assert_eq!(labels[0].pane_id, main);
    assert_eq!(labels[0].series_id, candles);
    assert_eq!(labels[0].value, 11.345);
    assert_eq!(labels[0].text, "BTC  11.35");
    assert_eq!(labels[0].color, crate::Color::rgb(1, 2, 3));
    assert_eq!(labels[1].price_scale_id, "volume");
    assert_eq!(labels[1].text, "Volume  1.25K");

    chart
        .apply_series_options(
            candles,
            SeriesOptions {
                last_value_visible: false,
                title: String::from("BTC"),
                ..SeriesOptions::default()
            },
        )
        .unwrap();
    assert_eq!(chart.last_value_labels().len(), 1);

    chart
        .apply_price_scale_options(
            main,
            "volume",
            PriceScaleOptions {
                visible: false,
                ..PriceScaleOptions::default()
            },
        )
        .unwrap();
    assert!(chart.last_value_labels().is_empty());
}

#[test]
fn relative_scale_formats_last_values_and_explicit_price_lines_consistently() {
    let mut chart = Chart::new(ChartOptions::default());
    let pane = chart.pane_ids()[0];
    let series = chart.add_series(SeriesKind::Line);
    chart
        .set_data(
            series,
            vec![
                SeriesData::Line(LineData {
                    time: Time::UtcTimestamp(1),
                    value: 100.0,
                }),
                SeriesData::Line(LineData {
                    time: Time::UtcTimestamp(2),
                    value: 105.0,
                }),
            ],
        )
        .unwrap();
    chart
        .apply_series_options(
            series,
            SeriesOptions {
                title: String::from("Index"),
                ..SeriesOptions::default()
            },
        )
        .unwrap();
    chart
        .apply_price_scale_options(
            pane,
            "right",
            PriceScaleOptions {
                mode: PriceScaleMode::Percentage,
                base_value: 100.0,
                price_format: crate::PriceFormat {
                    kind: crate::PriceFormatKind::Percent,
                    ..crate::PriceFormat::default()
                },
                ..PriceScaleOptions::default()
            },
        )
        .unwrap();
    chart
        .create_price_line(
            series,
            PriceLineOptions {
                price: 107.5,
                ..PriceLineOptions::default()
            },
        )
        .unwrap();

    assert_eq!(chart.last_value_labels()[0].text, "Index  5.00%");
    assert_eq!(chart.price_lines()[0].formatted_price, "7.50%");

    chart
        .apply_price_scale_options(
            pane,
            "right",
            PriceScaleOptions {
                mode: PriceScaleMode::IndexedTo100,
                base_value: 100.0,
                ..PriceScaleOptions::default()
            },
        )
        .unwrap();
    assert_eq!(chart.last_value_labels()[0].text, "Index  105.00");
    assert_eq!(chart.price_lines()[0].formatted_price, "107.50");
}

#[test]
fn relative_scale_labels_and_price_lines_use_the_visible_viewport_reference() {
    let mut chart = Chart::new(ChartOptions::default());
    let pane = chart.pane_ids()[0];
    let series = chart.add_series(SeriesKind::Line);
    chart
        .set_data(
            series,
            vec![
                SeriesData::Line(LineData {
                    time: Time::UtcTimestamp(1),
                    value: 100.0,
                }),
                SeriesData::Line(LineData {
                    time: Time::UtcTimestamp(2),
                    value: 105.0,
                }),
                SeriesData::Line(LineData {
                    time: Time::UtcTimestamp(3),
                    value: 110.0,
                }),
            ],
        )
        .unwrap();
    chart
        .apply_price_scale_options(
            pane,
            "right",
            PriceScaleOptions {
                mode: PriceScaleMode::Percentage,
                base_value: 100.0,
                price_format: crate::PriceFormat {
                    kind: crate::PriceFormatKind::Percent,
                    ..crate::PriceFormat::default()
                },
                ..PriceScaleOptions::default()
            },
        )
        .unwrap();
    chart
        .create_price_line(
            series,
            PriceLineOptions {
                price: 110.0,
                ..PriceLineOptions::default()
            },
        )
        .unwrap();

    let viewport = LogicalRange::new(1.0, 2.0).unwrap();
    assert_eq!(chart.last_value_labels()[0].text, "10.00%");
    assert_eq!(chart.price_lines()[0].formatted_price, "10.00%");
    assert_eq!(chart.last_value_labels_in_range(viewport)[0].text, "4.76%");
    assert_eq!(
        chart.price_lines_in_range(viewport)[0].formatted_price,
        "4.76%"
    );
    assert_eq!(chart.base_lines_in_range(viewport)[0].value, 105.0);

    let scale = chart
        .price_scale_with_range(
            pane,
            "right",
            240.0,
            PriceRange::new(100.0, 110.0).unwrap(),
            viewport,
        )
        .unwrap();
    let baseline_y = scale.price_to_coordinate(105.0).unwrap();
    assert!((baseline_y - 120.0).abs() < 1.0);

    chart
        .apply_price_scale_options(
            pane,
            "right",
            PriceScaleOptions {
                mode: PriceScaleMode::IndexedTo100,
                base_value: 100.0,
                ..PriceScaleOptions::default()
            },
        )
        .unwrap();
    assert_eq!(chart.last_value_labels_in_range(viewport)[0].text, "104.76");
    assert_eq!(
        chart.price_lines_in_range(viewport)[0].formatted_price,
        "104.76"
    );
}

#[test]
fn relative_viewport_reference_uses_normalized_indices_across_time_variants() {
    let mut chart = Chart::new(ChartOptions::default());
    let pane = chart.pane_ids()[0];
    let timestamp_series = chart.add_series(SeriesKind::Line);
    let calendar_series = chart.add_series(SeriesKind::Line);
    chart
        .set_data(
            timestamp_series,
            vec![SeriesData::Line(LineData {
                time: Time::UtcTimestamp(1_704_067_200),
                value: 100.0,
            })],
        )
        .unwrap();
    chart
        .set_data(
            calendar_series,
            vec![SeriesData::Line(LineData {
                time: Time::String("2024-01-02".to_owned()),
                value: 105.0,
            })],
        )
        .unwrap();
    chart
        .apply_price_scale_options(
            pane,
            "right",
            PriceScaleOptions {
                mode: PriceScaleMode::Percentage,
                price_format: crate::PriceFormat {
                    kind: crate::PriceFormatKind::Percent,
                    ..crate::PriceFormat::default()
                },
                ..PriceScaleOptions::default()
            },
        )
        .unwrap();
    chart
        .create_price_line(
            timestamp_series,
            PriceLineOptions {
                price: 110.0,
                ..PriceLineOptions::default()
            },
        )
        .unwrap();

    let viewport = LogicalRange::new(1.0, 2.0).unwrap();
    let labels = chart.last_value_labels_in_range(viewport);
    assert_eq!(labels.len(), 2);
    assert_eq!(labels[0].text, "-4.76%");
    assert_eq!(labels[1].text, "0.00%");
    assert_eq!(
        chart.price_lines_in_range(viewport)[0].formatted_price,
        "4.76%"
    );
}

#[test]
fn last_price_lines_resolve_visibility_directional_colors_and_style_per_series() {
    let mut chart = Chart::new(ChartOptions::default());
    let pane = chart.pane_ids()[0];
    let rising = chart.add_series(SeriesKind::Candlestick);
    let falling = chart.add_series(SeriesKind::Candlestick);
    chart.set_data(rising, vec![candle(10, 11.5)]).unwrap();
    chart.set_data(falling, vec![candle(10, 9.5)]).unwrap();
    let rising_options = SeriesOptions {
        up_color: crate::Color::rgb(1, 2, 3),
        price_line_color: Some(crate::Color::rgb(4, 5, 6)),
        price_line_width: 2.5,
        price_line_style: crate::LineStyle::Dashed,
        ..SeriesOptions::default()
    };
    chart.apply_series_options(rising, rising_options).unwrap();
    chart
        .apply_series_options(
            falling,
            SeriesOptions {
                price_line_visible: false,
                ..SeriesOptions::default()
            },
        )
        .unwrap();

    let lines = chart.last_price_lines();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].series_id, rising);
    assert_eq!(lines[0].pane_id, pane);
    assert_eq!(lines[0].value, 11.5);
    assert_eq!(lines[0].color, crate::Color::rgb(4, 5, 6));
    assert_eq!(lines[0].width, 2.5);
    assert_eq!(lines[0].style, crate::LineStyle::Dashed);

    chart
        .apply_series_options(
            rising,
            SeriesOptions {
                visible: false,
                ..SeriesOptions::default()
            },
        )
        .unwrap();
    assert!(chart.last_price_lines().is_empty());
}

#[test]
fn price_line_identifier_exhaustion_does_not_mutate_chart() {
    let mut chart = Chart::new(ChartOptions::default());
    let series = chart.add_series(SeriesKind::Line);
    chart.next_price_line_id = u64::MAX;

    assert_eq!(
        chart.create_price_line(series, crate::PriceLineOptions::default()),
        Err(ChartError::PriceLineIdExhausted)
    );
    assert!(chart.price_lines().is_empty());
    assert_eq!(chart.next_price_line_id, u64::MAX);
}

#[test]
fn explicit_price_lines_have_independent_lifecycle_and_follow_series_pane_and_scale() {
    use crate::{LineStyle, PriceLineOptions};

    let mut chart = Chart::new(ChartOptions::default());
    let main = chart.pane_ids()[0];
    let lower = chart.create_pane(PaneOptions::default()).unwrap();
    let series = chart.add_series(SeriesKind::Line);
    chart.move_series_to_pane(series, lower).unwrap();
    chart
        .apply_series_options(
            series,
            SeriesOptions {
                price_scale_id: String::from("overlay"),
                price_line_visible: false,
                ..SeriesOptions::default()
            },
        )
        .unwrap();
    chart
        .apply_price_scale_options(
            lower,
            "overlay",
            crate::PriceScaleOptions {
                price_format: crate::PriceFormat {
                    precision: Some(3),
                    min_move: 0.001,
                    ..crate::PriceFormat::default()
                },
                ..crate::PriceScaleOptions::default()
            },
        )
        .unwrap();

    let id = chart
        .create_price_line(
            series,
            PriceLineOptions {
                price: 123.45,
                color: crate::Color::rgb(7, 8, 9),
                line_width: 12.0,
                line_style: LineStyle::Dotted,
                title: String::from("Support"),
                line_visible: true,
                axis_label_visible: true,
                price_label_visible: false,
            },
        )
        .unwrap();
    let lines = chart.price_lines();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].id, id);
    assert_eq!(lines[0].pane_id, lower);
    assert_eq!(lines[0].price_scale_id, "overlay");
    assert_eq!(lines[0].options.price, 123.45);
    assert_eq!(lines[0].options.title, "Support");
    assert_eq!(lines[0].formatted_price, "123.450");
    assert!(!lines[0].options.price_label_visible);
    let hit_scale =
        crate::PriceScale::new(crate::PriceRange::new(100.0, 150.0).unwrap(), 200.0).unwrap();
    let line_y = hit_scale.price_to_coordinate(123.45).unwrap();
    assert_eq!(
        chart.hit_test_price_line(lower, "overlay", line_y, hit_scale, 5.0),
        Some(id)
    );
    assert_eq!(
        chart.hit_test_price_line(lower, "overlay", line_y + 7.0, hit_scale, 5.0),
        Some(id),
        "thicker strokes expand their hit target"
    );
    assert_eq!(
        chart.hit_test_price_line(lower, "overlay", line_y + 20.0, hit_scale, 5.0),
        None
    );
    chart.move_price_line(id, 125.0).unwrap();
    assert_eq!(chart.price_lines()[0].options.price, 125.0);
    assert_eq!(
        chart.move_price_line(id, f64::NAN),
        Err(ChartError::InvalidPriceLineOptions)
    );
    assert_eq!(chart.price_lines()[0].options.price, 125.0);
    chart
        .apply_price_scale_options(
            lower,
            "overlay",
            crate::PriceScaleOptions {
                position: crate::PriceScalePosition::None,
                ..crate::PriceScaleOptions::default()
            },
        )
        .unwrap();
    assert_eq!(
        chart.price_lines().len(),
        1,
        "axis-less scales still render plot lines"
    );
    assert!(chart.last_price_lines().is_empty());

    let previous = chart
        .apply_price_line_options(
            id,
            PriceLineOptions {
                price: 130.0,
                line_visible: false,
                ..PriceLineOptions::default()
            },
        )
        .unwrap();
    assert_eq!(previous.price, 125.0);
    assert_eq!(chart.price_lines()[0].options.price, 130.0);

    assert_eq!(
        chart.apply_price_line_options(
            id,
            PriceLineOptions {
                price: f64::NAN,
                ..PriceLineOptions::default()
            }
        ),
        Err(ChartError::InvalidPriceLineOptions)
    );
    assert_eq!(chart.price_lines()[0].options.price, 130.0);

    chart.remove_series(series).unwrap();
    assert!(chart.price_lines().is_empty());
    assert_eq!(
        chart.remove_price_line(id),
        Err(ChartError::UnknownPriceLine)
    );
    assert!(chart.pane(main).is_some());
}

#[test]
fn common_series_options_preserve_last_value_price_line_and_title_settings() {
    let mut chart = Chart::new(ChartOptions::default());
    let id = chart.add_series(SeriesKind::Line);
    let options = SeriesOptions {
        last_value_visible: false,
        price_line_visible: false,
        title: String::from("Reference"),
        ..SeriesOptions::default()
    };

    let previous = chart
        .apply_series_options(id, options.clone())
        .expect("valid common series options");

    assert!(previous.last_value_visible);
    assert!(previous.price_line_visible);
    assert!(previous.title.is_empty());
    assert_eq!(chart.series(id).unwrap().options(), &options);
}

#[test]
fn base_lines_resolve_relative_scale_reference_and_series_style() {
    let mut chart = Chart::new(ChartOptions::default());
    let main = chart.pane_ids()[0];
    let percentage = chart.add_series(SeriesKind::Line);
    let indexed = chart.add_series(SeriesKind::Candlestick);
    chart
        .apply_series_options(
            percentage,
            SeriesOptions {
                base_line_color: Some(crate::Color::rgb(1, 2, 3)),
                base_line_width: 2.5,
                base_line_style: crate::LineStyle::Dashed,
                ..SeriesOptions::default()
            },
        )
        .unwrap();
    chart
        .apply_series_options(
            indexed,
            SeriesOptions {
                price_scale_id: String::from("indexed"),
                base_line_visible: false,
                ..SeriesOptions::default()
            },
        )
        .unwrap();
    chart
        .apply_price_scale_options(
            main,
            "right",
            crate::PriceScaleOptions {
                mode: crate::PriceScaleMode::Percentage,
                base_value: 250.0,
                ..crate::PriceScaleOptions::default()
            },
        )
        .unwrap();
    chart
        .apply_price_scale_options(
            main,
            "indexed",
            crate::PriceScaleOptions {
                mode: crate::PriceScaleMode::IndexedTo100,
                base_value: 40.0,
                ..crate::PriceScaleOptions::default()
            },
        )
        .unwrap();

    let lines = chart.base_lines();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].series_id, percentage);
    assert_eq!(lines[0].pane_id, main);
    assert_eq!(lines[0].price_scale_id, "right");
    assert_eq!(lines[0].value, 250.0);
    assert_eq!(lines[0].color, crate::Color::rgb(1, 2, 3));
    assert_eq!(lines[0].width, 2.5);
    assert_eq!(lines[0].style, crate::LineStyle::Dashed);

    chart
        .apply_series_options(
            percentage,
            SeriesOptions {
                base_line_visible: false,
                ..SeriesOptions::default()
            },
        )
        .unwrap();
    assert!(chart.base_lines().is_empty());

    chart
        .apply_series_options(
            indexed,
            SeriesOptions {
                price_scale_id: String::from("indexed"),
                ..SeriesOptions::default()
            },
        )
        .unwrap();
    assert_eq!(chart.base_lines().len(), 1);
    chart
        .apply_price_scale_options(
            main,
            "indexed",
            crate::PriceScaleOptions {
                visible: false,
                mode: crate::PriceScaleMode::IndexedTo100,
                base_value: 40.0,
                ..crate::PriceScaleOptions::default()
            },
        )
        .unwrap();
    assert!(chart.base_lines().is_empty());
}

#[test]
fn chart_wide_time_index_orders_equivalent_representations_chronologically() {
    let mut chart = Chart::new(ChartOptions::default());
    let business_day_series = chart.add_series(SeriesKind::Line);
    chart
        .set_data(
            business_day_series,
            vec![SeriesData::Line(LineData {
                time: Time::BusinessDay(crate::BusinessDay::new(2024, 1, 2).unwrap()),
                value: 2.0,
            })],
        )
        .unwrap();

    let timestamp_series = chart.add_series(SeriesKind::Line);
    chart
        .set_data(
            timestamp_series,
            vec![SeriesData::Line(LineData {
                time: Time::UtcTimestamp(1_704_067_200),
                value: 1.0,
            })],
        )
        .unwrap();

    let string_series = chart.add_series(SeriesKind::Line);
    chart
        .set_data(
            string_series,
            vec![SeriesData::Line(LineData {
                time: Time::String("2024-01-02".to_owned()),
                value: 3.0,
            })],
        )
        .unwrap();

    assert_eq!(
        chart.time_at_logical_index(0.0),
        Some(&Time::UtcTimestamp(1_704_067_200))
    );
    assert_eq!(
        chart.logical_indices_for_series(timestamp_series),
        Some(vec![0])
    );
    assert_eq!(
        chart.logical_indices_for_series(business_day_series),
        Some(vec![1])
    );
    assert_eq!(
        chart.logical_indices_for_series(string_series),
        Some(vec![1])
    );
    assert_eq!(chart.time_points.len(), 2);
}

#[test]
fn replacing_and_clearing_series_data_rebuilds_the_shared_time_index() {
    let mut chart = Chart::new(ChartOptions::default());
    let first = chart.add_series(SeriesKind::Line);
    let second = chart.add_series(SeriesKind::Line);
    let point = |time, value| {
        SeriesData::Line(LineData {
            time: Time::UtcTimestamp(time),
            value,
        })
    };

    chart
        .set_data(first, vec![point(10, 1.0), point(20, 2.0)])
        .unwrap();
    chart
        .set_data(second, vec![point(15, 3.0), point(30, 4.0)])
        .unwrap();
    assert_eq!(
        chart.time_points,
        vec![
            Time::UtcTimestamp(10),
            Time::UtcTimestamp(15),
            Time::UtcTimestamp(20),
            Time::UtcTimestamp(30),
        ]
    );

    // Replacing history removes only timestamps no longer contributed by any series.
    chart.set_data(first, vec![point(40, 5.0)]).unwrap();
    assert_eq!(
        chart.time_points,
        vec![
            Time::UtcTimestamp(15),
            Time::UtcTimestamp(30),
            Time::UtcTimestamp(40),
        ]
    );
    assert_eq!(chart.logical_indices_for_series(second), Some(vec![0, 1]));
    assert_eq!(chart.logical_indices_for_series(first), Some(vec![2]));

    // An empty replacement is valid and removes the series' orphaned time keys.
    chart.set_data(first, Vec::new()).unwrap();
    assert_eq!(
        chart.time_points,
        vec![Time::UtcTimestamp(15), Time::UtcTimestamp(30)]
    );
    assert_eq!(chart.logical_indices_for_series(first), Some(Vec::new()));
    assert_eq!(chart.logical_indices_for_series(second), Some(vec![0, 1]));
    assert_eq!(
        chart.time_at_logical_index(1.0),
        Some(&Time::UtcTimestamp(30))
    );

    // Replacing the latest point preserves its slot; appending adds one union key.
    chart.update(second, point(30, 4.5)).unwrap();
    assert_eq!(
        chart.time_points,
        vec![Time::UtcTimestamp(15), Time::UtcTimestamp(30)]
    );
    chart.update(second, point(40, 5.0)).unwrap();
    assert_eq!(
        chart.time_points,
        vec![
            Time::UtcTimestamp(15),
            Time::UtcTimestamp(30),
            Time::UtcTimestamp(40)
        ]
    );

    // Removing the final contributor clears the union without leaving stale keys.
    chart.remove_series(second).unwrap();
    assert!(chart.time_points.is_empty());
    assert!(chart.series(second).is_none());
}

#[test]
fn invalid_iso_time_is_rejected_atomically() {
    let mut chart = Chart::new(ChartOptions::default());
    let id = chart.add_series(SeriesKind::Line);
    let valid = SeriesData::Line(LineData {
        time: Time::String("2024-01-01".to_owned()),
        value: 1.0,
    });
    chart.set_data(id, vec![valid.clone()]).unwrap();

    assert_eq!(
        chart.set_data(
            id,
            vec![SeriesData::Line(LineData {
                time: Time::String("2024-2-01".to_owned()),
                value: 2.0,
            })],
        ),
        Err(ChartError::InvalidData(crate::DataError::InvalidTime))
    );
    assert_eq!(chart.series(id).unwrap().data(), &[valid]);
}

#[test]
fn whitespace_updates_preserve_time_and_leave_last_numeric_value_unchanged() {
    let mut chart = Chart::new(ChartOptions::default());
    let pane = chart.pane_ids()[0];
    let id = chart.add_series(SeriesKind::Line);
    chart
        .set_data(
            id,
            vec![
                SeriesData::Line(LineData {
                    time: Time::UtcTimestamp(10),
                    value: 5.0,
                }),
                SeriesData::Whitespace(Time::UtcTimestamp(20)),
            ],
        )
        .unwrap();

    assert_eq!(chart.logical_indices_for_series(id), Some(vec![0, 1]));
    let label = chart.last_value_labels().pop().unwrap();
    assert_eq!(label.value, 5.0);
    let range = chart.autoscale_price_range(pane, "right").unwrap();
    assert!(range.min < 5.0 && range.max > 5.0);

    chart
        .update(id, SeriesData::Whitespace(Time::UtcTimestamp(30)))
        .unwrap();
    assert_eq!(chart.series(id).unwrap().data().len(), 3);
    assert_eq!(chart.last_value_labels()[0].value, 5.0);
    assert_eq!(chart.logical_indices_for_series(id), Some(vec![0, 1, 2]));

    chart
        .update(
            id,
            SeriesData::Line(LineData {
                time: Time::UtcTimestamp(30),
                value: 9.0,
            }),
        )
        .unwrap();
    assert_eq!(chart.series(id).unwrap().data().len(), 3);
    assert_eq!(chart.last_value_labels()[0].value, 9.0);
    let range = chart.autoscale_price_range(pane, "right").unwrap();
    assert!(range.min < 5.0 && range.max > 9.0);
}

#[test]
fn relative_scale_base_tracks_the_first_value_in_the_selected_viewport() {
    let mut chart = Chart::new(ChartOptions::default());
    let pane = chart.pane_ids()[0];
    let series = chart.add_series(SeriesKind::Line);
    chart
        .set_data(
            series,
            [100.0, 110.0, 200.0, 220.0]
                .into_iter()
                .enumerate()
                .map(|(index, value)| {
                    SeriesData::Line(LineData {
                        time: Time::UtcTimestamp(index as i64),
                        value,
                    })
                })
                .collect(),
        )
        .unwrap();
    chart
        .apply_price_scale_options(
            pane,
            "right",
            PriceScaleOptions {
                mode: PriceScaleMode::Percentage,
                base_value: 999.0,
                ..PriceScaleOptions::default()
            },
        )
        .unwrap();

    let historical = chart
        .configured_price_scale_for(pane, "right", 200.0)
        .unwrap();
    assert_eq!(historical.base_value(), 100.0);

    let early_view = chart
        .configured_price_scale_for_range(
            pane,
            "right",
            200.0,
            LogicalRange::new(0.0, 1.0).unwrap(),
        )
        .unwrap();
    assert_eq!(early_view.base_value(), 100.0);

    let later_view = chart
        .configured_price_scale_for_range(
            pane,
            "right",
            200.0,
            LogicalRange::new(2.0, 3.0).unwrap(),
        )
        .unwrap();
    assert_eq!(later_view.base_value(), 200.0);
    assert_eq!(historical.base_value(), 100.0);
}
