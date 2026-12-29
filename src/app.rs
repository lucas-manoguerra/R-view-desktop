use std::{collections::HashMap, sync::mpsc::Receiver};

use cpui::{App, Color, Key, Ui};
use rust_decimal::Decimal;

use r_view_desktop::market_data::{
    Candle, Instrument, MarketDataChannel, MarketDataClient, MarketDataEvent, MarketDataHandle,
    MarketQuote, Timeframe,
};

const DRAW_TOOLS_WIDTH: u32 = 37;
const SIDEBAR_WIDTH: u32 = 280;
const RIGHT_TOOLBAR_WIDTH: u32 = 37;
const HEADER_HEIGHT: u32 = 37;

const SYMBOLS: &[&str] = &[
    "BTCUSDT", "ETHUSDT", "SOLUSDT", "BNBUSDT", "XRPUSDT", "ADAUSDT", "EURUSD", "GBPUSD", "USDJPY",
    "AAPL", "MSFT", "NVDA", "SPY",
];
const TIMEFRAMES: &[&str] = &[
    "1m", "3m", "5m", "15m", "30m", "1h", "2h", "4h", "6h", "8h", "12h", "1D", "3D", "1W", "1M",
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
    symbols: Vec<Instrument>,
}

pub struct RViewApp {
    active_instrument: Instrument,
    active_timeframe: &'static str,
    active_chart_type: &'static str,
    sidebar_open: bool,
    watchlist_expanded: bool,
    watchlists: Vec<Watchlist>,
    active_watchlist: usize,
    show_create_watchlist: bool,
    new_watchlist_name: String,
    watchlist_name_error: bool,
    symbol_query: String,
    selected_symbol_index: usize,
    symbol_search_requested: Option<String>,
    symbol_search_results: Vec<Instrument>,
    symbol_search_loaded: bool,
    recent_symbols: Vec<Instrument>,
    recent_query: String,
    favorite_timeframes: Vec<String>,
    add_search_to_watchlist: bool,
    indicator_query: String,
    indicator_last_query: String,
    selected_indicator_index: usize,
    indicator_filter: &'static str,
    favorite_indicators: Vec<String>,
    indicator_count: usize,
    market_data_handle: Option<MarketDataHandle>,
    market_data_events: Option<Receiver<MarketDataEvent>>,
    market_data_selection: Option<(Instrument, String)>,
    watchlist_quotes: HashMap<Instrument, MarketQuote>,
    watchlist_subscription: Option<(usize, Vec<Instrument>)>,
    market_candles: Vec<Candle>,
    live_price: Option<Decimal>,
    market_status: String,
}

impl Default for RViewApp {
    fn default() -> Self {
        Self {
            active_instrument: Instrument::binance_spot("BTCUSDT"),
            active_timeframe: "1D",
            active_chart_type: "Candles",
            sidebar_open: false,
            watchlist_expanded: false,
            watchlists: vec![Watchlist {
                name: "Main watchlist".to_owned(),
                symbols: vec![
                    Instrument::binance_spot("BTCUSDT"),
                    Instrument::binance_spot("ETHUSDT"),
                    Instrument::binance_spot("SOLUSDT"),
                ],
            }],
            active_watchlist: 0,
            show_create_watchlist: false,
            new_watchlist_name: String::new(),
            watchlist_name_error: false,
            symbol_query: String::new(),
            selected_symbol_index: 0,
            symbol_search_requested: None,
            symbol_search_results: Vec::new(),
            symbol_search_loaded: false,
            recent_symbols: vec![
                Instrument::binance_spot("BTCUSDT"),
                Instrument::binance_spot("ETHUSDT"),
            ],
            recent_query: String::new(),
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
            indicator_last_query: String::new(),
            selected_indicator_index: 0,
            indicator_filter: "All",
            favorite_indicators: Vec::new(),
            indicator_count: 0,
            market_data_handle: None,
            market_data_events: None,
            market_data_selection: None,
            watchlist_quotes: HashMap::new(),
            watchlist_subscription: None,
            market_candles: Vec::new(),
            live_price: None,
            market_status: "Offline".to_owned(),
        }
    }
}

