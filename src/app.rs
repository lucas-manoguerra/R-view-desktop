use cpui::{App, Color, Style, Ui};

const DRAW_TOOLS_WIDTH: u32 = 40;
const SIDEBAR_WIDTH: u32 = 280;
const RIGHT_TOOLBAR_WIDTH: u32 = 48;
const HEADER_HEIGHT: u32 = 56;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Watchlist {
    name: String,
    symbols: Vec<String>,
}

#[derive(Debug)]
pub struct RViewApp {
    active_symbol: String,
    active_timeframe: String,
    sidebar_open: bool,
    watchlists: Vec<Watchlist>,
    active_watchlist: usize,
}

impl Default for RViewApp {
    fn default() -> Self {
        Self {
            active_symbol: "BTCUSDT".to_owned(),
            active_timeframe: "1D".to_owned(),
            sidebar_open: false,
            watchlists: vec![Watchlist {
                name: "Main watchlist".to_owned(),
                symbols: vec![
                    "BTCUSDT".to_owned(),
                    "ETHUSDT".to_owned(),
                    "SOLUSDT".to_owned(),
                    "EURUSD".to_owned(),
                ],
            }],
            active_watchlist: 0,
        }
    }
}

impl RViewApp {
    fn header(&mut self, ui: &mut Ui<'_>) {
        ui.row()
            .w_fill()
            .h(HEADER_HEIGHT)
            .px(12)
            .gap(12)
            .border(1, Color::hex(0x30343b))
            .children(|ui| {
                ui.text("R-view");
                ui.text("⌄");
                ui.separator();
                ui.text(format!("⌕  {}", self.active_symbol));
                ui.text("◷ Recent");
                ui.separator();

                for timeframe in ["1m", "5m", "15m", "1h", "4h", "1D", "1W"] {
                    let label = if timeframe == self.active_timeframe {
                        format!("[{timeframe}]")
                    } else {
                        timeframe.to_owned()
                    };
                    if ui.button(label).clicked() {
                        self.active_timeframe = timeframe.to_owned();
                    }
                }

                ui.spacer();
                ui.text("Candles");
                ui.text("Indicators");
            });
    }

    fn draw_tools(&self, ui: &mut Ui<'_>) {
        ui.column()
            .w(DRAW_TOOLS_WIDTH)
            .h_fill()
            .gap(10)
            .p(6)
            .border(1, Color::hex(0x30343b))
            .children(|ui| {
                for glyph in ["＋", "／", "⌁", "T", "↗", "⌖"] {
                    ui.text(glyph);
                }
            });
    }

    fn chart_placeholder(&self, ui: &mut Ui<'_>) {
        ui.column().fill().p(16).gap(8).children(|ui| {
            ui.row().w_fill().gap(8).children(|ui| {
                ui.heading(&self.active_symbol);
                ui.text("·");
                ui.text("Demo workspace");
                ui.spacer();
                ui.text(&self.active_timeframe);
            });
            ui.column().fill().center().gap(8).children(|ui| {
                ui.heading("Chart area");
                ui.text("The chart engine will be integrated in a later stage.");
                ui.text(
                    "No market data is connected. Values shown in this prototype are placeholders.",
                );
            });
        });
    }

    fn watchlist_sidebar(&mut self, ui: &mut Ui<'_>) {
        ui.column()
            .w(SIDEBAR_WIDTH)
            .h_fill()
            .p(12)
            .gap(12)
            .border(1, Color::hex(0x30343b))
            .children(|ui| {
                ui.row().w_fill().gap(8).children(|ui| {
                    ui.heading("Watchlist");
                    ui.spacer();
                    ui.text("＋ Add symbol");
                    if ui.button("×").clicked() {
                        self.sidebar_open = false;
                    }
                });
                ui.text(format!(
                    "▾  {}",
                    self.watchlists[self.active_watchlist].name
                ));
                ui.row().w_fill().gap(8).children(|ui| {
                    ui.text("Symbol");
                    ui.spacer();
                    ui.text("Last");
                    ui.text("Change");
                });
                for symbol in &self.watchlists[self.active_watchlist].symbols {
                    ui.row().w_fill().gap(8).children(|ui| {
                        ui.text(symbol);
                        ui.spacer();
                        ui.text("—");
                        ui.text("—");
                    });
                }
                ui.spacer();
                ui.text("Demo data · Not real-time");
            });
    }

    fn right_toolbar(&mut self, ui: &mut Ui<'_>) {
        ui.column()
            .w(RIGHT_TOOLBAR_WIDTH)
            .h_fill()
            .p(6)
            .gap(8)
            .border(1, Color::hex(0x30343b))
            .children(|ui| {
                if ui
                    .button(if self.sidebar_open { "▣" } else { "☷" })
                    .clicked()
                {
                    self.sidebar_open = !self.sidebar_open;
                }
                ui.text("Watchlist");
            });
    }
}

impl App for RViewApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        ui.column().fill().gap(0).children(|ui| {
            self.header(ui);
            ui.row().w_fill().h_fill().gap(0).children(|ui| {
                self.draw_tools(ui);
                self.chart_placeholder(ui);
                if self.sidebar_open {
                    self.watchlist_sidebar(ui);
                }
                self.right_toolbar(ui);
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{RViewApp, Watchlist};

    #[test]
    fn starts_with_watchlist_closed_and_demo_symbols() {
        let app = RViewApp::default();

        assert!(!app.sidebar_open);
        assert_eq!(app.active_symbol, "BTCUSDT");
        assert_eq!(app.watchlists[0].symbols.len(), 4);
    }

    #[test]
    fn initial_watchlist_has_a_stable_name() {
        let app = RViewApp::default();

        assert_eq!(
            app.watchlists[app.active_watchlist],
            Watchlist {
                name: "Main watchlist".to_owned(),
                symbols: vec![
                    "BTCUSDT".to_owned(),
                    "ETHUSDT".to_owned(),
                    "SOLUSDT".to_owned(),
                    "EURUSD".to_owned(),
                ],
            }
        );
    }
}
