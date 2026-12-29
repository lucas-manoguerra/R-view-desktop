# R-view-desktop

Terminal de trading enfocada en el análisis de gráficos financieros.

**Estado:** en desarrollo temprano. La primera etapa construye un prototipo de interfaz; todavía no incluye motor de gráficos, datos de mercado ni ejecución de órdenes.

## Objetivos iniciales

- Aplicación de escritorio para Windows y Linux (Ubuntu).
- Interfaz inspirada en la densidad de información y los flujos de análisis de TradingView.
- Uso moderado de memoria y baja latencia como objetivos de diseño.
- Arquitectura Rust modular y dependencias justificadas.
- Prototipado de UI antes de implementar el motor de gráficos.

## Especificación

La especificación funcional de la interfaz está en [docs/ui/interface-specification.md](docs/ui/interface-specification.md). Las decisiones desconocidas se marcan como **Por definir** y no se consideran requisitos cerrados.

## Estado del alcance

### Shell de escritorio inicial
- Ventana CPUI redimensionable.
- Header superior con selector de timeframe funcional.
- DrawTools reservando 40 px.
- Chart flexible con placeholder.
- RightToolbar fija al borde derecho.
- Watchlist opcional insertada entre Chart y RightToolbar.
- Watchlist que reduce el espacio del Chart, no lo superpone.
- Datos simulados claramente identificados.

### Siguientes etapas
- Búsquedas de símbolos y símbolos recientes.
- Timeframes favoritos y selector de tipo de gráfico.
- Modal de indicadores.
- Gestión funcional de múltiples watchlists.
- Tema, menú de aplicación y atajos de teclado.

### Fuera de alcance por ahora
- Motor de gráficos.
- Proveedores de datos financieros.
- Indicadores calculados sobre datos reales.
- Trading/ejecución de órdenes.
- Persistencia definitiva, autenticación y sincronización.

## Desarrollo

Requiere Rust 1.89 o posterior y la toolchain estable.

```bash
cargo run
```

Controles recomendados:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo test --workspace --doc
cargo doc --workspace --no-deps
cargo deny check
```

La plantilla base aporta workflows de CI, análisis estático, seguridad de dependencias y documentación. Conservamos esos controles y adaptaremos sus comandos al producto a medida que se implemente.

Antes de añadir dependencias, consulta [la política de dependencias](docs/dependencies/policy.md). Lee [AGENTS.md](AGENTS.md) y las guardas de arquitectura antes de realizar cambios estructurales.

## Licencia

La plantilla de origen contiene una propuesta MIT. La licencia definitiva del producto está **Por definir** y debe confirmarse antes de distribuir.