impl RViewApp {
    pub fn with_market_data(client: MarketDataClient) -> Self {
        let mut app = Self::default();
        let initial_watchlist = app.watchlists[0].symbols.clone();
        client
            .handle
            .subscribe(Instrument::binance_spot("BTCUSDT"), Timeframe::new("1D"));
        client.handle.update_watchlist(initial_watchlist.clone());
        app.watchlist_subscription = Some((0, initial_watchlist));
        app.market_data_handle = Some(client.handle);
        app.market_data_events = Some(client.events);
        app.market_data_selection = Some((Instrument::binance_spot("BTCUSDT"), "1D".to_owned()));
        app.market_status = "Connecting".to_owned();
        app
    }

    fn sync_market_data(&mut self) {
        let pending_events: Vec<MarketDataEvent> = self
            .market_data_events
            .as_ref()
            .map(|events| events.try_iter().collect())
            .unwrap_or_default();
        for event in pending_events {
            match event {
                MarketDataEvent::History {
                    instrument,
                    timeframe,
                    candles,
                } if instrument == self.active_instrument && timeframe == self.active_timeframe => {
                    self.market_candles = candles;
                }
                MarketDataEvent::Kline {
                    instrument,
                    timeframe,
                    candle,
                    ..
                } if instrument == self.active_instrument && timeframe == self.active_timeframe => {
                    self.live_price = Some(candle.close);
                    if let Some(last) = self.market_candles.last_mut() {
                        if last.open_time_ms == candle.open_time_ms {
                            *last = candle;
                        } else {
                            self.market_candles.push(candle);
                        }
                    } else {
                        self.market_candles.push(candle);
                    }
                    if self.market_candles.len() > 1000 {
                        self.market_candles.remove(0);
                    }
                }
                MarketDataEvent::ConnectionStatus {
                    instrument,
                    channel: MarketDataChannel::Chart,
                    status,
                } if instrument == self.active_instrument => {
                    self.market_status = status;
                }
                MarketDataEvent::ConnectionStatus { .. } => {}
                MarketDataEvent::Instruments { query, instruments }
                    if query == self.symbol_query.trim().to_ascii_lowercase() =>
                {
                    self.symbol_search_results = instruments;
                    self.symbol_search_loaded = true;
                }
                MarketDataEvent::Error {
                    instrument: Some(instrument),
                    message,
                } if instrument == self.active_instrument => {
                    self.market_status = format!("Error: {message}");
                }
                MarketDataEvent::Error {
                    instrument: None,
                    message,
                } => self.market_status = format!("Provider search: {message}"),
                MarketDataEvent::Quote(quote) => self.apply_quote(quote),
                _ => {}
            }
        }

        let watchlist_selection = (
            self.active_watchlist,
            self.watchlists[self.active_watchlist].symbols.clone(),
        );
        if self.watchlist_subscription.as_ref() != Some(&watchlist_selection) {
            self.watchlist_quotes
                .retain(|instrument, _| watchlist_selection.1.contains(instrument));
            if let Some(handle) = &self.market_data_handle {
                handle.update_watchlist(watchlist_selection.1.clone());
            }
            self.watchlist_subscription = Some(watchlist_selection);
        }

        let selection = (
            self.active_instrument.clone(),
            self.active_timeframe.to_owned(),
        );
        if self.market_data_selection.as_ref() != Some(&selection) {
            if let Some(handle) = &self.market_data_handle {
                handle.subscribe(selection.0.clone(), Timeframe::new(selection.1.clone()));
                self.market_status = "Connecting".to_owned();
                self.market_candles.clear();
                self.live_price = None;
            }
            self.market_data_selection = Some(selection);
        }
    }

    fn apply_quote(&mut self, quote: MarketQuote) {
        if quote.instrument == self.active_instrument {
            self.live_price = Some(quote.last_price);
        }
        self.watchlist_quotes
            .insert(quote.instrument.clone(), quote);
    }

    fn remember_instrument(&mut self, instrument: &Instrument) {
        self.recent_symbols.retain(|item| item != instrument);
        self.recent_symbols.insert(0, instrument.clone());
        self.recent_symbols.truncate(12);
    }

