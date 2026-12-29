# Política de dependencias

Cada dependencia directa debe resolver una necesidad real del producto. Antes de añadirla, evalúa:

- Alternativas de la biblioteca estándar y de dependencias ya existentes.
- Mantenimiento, actividad, bus factor y compatibilidad con Rust 1.89.
- Licencia SPDX y obligaciones de distribución.
- Avisos de seguridad y estado de mantenimiento.
- Dependencias transitivas, duplicación de versiones y fuentes.
- Features activadas, tamaño del binario, tiempo de compilación y coste de mantenimiento.
- Impacto sobre Windows y Linux.

## CPUI

CPUI es la dependencia de UI elegida para el prototipo. Sus dependencias transitivas de renderizado e iconos no deben añadirse como dependencias directas salvo que el código use sus APIs directamente.

## Automatización

- Dependabot actualiza semanalmente Cargo y GitHub Actions.
- Las actualizaciones patch/minor se agrupan; las major y las de seguridad quedan en grupos separados.
- Todo PR de Dependabot debe superar CI y auditoría de dependencias.
- No se habilita auto-merge ni se aprueban automáticamente cambios de dependencias.
- `cargo audit` revisa avisos RustSec.
- `cargo deny check` revisa avisos, licencias, fuentes y duplicación.

## Licencias

La allowlist de `deny.toml` es explícita y no debe ampliarse para silenciar fallos. Cada nueva licencia debe revisarse por texto, compatibilidad y obligaciones antes de añadirse. Las excepciones por crate deben ser específicas y justificadas; por ejemplo, `CDLA-Permissive-2.0` se admite solo para los paquetes `webpki-roots` y `webpki-root-certs`, que distribuyen conjuntos de certificados CA como datos, no código fuente.

La licencia del producto continúa **Por definir**. El archivo LICENSE heredado de la plantilla debe revisarse antes de cualquier distribución; no se debe inferir una licencia del paquete a partir de una allowlist de dependencias.
