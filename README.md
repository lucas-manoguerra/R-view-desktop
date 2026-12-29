# R-view-desktop

R-view-desktop es una aplicación de escritorio en Rust orientada al análisis técnico de gráficos financieros.

**Estado:** prototipo temprano. El proyecto está construyendo primero la interfaz; todavía no integra un motor de gráficos, proveedores de datos ni ejecución de órdenes.

## Objetivos

- Windows y Linux (Ubuntu).
- Interfaz de análisis inspirada en TradingView, sin pretender replicar su producto.
- Bajo consumo de memoria y baja latencia como objetivos de ingeniería.
- Rust con CPUI para la interfaz nativa.
- Dependencias explícitas, auditadas y justificadas.
- Separación clara entre UI, estado de aplicación, lógica de dominio y adaptadores externos cuando estos se incorporen.

## Estado actual

La primera entrega de UI define:
- Ventana de escritorio y shell adaptable.
- Header con selección inicial de timeframe.
- DrawTools reservado a 40 px.
- Área de gráfico flexible con placeholder.
- RightToolbar fijada al borde derecho.
- Watchlist opcional entre el gráfico y RightToolbar.
- Datos de símbolos ficticios, claramente identificados como demo.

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

La licencia definitiva del producto está **Por definir**. El archivo de licencia heredado de la plantilla no debe interpretarse como una decisión final ni como autorización de distribución.
