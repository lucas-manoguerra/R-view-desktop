# Chart engine dependency and input policy

## Compatibility target

The behavioral reference is TradingView Lightweight Charts 5.4.0. Compatibility is implemented incrementally and validated against the upstream public API and behavior; this project is an independent Rust implementation, not an official TradingView product.

## Dependency evaluation

The `rview-charts` crate intentionally has no third-party dependencies at this stage.

| Library / family | Decision | Reason |
|---|---|---|
| `chrono` | Defer | The core currently stores UTC timestamps and business days. Add a date/time crate when locale formatting, exchange time zones, DST-aware sessions, and calendar arithmetic are implemented. Prefer a narrow dependency boundary in the time/formatting module. |
| `rust_decimal` | Keep at application/provider boundary | Exchange payloads and order/price values benefit from decimal precision. Lightweight Charts-style coordinate transforms and geometry use IEEE-754 doubles; converting to `f64` at the chart boundary is intentional. Do not make the chart core depend on Decimal. |
| `rayon` | Defer pending benchmarks | Rendering visible bars is currently a small, sequential geometry pass. Parallel scheduling overhead and ordering complexity are not justified without repeatable evidence at large data sizes. |
| Matrix / linear algebra crates (`nalgebra`, `glam`) | Not currently needed | The current engine needs 2D points, rectangles, affine scale mappings and line segments, all covered by small domain-specific types. Re-evaluate if transforms, 3D, or advanced geometric algorithms are introduced. |
| Geometry / tessellation crates | Defer | CPUI Painter currently accepts basic primitives and paths. Add a geometry dependency only if area fills, complex drawing tools, hit-testing, or custom series need robust polygon clipping/tessellation that is too costly to maintain internally. |

Any new dependency must be justified by a concrete feature, maintenance status, license compatibility, binary size, platform support and benchmarks. Keep provider/network dependencies out of the chart crate.

## Current chart navigation behavior

- Initial bar spacing is 6 logical pixels, matching the upstream default.
- `rview-charts::TimeScaleOptions` owns the preferred spacing (6 px), minimum/maximum spacing (2–24 px), initial right-aligned range, history bounds and right offset. The desktop adapter delegates range constraints to this core API. This is a foundation, not the complete upstream time-scale option surface or all visible-range semantics.
- Wheel over the plot zooms around the pointer.
- Horizontal wheel/trackpad scroll pans the time range.
- Primary-button drag and middle-button drag pan the chart.
- Trackpad/touch pinch zooms around the gesture center when CPUI reports a pinch event.
- Wheel over the price axis zooms vertically around the price under the pointer.
- Primary/middle drag on the price axis pans the visible price range vertically.
- Crosshair follows the pointer inside the plot.
- With chart canvas keyboard focus: Left/Right pan by one bar (Shift: ten), Up/Down zoom, PageUp/PageDown page-pan, Home moves to latest data, End moves to earliest data, Escape cancels an in-progress drag.

CPUI 0.4.3 exposes primary and middle-button held states, secondary-button press, wheel axes, pinch, pointer tracking and focused keyboard keys. It does not expose a general secondary-button-held state through the public Input structure, so right-button drag gestures cannot yet be implemented faithfully through this adapter. Do not emulate unsupported input states.

## Next compatibility work

1. Extract CPUI interaction and painting from `app.rs` into a dedicated host adapter module, keeping the chart engine independent of CPUI.
2. Expand time-scale compatibility: complete right-offset and visible-range semantics, configurable options, autoscale integration and behavior tests against v5.4.0.
3. Complete crosshair modes and configurable keyboard shortcuts; add secondary-button behavior only if the host input API exposes the required state.
4. Implement area fill and remaining series renderers, then panes, markers, price lines and primitives.
5. Add input simulation tests and visual regression fixtures against the v5.4.0 reference.
