# Definición inicial — R-view-desktop

## Identidad
- Nombre: R-view-desktop.
- Descripción: aplicación de escritorio para análisis técnico de gráficos financieros.
- Repositorio: https://github.com/lucas-manoguerra/R-view-desktop.
- Licencia: **Por definir**. No hay una licencia de distribución adoptada.

## Plataformas y calidad
- Targets iniciales: Windows y Linux (Ubuntu).
- Rust edition 2024; MSRV 1.89.
- Rendimiento: bajo consumo de memoria y baja latencia como objetivos; presupuestos medibles Por definir.
- Seguridad: nivel acorde al producto; modelo de amenazas y almacenamiento sensible Por definir.
- Actualizaciones: comprobar e instalar actualizaciones disponibles; mecanismo, firma y política Por definir.
- Privacidad, telemetría y distribución: Por definir.

## UI y MVP
La especificación detallada está en [docs/ui/interface-specification.md](docs/ui/interface-specification.md).

Resumen del layout: Header arriba. Debajo, DrawTools de 37 px, Chart flexible, Sidebar opcional y RightToolbar de 37 px anclada al borde derecho. El Sidebar se inserta entre Chart y RightToolbar y reduce el ancho del Chart; nunca lo cubre. El primer panel es Watchlist.

El shell se conecta a Binance Spot mediante REST/WebSocket públicos para catálogo, histórico y velas en tiempo real. El motor de gráficos se desarrollará después; los datos recibidos aún no se dibujan.

## Stack técnico
- Lenguaje: Rust.
- UI: CPUI 0.4.3.
- CPUI ya incorpora sus crates de renderizado e iconos como dependencias transitivas; solo añadirlos directamente si el código usa sus APIs.
- Arquitectura inicial: un paquete Rust con módulos cohesionados. Crear un workspace solo si aparece una necesidad concreta.

## Integraciones
- Primer proveedor: Binance Spot público, sin API key.
- Arquitectura: contrato MarketDataProvider + ProviderRegistry; la identidad de instrumento incluye proveedor, mercado y símbolo.
- Proveedores adicionales: Por definir; deben implementarse como adaptadores independientes.
- Motor de gráficos: Por definir.
- Persistencia: Por definir.

## Alcance inicial
- Layout y navegación de la aplicación.
- Header y modales.
- Watchlist y RightToolbar.
- Navegación por teclado.
- Temas claro/oscuro.
- No incluye trading, conexión a cuentas, cálculo real de indicadores ni renderer de gráficos.

## Decisiones pendientes
- Proveedores y licencias de datos.
- Persistencia, privacidad y telemetría.
- Actualizaciones y distribución.
- Licencia final, requisitos mínimos de SO y métricas de rendimiento.
