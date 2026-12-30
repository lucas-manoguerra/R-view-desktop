# ADR-002: Arquitectura de proveedores de datos de mercado

- Estado: Aceptado
- Fecha: 2026-12-29
- Responsables: Mantenedor del proyecto

## Contexto

R-view-desktop necesita datos históricos y en tiempo real. Binance es el primer proveedor elegido para el prototipo, pero el producto deberá admitir múltiples exchanges y posiblemente proveedores de Forex, acciones e índices. Los símbolos no son únicos entre proveedores ni entre tipos de mercado.

## Decisión

- Definir tipos de dominio independientes del proveedor: `Instrument`, `MarketKind`, `Timeframe`, `Candle` y `MarketQuote`.
- Identificar instrumentos mediante proveedor + mercado + símbolo.
- Definir el puerto asíncrono `MarketDataProvider` y un `ProviderRegistry` para registrar adaptadores.
- Normalizar los datos en el adaptador antes de exponerlos a UI/features.
- Usar decimales de precisión fija para precios y volúmenes.
- Ejecutar red y WebSockets en un worker Tokio separado del hilo de CPUI.
- Empezar con Binance Spot y endpoints públicos de market data, sin credenciales.
- Tratar la conexión sin API key como acceso técnico, no como una licencia comercial; el uso queda limitado a desarrollo no comercial hasta revisar los términos y obtener los permisos aplicables.

## Consecuencias

- La UI y futuras implementaciones del chart no dependen de payloads Binance.
- Cada proveedor puede tener reglas propias de símbolos, intervalos, límites, autenticación y reconexión.
- El tipo de mercado forma parte de la identidad del instrumento.
- Binance Spot no debe confundirse con Binance Futures; serán adaptadores/configuraciones distintos.
- Las credenciales privadas, cuentas y trading quedan fuera del alcance de esta integración pública.
- La capa común no debe forzar características que un proveedor no ofrezca; las capacidades deben ampliarse explícitamente cuando haya más adaptadores.