    fn choose_instrument(&mut self, instrument: &Instrument) {
        self.active_instrument = instrument.clone();
        self.remember_instrument(instrument);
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
                    .button(format!("⌕  {}", self.active_instrument.symbol))
                    .outline()
                    .clicked()
                {
                    self.symbol_query.clear();
                    self.symbol_search_requested = None;
                    self.symbol_search_results.clear();
                    self.symbol_search_loaded = false;
                    self.add_search_to_watchlist = false;
                    ui.open_dialog("symbol-search");
                }
                let recent_menu = ui.button("◷ Recent").ghost().response();
                ui.dropdown_menu(&recent_menu).children(|ui| {
                    ui.text_input(&mut self.recent_query)
                        .placeholder("Search recent symbols")
                        .clearable();
                    let query = self.recent_query.trim().to_ascii_lowercase();
                    let matches: Vec<Instrument> = self
                        .recent_symbols
                        .iter()
                        .filter(|instrument| {
                            instrument.symbol.to_ascii_lowercase().contains(&query)
                                || instrument.provider.0.to_ascii_lowercase().contains(&query)
                        })
                        .cloned()
                        .collect();

                    if matches.is_empty() {
                        ui.menu_label("No matching recent symbols");
                    }
                    for instrument in matches {
                        let label = format!("{} · {}", instrument.symbol, instrument.provider.0);
                        if ui.menu_item(&label).clicked() {
                            self.choose_instrument(&instrument);
                        }
                    }
                });
                if let Some(price) = self.live_price {
                    ui.text(format!("{}", price.normalize())).text_sm();
                }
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
                let timeframe_menu = ui
                    .button(format!("{} ⌄", self.active_timeframe))
                    .ghost()
                    .response();
                ui.dropdown_menu(&timeframe_menu).children(|ui| {
                    ui.menu_label("Minutes");
                    for timeframe in ["1m", "3m", "5m", "15m", "30m"] {
                        if ui.menu_item(timeframe).clicked() {
                            self.active_timeframe = timeframe;
                        }
                    }
                    ui.menu_separator();
                    ui.menu_label("Hours");
                    for timeframe in ["1h", "2h", "4h", "6h", "8h", "12h"] {
                        if ui.menu_item(timeframe).clicked() {
                            self.active_timeframe = timeframe;
                        }
                    }
                    ui.menu_separator();
                    ui.menu_label("Days · Weeks · Months");
                    for timeframe in ["1D", "3D", "1W", "1M"] {
                        if ui.menu_item(timeframe).clicked() {
                            self.active_timeframe = timeframe;
                        }
                    }
                });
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
                    .placeholder("Search symbol or asset (e.g. BTC, USDT)")
                    .clearable()
                    .autofocus();

                let query = self.symbol_query.trim().to_ascii_lowercase();
                if self.symbol_search_requested.as_deref() != Some(query.as_str()) {
                    self.symbol_search_results.clear();
                    self.symbol_search_loaded = false;
                    self.selected_symbol_index = 0;
                    if let Some(handle) = &self.market_data_handle {
                        handle.search_instruments(query.clone());
                    }
                    self.symbol_search_requested = Some(query.clone());
                }

                let matches: Vec<Instrument> = if self.market_data_handle.is_some() {
                    self.symbol_search_results.clone()
                } else {
                    SYMBOLS
                        .iter()
                        .filter(|symbol| symbol.to_ascii_lowercase().contains(&query))
                        .map(|symbol| Instrument::binance_spot(*symbol))
                        .collect()
                };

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

                if accept && let Some(instrument) = matches.get(self.selected_symbol_index).cloned()
                {
                    if self.add_search_to_watchlist {
                        let watchlist = &mut self.watchlists[self.active_watchlist];
                        if !watchlist.symbols.contains(&instrument) {
                            watchlist.symbols.push(instrument);
                        }
                    } else {
                        self.choose_instrument(&instrument);
                        ui.close_dialog("symbol-search");
                    }
                }

                ui.text("INSTRUMENTS · PROVIDER · MARKET · ↑ ↓ NAVIGATE · ENTER SELECT")
                    .text_sm()
                    .muted();
                if matches.is_empty() {
                    ui.text(if self.symbol_search_loaded {
                        "No instruments found."
                    } else {
                        "Searching connected providers…"
                    })
                    .text_sm()
                    .muted();
                }

                for (index, instrument) in matches.iter().enumerate() {
                    let selected = index == self.selected_symbol_index;
                    let label = format!(
                        "{}  ·  {}  ·  {:?}",
                        instrument.symbol, instrument.provider.0, instrument.market
                    );
                    if ui
                        .button(label)
                        .w_fill()
                        .when(selected, |button| button.primary())
                        .when(!selected, |button| button.ghost())
                        .clicked()
                    {
                        if self.add_search_to_watchlist {
                            let watchlist = &mut self.watchlists[self.active_watchlist];
                            if !watchlist.symbols.contains(instrument) {
                                watchlist.symbols.push(instrument.clone());
                            }
                        } else {
                            self.choose_instrument(instrument);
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

        ui.dialog("indicators").title("Indicators").children(|ui| {
            ui.text("Search and add indicators. The window stays open so you can add several.");
            ui.row().w_fill().gap(12).children(|ui| {
                ui.column().w(116).gap(6).children(|ui| {
                    if ui
                        .button(if self.indicator_filter == "All" {
                            "●  All"
                        } else {
                            "All"
                        })
                        .w_fill()
                        .ghost()
                        .clicked()
                    {
                        self.indicator_filter = "All";
                        self.selected_indicator_index = 0;
                    }
                    if ui
                        .button(if self.indicator_filter == "Favorites" {
                            "★  Favorites"
                        } else {
                            "Favorites"
                        })
                        .w_fill()
                        .ghost()
                        .clicked()
                    {
                        self.indicator_filter = "Favorites";
                        self.selected_indicator_index = 0;
                    }
                });

                ui.column().fill().gap(8).children(|ui| {
                    let move_up = ui.take_key(Key::Up);
                    let move_down = ui.take_key(Key::Down);
                    let accept = ui.take_key(Key::Enter);
                    ui.text_input(&mut self.indicator_query)
                        .placeholder("Search indicators")
                        .clearable()
                        .autofocus();

                    let query = self.indicator_query.to_ascii_lowercase();
                    if query != self.indicator_last_query {
                        self.indicator_last_query = query.clone();
                        self.selected_indicator_index = 0;
                    }
                    let matches: Vec<&str> = INDICATORS
                        .iter()
                        .copied()
                        .filter(|indicator| indicator.to_ascii_lowercase().contains(&query))
                        .filter(|indicator| {
                            self.indicator_filter == "All"
                                || self
                                    .favorite_indicators
                                    .iter()
                                    .any(|item| item == indicator)
                        })
                        .collect();

                    if matches.is_empty() {
                        self.selected_indicator_index = 0;
                        ui.text("No indicators match this search.")
                            .text_sm()
                            .muted();
                    } else if move_down {
                        self.selected_indicator_index =
                            (self.selected_indicator_index + 1) % matches.len();
                    } else if move_up {
                        self.selected_indicator_index = self
                            .selected_indicator_index
                            .checked_sub(1)
                            .unwrap_or(matches.len() - 1);
                    } else {
                        self.selected_indicator_index =
                            self.selected_indicator_index.min(matches.len() - 1);
                    }

                    if accept && !matches.is_empty() {
                        self.indicator_count += 1;
                    }

                    for (index, indicator) in matches.into_iter().enumerate() {
                        let selected = index == self.selected_indicator_index;
                        ui.row().w_fill().gap(8).children(|ui| {
                            if ui
                                .button(indicator)
                                .w_fill()
                                .when(selected, |button| button.primary())
                                .when(!selected, |button| button.ghost())
                                .clicked()
                            {
                                self.indicator_count += 1;
                            }
                            let is_favorite = self
                                .favorite_indicators
                                .iter()
                                .any(|item| item == indicator);
                            if ui
                                .button(if is_favorite { "★" } else { "☆" })
                                .ghost()
                                .clicked()
                            {
                                self.toggle_indicator_favorite(indicator);
                            }
                            if ui.button("＋").small().primary().clicked() {
                                self.indicator_count += 1;
                            }
                        });
                    }
                });
            });
            ui.text(format!("Added indicators: {}", self.indicator_count))
                .text_sm()
                .muted();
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
                ui.heading(&self.active_instrument.symbol);
                ui.text("·");
                ui.text(format!("{} · {} candles", self.market_status, self.market_candles.len())).text_sm();
                ui.spacer();
                ui.text(self.active_timeframe);
                ui.text(self.active_chart_type);
            });
            ui.column().fill().center().gap(8).children(|ui| {
                ui.heading("Chart area");
                if let Some(price) = self.live_price {
                    ui.heading(format!("{}", price.normalize()));
                    ui.text(format!("Live market data · {}", self.active_instrument.provider.0)).text_sm().muted();
                } else {
                    ui.text(format!("Waiting for {} public market data…", self.active_instrument.provider.0));
                }
                ui.text("The chart renderer is not integrated yet; historical and live candles are received in the background.").text_sm().muted();
            });
        });
    }

    fn watchlist_sidebar(&mut self, ui: &mut Ui<'_>) {
        ui.column()
            .w(if self.watchlist_expanded {
                420
            } else {
                SIDEBAR_WIDTH
            })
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
                        self.symbol_search_requested = None;
                        self.symbol_search_results.clear();
                        self.symbol_search_loaded = false;
                        self.add_search_to_watchlist = true;
                        ui.open_dialog("symbol-search");
                    }
                    if ui.button("⛶").ghost().tooltip("Expand watchlist").clicked() {
                        self.watchlist_expanded = !self.watchlist_expanded;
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
                    ui.text("Symbol").text_sm().muted();
                    ui.spacer();
                    ui.text("Last").text_sm().muted();
                    ui.text("Change %").text_sm().muted();
                });
                ui.text("FOLLOWING").text_sm().muted();
                let symbols = self.watchlists[self.active_watchlist].symbols.clone();
                if symbols.is_empty() {
                    ui.text("No symbols in this watchlist.").text_sm().muted();
                }
                for instrument in &symbols {
                    let quote = self.watchlist_quotes.get(instrument);
                    ui.row().w_fill().gap(8).children(|ui| {
                        ui.column().gap(2).children(|ui| {
                            ui.text(&instrument.symbol);
                            ui.text(&instrument.provider.0).text_sm().muted();
                        });
                        ui.spacer();
                        if let Some(quote) = quote {
                            ui.text(format!("{}", quote.last_price.normalize()))
                                .text_sm();
                            if let Some(change) = quote.price_change_percent {
                                let color = if change < Decimal::ZERO {
                                    Color::hex(0xEF4444)
                                } else if change > Decimal::ZERO {
                                    Color::hex(0x22C55E)
                                } else {
                                    Color::hex(0x9CA3AF)
                                };
                                ui.text(format!("{change:+.2}%"))
                                    .text_sm()
                                    .text_color(color);
                            } else {
                                ui.text("—").text_sm();
                            }
                        } else {
                            ui.text("—").text_sm();
                            ui.text("—").text_sm();
                        }
                    });
                }
                ui.spacer();
                ui.text("Live quotes · Registered providers")
                    .text_sm()
                    .muted();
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
        self.sync_market_data();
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
    use super::{Instrument, MarketQuote, RViewApp, Watchlist};
    use rust_decimal::Decimal;

