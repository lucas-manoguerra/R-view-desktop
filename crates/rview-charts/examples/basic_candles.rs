//! Complete example: create a chart model and load a small candle history.

use rview_charts::{CandlestickData, Chart, ChartOptions, SeriesData, SeriesKind, Time};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut chart = Chart::new(ChartOptions::default());
    let candles = chart.add_series(SeriesKind::Candlestick);

    chart.set_data(
        candles,
        vec![
            SeriesData::Candlestick(CandlestickData {
                time: Time::UtcTimestamp(1_735_689_600),
                open: 100.0,
                high: 112.0,
                low: 98.0,
                close: 108.0,
            }),
            SeriesData::Candlestick(CandlestickData {
                time: Time::UtcTimestamp(1_735_693_200),
                open: 108.0,
                high: 115.0,
                low: 105.0,
                close: 113.0,
            }),
        ],
    )?;

    // Simulate an update to the currently forming candle.
    chart.update(
        candles,
        SeriesData::Candlestick(CandlestickData {
            time: Time::UtcTimestamp(1_735_693_200),
            open: 108.0,
            high: 117.0,
            low: 105.0,
            close: 116.0,
        }),
    )?;

    let series = chart.series(candles).ok_or("series unexpectedly missing")?;
    println!("Loaded {} candles", series.data().len());
    Ok(())
}
