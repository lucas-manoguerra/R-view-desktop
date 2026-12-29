use r_view_desktop::market_data::{
    BinanceSpotProvider, Instrument, MarketDataProvider, MarketKind, MarketProviderId,
    ProviderRegistry,
};

#[test]
fn default_registry_exposes_binance_spot_adapter() {
    let registry = ProviderRegistry::with_defaults();
    let provider = registry.get("binance").expect("Binance adapter registered");

    assert_eq!(provider.id(), "binance");
    assert_eq!(BinanceSpotProvider::default().id(), "binance");
}

#[test]
fn instrument_identity_includes_provider_market_and_symbol() {
    let spot = Instrument::binance_spot("BTCUSDT");
    let futures = Instrument {
        provider: MarketProviderId("binance".to_owned()),
        market: MarketKind::UsdMarginedFutures,
        symbol: "BTCUSDT".to_owned(),
        base_asset: Some("BTC".to_owned()),
        quote_asset: Some("USDT".to_owned()),
        display_name: None,
    };

    assert_ne!(spot, futures);
}

#[test]
fn registry_rejects_duplicate_provider_ids() {
    let mut registry = ProviderRegistry::with_defaults();
    let error = registry
        .register(std::sync::Arc::new(BinanceSpotProvider::default()))
        .expect_err("duplicate IDs must not silently replace a provider");

    assert!(error.to_string().contains("already registered"));
}
