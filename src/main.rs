mod app;

use cpui::Options;
use app::RViewApp;

fn main() -> Result<(), cpui::Error> {
    let options = Options::new("R-view-desktop")
        .size(1440, 900)
        .min_size(960, 600)
        .centered();

    cpui::run(options, RViewApp::default())
}
