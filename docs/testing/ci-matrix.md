# Matriz de CI

La matriz de producto inicial cubre los dos sistemas operativos objetivo: Ubuntu/Linux y Windows. macOS no se declara plataforma soportada en esta etapa.

En cada PR:
- Ubuntu y Windows ejecutan Clippy y tests.
- Ubuntu ejecuta rustfmt y los tests auxiliares Python.
- Una tarea separada comprueba MSRV Rust 1.89.
- La auditoría de dependencias ejecuta RustSec y cargo-deny.

Los PRs de Dependabot usan el evento `pull_request` y reciben la misma matriz. Los workflows solo requieren permisos de lectura y no dependen de secretos. No uses `pull_request_target` para compilar código de un PR.

Añade targets o empaquetado solo cuando se haya definido el formato de distribución y exista un runner adecuado para validar los artefactos.
