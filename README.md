# R-view-desktop

R-view-desktop es una aplicación de escritorio en Rust orientada al análisis técnico de gráficos financieros.

**Estado:** prototipo temprano. Ya integra datos públicos de Binance Spot mediante REST y WebSocket, además del shell inicial de UI. Todavía no integra un motor de gráficos ni ejecución de órdenes.

## Objetivos

- Windows y Linux (Ubuntu).
- Interfaz de análisis inspirada en TradingView, sin pretender replicar su producto.
- Bajo consumo de memoria y baja latencia como objetivos de ingeniería.
- Rust con CPUI para la interfaz nativa.
- Dependencias explícitas, auditadas y justificadas.
- Separación clara entre UI, estado de aplicación, modelos de dominio y adaptadores de proveedores de mercado.

## Estado actual

La primera entrega funcional incluye:
- Ventana de escritorio y shell adaptable.
- Header compacto con favoritos de timeframe y selectores CPUI.
- DrawTools y RightToolbar de 37 px; RightToolbar fijada al borde derecho.
- Área de gráfico flexible; el renderer sigue pendiente.
- Watchlist con identidad de instrumento (proveedor + mercado + símbolo).
- Búsqueda real del catálogo público de Binance Spot.
- Histórico de hasta 500 velas y stream WebSocket para el símbolo/timeframe activo.
- Watchlist con precio y variación porcentual de 24 h mediante ticker REST agrupado y stream combinado.
- Indicador de conexión y cotizaciones reales; no se dibujan velas hasta integrar el motor de gráficos.

La arquitectura de proveedores está descrita en [docs/architecture/market-data.md](docs/architecture/market-data.md). Binance Spot es el primer adaptador; el registro permite añadir otros proveedores.

**Importante:** el acceso público sin API key no implica permiso comercial o de redistribución. La integración Binance actual se limita a desarrollo/evaluación no comercial hasta revisar las condiciones de datos y obtener las licencias necesarias para cualquier uso comercial.

La especificación funcional está en [docs/ui/interface-specification.md](docs/ui/interface-specification.md). Los requisitos aún no decididos permanecen marcados como **Por definir**.

## Tecnología

- Rust edition 2024.
- MSRV: Rust 1.89.
- CPUI 0.4.3.
- Plataformas objetivo iniciales: Windows 10+ y Linux con glibc 2.28+.

## Desarrollo local

Instala Rust 1.89 o una versión estable posterior, y los requisitos nativos de CPUI para tu sistema operativo.

```bash
cargo run
```

Validaciones recomendadas:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
cargo test --doc
cargo deny check
cargo audit
```

## Estructura y decisiones

- [Especificación de interfaz](docs/ui/interface-specification.md)
- [Principios de arquitectura](docs/architecture/principles.md)
- [Arquitectura de datos de mercado](docs/architecture/market-data.md)
- [ADR-002: proveedores de datos](docs/decisions/002-market-data-providers.md)
- [Referencias visuales](reference/README.md)
- [Guardas de arquitectura](docs/architecture/guardrails.md)
- [Política de dependencias](docs/dependencies/policy.md)
- [Modelo de amenazas inicial](docs/security/threat-model.md)
- [Estrategia de pruebas](docs/testing/strategy.md)
- [Proceso de contribución](CONTRIBUTING.md)

Las decisiones de arquitectura se documentan como ADR en `docs/decisions/`. No se crean capas, crates ni integraciones sin una necesidad concreta.

## Automatización

GitHub Actions ejecuta formato, Clippy, tests y comprobaciones en Ubuntu y Windows para cada PR. Los PRs de Dependabot reciben los mismos checks con permisos de solo lectura. Dependabot revisa semanalmente las dependencias Cargo y las GitHub Actions; agrupa actualizaciones compatibles y separa las mayores y las de seguridad.

No se habilita auto-merge de dependencias: cada PR debe superar CI y ser revisado por el mantenedor.

## Distribución y licencia

El formato de distribución (instalador Windows, paquete Linux, AppImage, etc.), el mecanismo de actualización y la firma de artefactos están **Por definir**. No se publican paquetes automáticamente.

La licencia definitiva del producto está **Por definir**. El repositorio no incluye actualmente un archivo LICENSE; no se debe distribuir el software hasta adoptar una licencia.
