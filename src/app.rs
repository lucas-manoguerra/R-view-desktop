use cpui::{App, Color, Key, Ui};

const DRAW_TOOLS_WIDTH: u32 = 37;
const SIDEBAR_WIDTH: u32 = 280;
const RIGHT_TOOLBAR_WIDTH: u32 = 37;
const HEADER_HEIGHT: u32 = 37;

const SYMBOLS: &[&str] = &[
    "BTCUSDT", "ETHUSDT", "SOLUSDT", "BNBUSDT", "XRPUSDT", "ADAUSDT", "EURUSD", "GBPUSD", "USDJPY",
    "AAPL", "MSFT", "NVDA", "SPY",
];
const TIMEFRAMES: &[&str] = &[
    "1m", "3m", "5m", "15m", "30m", "1h", "2h", "4h", "1D", "1W", "1M",
];
const TIMEFRAME_OPTIONS: [(&str, &str); 11] = [
    ("1m", "1m"),
    ("3m", "3m"),
    ("5m", "5m"),
    ("15m", "15m"),
    ("30m", "30m"),
    ("1h", "1h"),
    ("2h", "2h"),
    ("4h", "4h"),
    ("1D", "1D"),
    ("1W", "1W"),
    ("1M", "1M"),
];
const CHART_TYPE_OPTIONS: [(&str, &str); 5] = [
    ("Candles", "Candles"),
    ("Line", "Line"),
    ("Area", "Area"),
    ("Heikin Ashi", "Heikin Ashi"),
    ("Histogram", "Histogram"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
struct Watchlist {
    name: String,
    symbols: Vec<String>,
}

#[derive(Debug)]
pub struct RViewApp {
    active_symbol: String,
    active_timeframe: &'static str,
    active_chart_type: &'static str,
    sidebar_open: bool,
    watchlists: Vec<Watchlist>,
    active_watchlist: usize,
    show_create_watchlist: bool,
    new_watchlist_name: String,
    watchlist_name_error: bool,
    symbol_query: String,
    selected_symbol_index: usize,
    recent_symbols: Vec<String>,
    favorite_timeframes: Vec<String>,
    add_search_to_watchlist: bool,
    indicator_query: String,
    indicator_filter: &'static str,
    favorite_indicators: Vec<String>,
    indicator_count: usize,
}

impl Default for RViewApp {
    fn default() -> Self {
        Self {
            active_symbol: "BTCUSDT".to_owned(),
            active_timeframe: "1D",
            active_chart_type: "Candles",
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
            show_create_watchlist: false,
            new_watchlist_name: String::new(),
            watchlist_name_error: false,
            symbol_query: String::new(),
            selected_symbol_index: 0,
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
            indicator_query: String::new(),
            indicator_filter: "All",
            favorite_indicators: Vec::new(),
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

    fn create_watchlist(&mut self) -> bool {
        let name = self.new_watchlist_name.trim();
        if name.is_empty()
            || self
                .watchlists
                .iter()
                .any(|watchlist| watchlist.name.eq_ignore_ascii_case(name))
        {
            self.watchlist_name_error = true;
            return false;
        }

        self.watchlists.push(Watchlist {
            name: name.to_owned(),
            symbols: Vec::new(),
        });
        self.active_watchlist = self.watchlists.len() - 1;
        self.new_watchlist_name.clear();
        self.watchlist_name_error = false;
        self.show_create_watchlist = false;
        true
    }

    fn delete_active_watchlist(&mut self) -> bool {
        if self.watchlists.len() <= 1 {
            return false;
        }

        self.watchlists.remove(self.active_watchlist);
        self.active_watchlist = self.active_watchlist.min(self.watchlists.len() - 1);
        true
    }

    fn toggle_indicator_favorite(&mut self, indicator: &str) {
        if self
            .favorite_indicators
            .iter()
            .any(|item| item == indicator)
        {
            self.favorite_indicators.retain(|item| item != indicator);
        } else {
            self.favorite_indicators.push(indicator.to_owned());
        }
    }

    fn header(&mut self, ui: &mut Ui<'_>) {
        ui.row()
            .w_fill()
            .h(HEADER_HEIGHT)
            .px(12)
            .gap(8)
            .border(1, Color::hex(0x30343b))
            .children(|ui| {
                let app_menu = ui.button("R-view ⌄").ghost().response();
                ui.dropdown_menu(&app_menu).children(|ui| {
                    ui.menu_label("Workspace");
                    ui.menu_label("Home");
                    ui.menu_label("What's new · Por definir");
                    ui.menu_separator();
                    ui.menu_label("Settings · Por definir");
                    ui.menu_label("Fullscreen · Por definir");
                    ui.menu_label("Theme · Por definir");
                    ui.menu_label("DrawTools · Por definir");
                    ui.menu_label("Language · Por definir");
                    ui.menu_label("Keyboard shortcuts · Por definir");
                });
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
                let recent_menu = ui.button("◷ Recent").ghost().response();
                ui.dropdown_menu(&recent_menu).children(|ui| {
                    if self.recent_symbols.is_empty() {
                        ui.menu_label("No recent symbols");
                    }
                    for symbol in self.recent_symbols.clone() {
                        if ui.menu_item(&symbol).clicked() {
                            self.choose_symbol(&symbol);
                        }
                    }
                });
                ui.separator();

                for timeframe in TIMEFRAMES {
                    if self
                        .favorite_timeframes
                        .iter()
                        .any(|item| item == timeframe)
                        && *timeframe != self.active_timeframe
                        && ui.button(*timeframe).small().ghost().clicked()
                    {
                        self.active_timeframe = *timeframe;
                    }
                }
                ui.select(&mut self.active_timeframe, &TIMEFRAME_OPTIONS)
                    .small();
                let current_is_favorite = self
                    .favorite_timeframes
                    .iter()
                    .any(|item| item == self.active_timeframe);
                if ui
                    .button(if current_is_favorite { "★" } else { "☆" })
                    .small()
                    .ghost()
                    .tooltip("Toggle current timeframe favorite")
                    .clicked()
                {
                    if current_is_favorite {
                        self.favorite_timeframes
                            .retain(|item| item != self.active_timeframe);
                    } else {
                        self.favorite_timeframes
                            .push(self.active_timeframe.to_owned());
                        self.favorite_timeframes.sort_by_key(|item| {
                            TIMEFRAMES
                                .iter()
                                .position(|candidate| candidate == item)
                                .unwrap_or(usize::MAX)
                        });
                    }
                }
                ui.spacer();
                ui.select(&mut self.active_chart_type, &CHART_TYPE_OPTIONS)
                    .small();
                if ui
                    .button(format!("Indicators ({})", self.indicator_count))
                    .ghost()
                    .clicked()
                {
                    ui.open_dialog("indicators");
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
                let move_up = ui.take_key(Key::Up);
                let move_down = ui.take_key(Key::Down);
                let accept = ui.take_key(Key::Enter);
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
                if matches.is_empty() {
                    self.selected_symbol_index = 0;
                } else if move_down {
                    self.selected_symbol_index = (self.selected_symbol_index + 1) % matches.len();
                } else if move_up {
                    self.selected_symbol_index = self
                        .selected_symbol_index
                        .checked_sub(1)
                        .unwrap_or(matches.len() - 1);
                } else {
                    self.selected_symbol_index = self.selected_symbol_index.min(matches.len() - 1);
                }

                if accept && let Some(symbol) = matches.get(self.selected_symbol_index).copied() {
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

                ui.text("DEMO SYMBOLS · ↑ ↓ NAVIGATE · ENTER SELECT")
                    .text_sm()
                    .muted();
                for (index, symbol) in matches.into_iter().enumerate() {
                    let selected = index == self.selected_symbol_index;
                    if ui
                        .button(symbol)
                        .w_fill()
                        .when(selected, |button| button.primary())
                        .when(!selected, |button| button.ghost())
                        .clicked()
                    {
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

    fn indicators_dialog(&mut self, ui: &mut Ui<'_>) {
        const INDICATORS: &[&str] = &[
            "Moving Average",
            "RSI",
            "MACD",
            "Bollinger Bands",
            "Volume",
            "VWAP",
        ];
        const FILTER_OPTIONS: [(&str, &str); 2] = [("All", "All"), ("Favorites", "Favorites")];

        ui.dialog("indicators").title("Indicators").children(|ui| {
            ui.text("Search and add demo indicators. The dialog stays open so you can add more than one.");
            ui.row().w_fill().gap(8).children(|ui| {
                ui.text_input(&mut self.indicator_query)
                    .placeholder("Search indicators")
                    .clearable();
                ui.select(&mut self.indicator_filter, &FILTER_OPTIONS).small();
            });

            let query = self.indicator_query.to_ascii_lowercase();
            let matches: Vec<&str> = INDICATORS
                .iter()
                .copied()
                .filter(|indicator| indicator.to_ascii_lowercase().contains(&query))
                .filter(|indicator| {
                    self.indicator_filter == "All"
                        || self.favorite_indicators.iter().any(|item| item == indicator)
                })
                .collect();

            if matches.is_empty() {
                ui.text("No indicators match this search.").text_sm().muted();
            }
            for indicator in matches {
                ui.row().w_fill().gap(8).children(|ui| {
                    ui.text(indicator);
                    ui.spacer();
                    let is_favorite = self
                        .favorite_indicators
                        .iter()
                        .any(|item| item == indicator);
                    if ui.button(if is_favorite { "★" } else { "☆" }).ghost().clicked() {
                        self.toggle_indicator_favorite(indicator);
                    }
                    if ui.button("＋ Add").small().primary().clicked() {
                        self.indicator_count += 1;
                    }
                });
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
                ui.text(self.active_timeframe);
                ui.text(self.active_chart_type);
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
                let watchlist_options: Vec<(usize, String)> = self
                    .watchlists
                    .iter()
                    .enumerate()
                    .map(|(index, watchlist)| (index, watchlist.name.clone()))
                    .collect();
                ui.row().w_fill().gap(6).children(|ui| {
                    ui.select(&mut self.active_watchlist, &watchlist_options)
                        .w_fill();
                    let watchlist_actions = ui.button("⋯").ghost().response();
                    ui.dropdown_menu(&watchlist_actions).children(|ui| {
                        if ui.menu_item("＋ New watchlist").clicked() {
                            self.show_create_watchlist = true;
                            self.new_watchlist_name.clear();
                            self.watchlist_name_error = false;
                        }
                        ui.menu_separator();
                        if self.watchlists.len() > 1 {
                            if ui.menu_item("Delete current watchlist").clicked() {
                                self.delete_active_watchlist();
                            }
                        } else {
                            ui.menu_label("At least one list is required");
                        }
                    });
                });
                if self.show_create_watchlist {
                    ui.column().w_fill().gap(6).children(|ui| {
                        ui.text_input(&mut self.new_watchlist_name)
                            .placeholder("Watchlist name")
                            .autofocus();
                        if self.watchlist_name_error {
                            ui.text("Enter a unique, non-empty name.").text_sm().muted();
                        }
                        ui.row().w_fill().gap(6).children(|ui| {
                            if ui.button("Create").primary().clicked() {
                                self.create_watchlist();
                            }
                            if ui.button("Cancel").ghost().clicked() {
                                self.show_create_watchlist = false;
                                self.new_watchlist_name.clear();
                                self.watchlist_name_error = false;
                            }
                        });
                    });
                }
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

        self.symbol_search_dialog(ui);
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

    #[test]
    fn creating_a_watchlist_selects_the_new_list() {
        let mut app = RViewApp {
            new_watchlist_name: "  Crypto  ".to_owned(),
            ..RViewApp::default()
        };

        assert!(app.create_watchlist());
        assert_eq!(app.watchlists.len(), 2);
        assert_eq!(app.active_watchlist, 1);
        assert_eq!(app.watchlists[1].name, "Crypto");
        assert!(app.watchlists[1].symbols.is_empty());
        assert!(!app.show_create_watchlist);
    }

    #[test]
    fn watchlist_names_must_be_nonempty_and_unique() {
        let mut app = RViewApp {
            new_watchlist_name: "   ".to_owned(),
            ..RViewApp::default()
        };

        assert!(!app.create_watchlist());
        assert_eq!(app.watchlists.len(), 1);

        app.new_watchlist_name = "main WATCHLIST".to_owned();
        assert!(!app.create_watchlist());
        assert_eq!(app.watchlists.len(), 1);
        assert!(app.watchlist_name_error);
    }

    #[test]
    fn indicator_favorites_can_be_toggled_on_and_off() {
        let mut app = RViewApp::default();
        app.toggle_indicator_favorite("RSI");
        assert_eq!(app.favorite_indicators, vec!["RSI"]);
        app.toggle_indicator_favorite("RSI");
        assert!(app.favorite_indicators.is_empty());
    }

    #[test]
    fn deleting_a_watchlist_keeps_a_valid_active_selection() {
        let mut app = RViewApp {
            new_watchlist_name: "Crypto".to_owned(),
            ..RViewApp::default()
        };
        assert!(app.create_watchlist());
        app.new_watchlist_name = "Stocks".to_owned();
        assert!(app.create_watchlist());

        assert!(app.delete_active_watchlist());
        assert_eq!(app.watchlists.len(), 2);
        assert_eq!(app.watchlists[app.active_watchlist].name, "Crypto");

        assert!(app.delete_active_watchlist());
        assert_eq!(app.watchlists.len(), 1);
        assert_eq!(app.active_watchlist, 0);
        assert!(!app.delete_active_watchlist());
        assert_eq!(app.watchlists.len(), 1);
    }
}