    #[test]
    fn starts_with_watchlist_closed_and_demo_symbols() {
        let app = RViewApp::default();
        assert!(!app.sidebar_open);
        assert_eq!(app.active_instrument.symbol, "BTCUSDT");
        assert_eq!(app.watchlists[0].symbols.len(), 3);
    }

    #[test]
    fn initial_watchlist_has_a_stable_name() {
        let app = RViewApp::default();
        assert_eq!(
            app.watchlists[app.active_watchlist],
            Watchlist {
                name: "Main watchlist".to_owned(),
                symbols: vec![
                    Instrument::binance_spot("BTCUSDT"),
                    Instrument::binance_spot("ETHUSDT"),
                    Instrument::binance_spot("SOLUSDT"),
                ],
            }
        );
    }

    #[test]
    fn selecting_a_symbol_moves_it_to_the_front_of_recents() {
        let mut app = RViewApp::default();
        app.choose_instrument(&Instrument::binance_spot("NVDA"));
        app.choose_instrument(&Instrument::binance_spot("ETHUSDT"));
        assert_eq!(app.recent_symbols[0].symbol, "ETHUSDT");
        assert_eq!(app.recent_symbols[1].symbol, "NVDA");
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
    fn quote_updates_watchlist_and_active_chart_price() {
        let mut app = RViewApp::default();
        let instrument = Instrument::binance_spot("BTCUSDT");
        let quote = MarketQuote {
            instrument: instrument.clone(),
            last_price: Decimal::new(48_100, 0),
            price_change_percent: Some(Decimal::new(-125, 2)),
            event_time_ms: 1_700_000_000_000,
        };

        app.apply_quote(quote.clone());

        assert_eq!(app.live_price, Some(Decimal::new(48_100, 0)));
        assert_eq!(app.watchlist_quotes.get(&instrument), Some(&quote));
    }

    #[test]
    fn quote_for_another_instrument_does_not_change_active_chart_price() {
        let mut app = RViewApp::default();
        let instrument = Instrument::binance_spot("ETHUSDT");
        app.apply_quote(MarketQuote {
            instrument: instrument.clone(),
            last_price: Decimal::new(1_500, 0),
            price_change_percent: Some(Decimal::new(25, 2)),
            event_time_ms: 1_700_000_000_000,
        });

        assert!(app.live_price.is_none());
        assert!(app.watchlist_quotes.contains_key(&instrument));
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
