# Arquitectura de datos de mercado

## Objetivos

- Mantener la UI y el motor de gráficos independientes de cada proveedor.
- Identificar instrumentos por proveedor, mercado y símbolo; el símbolo por sí solo no es una identidad global.
- Normalizar precios y volúmenes con decimal de precisión fija.
- Ejecutar I/O de red fuera del hilo de CPUI.
- Permitir incorporar proveedores sin introducir dependencias de un exchange en las features.

## Modelo común

- `MarketProviderId`: identificador estable del adaptador (por ejemplo, `binance`).
- `MarketKind`: Spot, futuros USD-M, futuros COIN-M, Forex, Equity o Index.
- `Instrument`: proveedor, mercado, símbolo y metadatos base/cotizada.
- `Timeframe`: intervalo normalizado como valor de dominio; cada adaptador traduce el formato del proveedor.
- `Candle` y `MarketQuote`: valores decimales exactos y timestamps UTC en milisegundos.

Un instrumento se distingue por proveedor + mercado + símbolo. Dos mercados pueden compartir el texto `BTCUSDT` sin representar el mismo instrumento.

## Contrato de proveedor

`MarketDataProvider` define búsqueda de instrumentos, histórico de velas, cotización individual, suscripción a velas y suscripción a cotizaciones agrupadas. Los adaptadores convierten los payloads externos a los tipos de dominio antes de publicarlos. `MarketDataClient::start_with_registry` permite inyectar un registro con varios adaptadores; los instrumentos se agrupan por proveedor para reducir conexiones y llamadas REST.

`ProviderRegistry` registra adaptadores por ID. `MarketDataClient` resuelve el proveedor seleccionado y comunica eventos normalizados a la UI. La aplicación no debe consultar APIs de exchanges directamente desde componentes CPUI.

## Binance Spot inicial

La primera implementación utiliza exclusivamente datos públicos Spot:

- REST: `https://data-api.binance.vision`
- WebSocket: `wss://data-stream.binance.vision/ws`
- `GET /api/v3/exchangeInfo`: catálogo de símbolos Spot, cacheado en memoria.
- `GET /api/v3/ticker/24hr`: precio y variación porcentual de 24 h; los símbolos de Watchlist se consultan en lotes de hasta 20.
- `GET /api/v3/klines`: hasta 500 velas históricas por suscripción inicial.
- `<symbol>@kline_<interval>`: actualizaciones de la vela activa.
- `/<stream>` combinado con `<symbol>@ticker`: cotizaciones y variación de los instrumentos de Watchlist en una sola conexión por proveedor.

Estos endpoints públicos no requieren API key. No se implementan trading, órdenes, cuentas, balances ni User Data Streams.

El intervalo se traduce explícitamente: por ejemplo, `1D` de la UI se convierte en `1d` para Binance, mientras que `1M` conserva la M mayúscula para indicar un mes.

## Concurrencia y resiliencia

- Un worker Tokio separado evita bloquear el hilo de UI.
- La UI recibe eventos a través de un canal y los aplica durante el ciclo de renderizado.
- Cambiar símbolo, proveedor o timeframe reemplaza la suscripción anterior.
- La búsqueda tiene debounce y el catálogo de Binance se cachea para no consultar `exchangeInfo` en cada tecla.
- REST respeta `Retry-After` ante HTTP 429 y reintenta errores transitorios 5xx; no insiste ante un bloqueo 418.
- La conexión WebSocket responde Ping con Pong y se reconecta con backoff acotado.
- La conexión combinada se limita a 1000 streams (por debajo del máximo documentado de 1024).
- Errores de red se muestran como estado de conexión; nunca deben congelar la interfaz.

## Licencias y condiciones de uso

Que los endpoints públicos no requieran API key no significa que los datos puedan redistribuirse o utilizarse comercialmente sin restricciones. Los términos de Binance API Market Data publicados el 4 de diciembre de 2026 indican una licencia no comercial CC BY-NC-SA 4.0 y exigen un acuerdo escrito de licencia empresarial para usos comerciales; las condiciones también alcanzan datos derivados como gráficos e indicadores.

Por tanto, esta integración es para desarrollo y evaluación no comercial mientras se revisan las condiciones aplicables. Antes de distribuir R-view-desktop como producto comercial, mostrar feeds derivados a terceros o habilitar servicios monetizados, debe obtenerse asesoramiento legal y, si corresponde, una licencia de datos comercial de Binance. Cada proveedor futuro tendrá su propia revisión de términos, atribución, almacenamiento y redistribución.

## Referencias oficiales

- [Binance Market Data Only URLs](https://developers.binance.me/en/docs/products/spot/faqs/market_data_only)
- [Binance Spot WebSocket Streams](https://github.com/binance/binance-spot-api-docs/blob/master/web-socket-streams.md)
- [Binance API Market Data Terms](https://bin.bnbstatic.com/static/cms/cg08ou2ak0tn7mcplvfg/file/357e770240217327e18cb0709bffb5012253c00efaa7b52eb96add4d2fdb99c9.pdf)

## Estado y límites actuales

- Implementado: Binance Spot, búsqueda de instrumentos, ticker inicial, histórico y stream de velas del símbolo/timeframe activo.
- La Watchlist conserva proveedor, mercado y símbolo por instrumento y recibe precio/variación porcentual por streams combinados agrupados por proveedor.
- Las velas se reciben y almacenan en memoria; el motor de gráficos aún no las dibuja.
- La conexión combinada de Binance está limitada a 1000 instrumentos; los lotes REST se mantienen en 20 símbolos para controlar el peso de consulta.
- El registro permite futuros adaptadores, pero Binance Spot es el único proveedor registrado actualmente.
- No hay persistencia, sincronización ni almacenamiento histórico local todavía.

## Próximos pasos

1. Probar el ciclo completo REST + WebSocket en Linux/Ubuntu además de Windows.
2. Añadir persistencia y restauración de Watchlists, con caché y control de antigüedad de cotizaciones.
3. Mejorar búsqueda unificada con filtros por proveedor/mercado y paginación.
4. Añadir adaptadores separados para Binance USD-M Futures y otros proveedores.
5. Evaluar límites de conexión, rate limits y políticas de uso de cada proveedor antes de habilitarlo.
