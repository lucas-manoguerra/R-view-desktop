mod app;

use app::RViewApp;
use cpui::Options;

fn main() -> Result<(), cpui::Error> {
    let options = Options::new("R-view-desktop")
        .size(1080, 680)
        .min_size(960, 600)
        .centered();

    cpui::run(options, RViewApp::default())
}
