# ADR-003: Motor gráfico independiente en un crate Rust

- Estado: Aceptado
- Fecha: 2026-12-29
- Referencia de comportamiento: TradingView Lightweight Charts 5.4.0

## Contexto

R-view necesita un motor de gráficos financieros reutilizable y desacoplado de
CPUI y de los proveedores de datos. El objetivo es alcanzar paridad funcional
con Lightweight Charts 5.4.0 mediante una API idiomática de Rust.

## Decisión

- Crear el crate independiente crates/rview-charts dentro del Cargo workspace.
- Mantener el modelo, series, datos, escalas, interacción y renderizado dentro
  de límites modulares explícitos.
- No introducir dependencias de mercado, red o UI en el núcleo del chart.
- Usar la documentación y el comportamiento público de la versión 5.4.0 como
  especificación de compatibilidad.
- Implementar por hitos, con pruebas de comportamiento, Rustdoc y ejemplos.
- Seleccionar el backend gráfico mediante un ADR separado después de evaluar
  soporte Windows/Linux, DPI, rendimiento, pruebas y licencias.

## Consecuencias

- La aplicación podrá integrar el chart sin acoplar el modelo a CPUI.
- El crate puede reutilizarse en otros hosts y aplicaciones Rust.
- La paridad completa es un objetivo incremental, no una capacidad ya alcanzada.
- Las APIs JavaScript/DOM tendrán equivalentes idiomáticos de Rust y las
  diferencias quedarán documentadas.
