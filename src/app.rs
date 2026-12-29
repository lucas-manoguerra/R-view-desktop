use cpui::{App, Color, Ui};

const DRAW_TOOLS_WIDTH: u32 = 40;
const SIDEBAR_WIDTH: u32 = 280;
const RIGHT_TOOLBAR_WIDTH: u32 = 48;
const HEADER_HEIGHT: u32 = 56;

const SYMBOLS: &[&str] = &[
    "BTCUSDT", "ETHUSDT", "SOLUSDT", "BNBUSDT", "XRPUSDT", "ADAUSDT", "EURUSD", "GBPUSD", "USDJPY",
    "AAPL", "MSFT", "NVDA", "SPY",
];
const TIMEFRAMES: &[&str] = &[
    "1m", "3m", "5m", "15m", "30m", "1h", "2h", "4h", "1D", "1W", "1M",
];
const CHART_TYPES: &[&str] = &["Candles", "Line", "Area", "Heikin Ashi", "Histogram"];

#[derive(Debug, Clone, PartialEq, Eq)]
struct Watchlist {
    name: String,
    symbols: Vec<String>,
}

#[derive(Debug)]
pub struct RViewApp {
    active_symbol: String,
    active_timeframe: String,
    active_chart_type: String,
    sidebar_open: bool,
    watchlists: Vec<Watchlist>,
    active_watchlist: usize,
    symbol_query: String,
    recent_symbols: Vec<String>,
    favorite_timeframes: Vec<String>,
    add_search_to_watchlist: bool,
    indicator_count: usize,
}

impl Default for RViewApp {
    fn default() -> Self {
        Self {
            active_symbol: "BTCUSDT".to_owned(),
            active_timeframe: "1D".to_owned(),
            active_chart_type: "Candles".to_owned(),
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
            symbol_query: String::new(),
            recent_symbols: vec!["BTCUSDT".to_owned(), "ETHUSDT".to_owned()],
            favorite_timeframes: vec![
                "1m".to_owned(),
                "5m".to_owned(),
                "15m".to_owned(),
                "1h".to_owned(),
                "4h".to_owned(),
                "1D".to_owned(),
            ],
            add_search_to_watchlist: false,
            indicator_count: 0,
        }
    }
}

impl RViewApp {
    fn remember_symbol(&mut self, symbol: &str) {
        self.recent_symbols.retain(|item| item != symbol);
        self.recent_symbols.insert(0, symbol.to_owned());
        self.recent_symbols.truncate(12);
    }

    fn choose_symbol(&mut self, symbol: &str) {
        self.active_symbol = symbol.to_owned();
        self.remember_symbol(symbol);
    }

    fn header(&mut self, ui: &mut Ui<'_>) {
        ui.row()
            .w_fill()
            .h(HEADER_HEIGHT)
            .px(12)
            .gap(8)
            .border(1, Color::hex(0x30343b))
            .children(|ui| {
                if ui.button("R-view ⌄").ghost().clicked() {
                    ui.open_dialog("app-menu");
                }
                ui.separator();
                if ui
                    .button(format!("⌕  {}", self.active_symbol))
                    .outline()
                    .clicked()
                {
                    self.symbol_query.clear();
                    self.add_search_to_watchlist = false;
                    ui.open_dialog("symbol-search");
                }
                if ui.button("◷ Recent").ghost().clicked() {
                    ui.open_dialog("recent-symbols");
                }
                ui.separator();

                for timeframe in TIMEFRAMES {
                    let selected = *timeframe == self.active_timeframe;
                    let favorite = self
                        .favorite_timeframes
                        .iter()
                        .any(|item| item == timeframe);
                    if favorite || selected {
                        let label = if selected {
                            format!("[{timeframe}]")
                        } else {
                            (*timeframe).to_owned()
                        };
                        if ui.button(label).small().clicked() {
                            self.active_timeframe = (*timeframe).to_owned();
                        }
                    }
                }
                if ui.button("⋯").ghost().tooltip("All timeframes").clicked() {
                    ui.open_dialog("timeframes");
                }
                ui.spacer();
                if ui.button(&self.active_chart_type).outline().clicked() {
                    let index = CHART_TYPES
                        .iter()
                        .position(|kind| *kind == self.active_chart_type)
                        .unwrap_or(0);
                    self.active_chart_type =
                        CHART_TYPES[(index + 1) % CHART_TYPES.len()].to_owned();
                }
                if ui
                    .button(format!("Indicators ({})", self.indicator_count))
                    .ghost()
                    .clicked()
                {
                    ui.open_dialog("indicators");
                }
            });
    }

    fn app_menu_dialog(&mut self, ui: &mut Ui<'_>) {
        ui.dialog("app-menu")
            .title("R-view-desktop")
            .children(|ui| {
                for item in [
                    "Home",
                    "What's new",
                    "Settings",
                    "Fullscreen",
                    "Show / hide DrawTools",
                    "Language",
                    "Keyboard shortcuts",
                ] {
                    ui.button(item).w_fill().ghost();
                }
                if ui.button("Close").outline().clicked() {
                    ui.close_dialog("app-menu");
                }
            });
    }

