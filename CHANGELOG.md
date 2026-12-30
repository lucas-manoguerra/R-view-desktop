# Changelog

Los cambios notables se documentan aquí. Se sigue una convención inspirada en Keep a Changelog; el esquema de versionado de la aplicación se confirmará antes de distribuir.

## [Unreleased]

### Added
- Especificación funcional inicial de la interfaz.
- Shell inicial de escritorio con CPUI.
- CI para Windows y Linux, comprobación MSRV y auditoría de dependencias.
- Configuración de Dependabot para Cargo y GitHub Actions.
- Contrato de proveedores, registro extensible y adaptador Binance Spot público (REST + WebSocket).
- Búsqueda real de instrumentos, cotización inicial, 500 velas históricas y actualización de vela activa.
- Cotizaciones y variación porcentual de 24 h en Watchlist con streams combinados por proveedor.
- Referencias visuales del usuario y documentación de arquitectura de datos.

### Changed
- Adaptación de documentación y automatización desde la plantilla Rust al producto R-view-desktop.
- Eliminación de flujos de release de crates que no corresponden a una aplicación de escritorio.

### Por definir
- Licencia definitiva.
- Formatos de distribución y actualización.
- Persistencia y privacidad.
- Incorporación de proveedores adicionales y sus licencias.
