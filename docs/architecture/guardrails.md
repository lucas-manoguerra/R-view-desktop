# Guardas de arquitectura

## Estructura actual

R-view-desktop es un Cargo workspace con la aplicación y el crate independiente rview-charts. La interfaz CPUI es la capa de presentación; el modelo del chart no depende de CPUI ni de proveedores y debe poder probarse sin servicios externos.

## Invariantes de UI

- El orden horizontal es DrawTools, Chart, Sidebar opcional y RightToolbar.
- DrawTools reserva 35 px.
- Chart ocupa todo el espacio flexible disponible.
- RightToolbar permanece pegada al borde derecho.
- El Sidebar se inserta entre Chart y RightToolbar y reduce el ancho del Chart; no lo superpone.
- Los diálogos de búsqueda distinguen el contexto de acción. Añadir símbolos a una Watchlist no debe cerrar el diálogo; agregar indicadores tampoco debe cerrarlo.
- Los datos de demostración deben identificarse como tales y nunca presentarse como cotizaciones en tiempo real.

## Límites de módulos

- La UI presenta estado y emite acciones; no contiene lógica de mercado ni cálculo de indicadores.
- Las features encapsulan reglas de símbolos, watchlists, timeframes, indicadores y chart.
- Los servicios/adaptadores para datos externos se añadirán solo después de elegir proveedores y contratos.
- Los tipos de CPUI no deben filtrarse a modelos de dominio o interfaces públicas sin necesidad.
- rview-charts no depende de CPUI, Binance ni adaptadores de red; la integración ocurre desde la aplicación hacia el chart.
- Las APIs públicas del motor gráfico deben tener Rustdoc y ejemplos ejecutables; las diferencias respecto a Lightweight Charts 5.4.0 deben registrarse.
- Evita ciclos conceptuales aunque el grafo Cargo sea acíclico.
- Mantén módulos privados por defecto.

## Cómo comprobar

1. Revisa el grafo con `cargo tree`.
2. Inspecciona contratos con tests unitarios e integración.
3. Comprueba el layout en ventanas redimensionadas y en Windows/Linux.
4. Revisa la API con `cargo doc --no-deps`.
5. Registra decisiones duraderas como ADR.

No se añade un linter de arquitectura basado en convenciones arbitrarias. Introduce tests mecánicos solo para invariantes del producto documentadas aquí.