    fn symbol_search_dialog(&mut self, ui: &mut Ui<'_>) {
        ui.dialog("symbol-search")
            .title(if self.add_search_to_watchlist {
                "Add symbols to watchlist"
            } else {
                "Search symbols"
            })
            .children(|ui| {
                ui.text_input(&mut self.symbol_query)
                    .placeholder("Search symbol or company")
                    .clearable()
                    .autofocus();

                let query = self.symbol_query.to_ascii_lowercase();
                let matches: Vec<&str> = SYMBOLS
                    .iter()
                    .copied()
                    .filter(|symbol| symbol.to_ascii_lowercase().contains(&query))
                    .collect();

                ui.text("DEMO SYMBOLS").text_sm().muted();
                for symbol in matches {
                    if ui.button(symbol).w_fill().ghost().clicked() {
                        if self.add_search_to_watchlist {
                            let watchlist = &mut self.watchlists[self.active_watchlist];
                            if !watchlist.symbols.iter().any(|item| item == symbol) {
                                watchlist.symbols.push(symbol.to_owned());
                            }
                        } else {
                            self.choose_symbol(symbol);
                            ui.close_dialog("symbol-search");
                        }
                    }
                }
                if ui.button("Close").outline().clicked() {
                    ui.close_dialog("symbol-search");
                }
            });
    }

    fn recent_symbols_dialog(&mut self, ui: &mut Ui<'_>) {
        ui.dialog("recent-symbols")
            .title("Recent symbols")
            .children(|ui| {
                if self.recent_symbols.is_empty() {
                    ui.text("No recent symbols yet.").muted();
                }
                for symbol in self.recent_symbols.clone() {
                    if ui.button(&symbol).w_fill().ghost().clicked() {
                        self.choose_symbol(&symbol);
                        ui.close_dialog("recent-symbols");
                    }
                }
                if ui.button("Close").outline().clicked() {
                    ui.close_dialog("recent-symbols");
                }
            });
    }

    fn timeframe_dialog(&mut self, ui: &mut Ui<'_>) {
        ui.dialog("timeframes").title("Timeframes").children(|ui| {
            for timeframe in TIMEFRAMES {
                ui.row().w_fill().gap(8).children(|ui| {
                    if ui.button(*timeframe).ghost().clicked() {
                        self.active_timeframe = (*timeframe).to_owned();
                        ui.close_dialog("timeframes");
                    }
                    let favorite = self
                        .favorite_timeframes
                        .iter()
                        .any(|item| item == timeframe);
                    if ui
                        .button(if favorite { "★" } else { "☆" })
                        .ghost()
                        .clicked()
                    {
                        if favorite {
                            self.favorite_timeframes.retain(|item| item != timeframe);
                        } else {
                            self.favorite_timeframes.push((*timeframe).to_owned());
                            self.favorite_timeframes.sort_by_key(|item| {
                                TIMEFRAMES
                                    .iter()
                                    .position(|candidate| candidate == item)
                                    .unwrap_or(usize::MAX)
                            });
                        }
                    }
                    if *timeframe == self.active_timeframe {
                        ui.text("Current").text_sm().muted();
                    }
                });
            }
            if ui.button("Done").primary().clicked() {
                ui.close_dialog("timeframes");
            }
        });
    }

    fn indicators_dialog(&mut self, ui: &mut Ui<'_>) {
        ui.dialog("indicators").title("Indicators").children(|ui| {
            ui.text("Search and add demo indicators. The dialog stays open so you can add more than one.");
            for indicator in ["Moving Average", "RSI", "MACD", "Bollinger Bands", "Volume", "VWAP"] {
                if ui.button(format!("＋  {indicator}")).w_fill().ghost().clicked() {
                    self.indicator_count += 1;
                }
            }
            ui.text(format!("Added indicators: {}", self.indicator_count)).text_sm().muted();
            if ui.button("Done").primary().clicked() {
                ui.close_dialog("indicators");
            }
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
                ui.text(&self.active_chart_type);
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
                    if ui.button("＋ Add").ghost().clicked() {
                        self.symbol_query.clear();
                        self.add_search_to_watchlist = true;
                        ui.open_dialog("symbol-search");
                    }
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
                ui.text("Demo data · Not real-time").text_sm().muted();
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
                ui.text("Watchlist").text_sm().muted();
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

        self.app_menu_dialog(ui);
        self.symbol_search_dialog(ui);
        self.recent_symbols_dialog(ui);
        self.timeframe_dialog(ui);
        self.indicators_dialog(ui);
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

    #[test]
    fn selecting_a_symbol_moves_it_to_the_front_of_recents() {
        let mut app = RViewApp::default();
        app.choose_symbol("NVDA");
        app.choose_symbol("ETHUSDT");
        assert_eq!(app.recent_symbols[0], "ETHUSDT");
        assert_eq!(app.recent_symbols[1], "NVDA");
    }
}
