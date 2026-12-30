# rview-charts

Native Rust chart engine for R-view Desktop.

## Compatibility target

The behavioral target is TradingView Lightweight Charts 5.4.0. This crate uses
Rust-native APIs and documents platform-specific differences. It does not
embed JavaScript, HTML, WebView, or upstream implementation code.

## Current status

The initial milestone establishes an independent Cargo crate, provider-neutral
time values and OHLC/scalar data models, typed series identifiers, atomic
historical replacement, incremental live updates, and data validation.

Rendering, axes, panes, interaction, plugins and the desktop adapter are not
implemented yet.

## Executable example

    cargo run -p rview-charts --example basic_candles

## API documentation

    cargo doc -p rview-charts --no-deps --open
    cargo test -p rview-charts --doc

See the compatibility roadmap in ../../docs/charts/compatibility-roadmap.md.
