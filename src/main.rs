mod app;
mod chart_view;

use app::RViewApp;
use cpui::Options;
use r_view_desktop::market_data::MarketDataClient;

fn main() -> Result<(), cpui::Error> {
    let options = Options::new("R-view-desktop")
        .size(1080, 680)
        .min_size(960, 600)
        .centered();

    let market_data = MarketDataClient::start();
    cpui::run(options, RViewApp::with_market_data(market_data))
}
