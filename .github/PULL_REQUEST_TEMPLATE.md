## Objetivo

Describe el problema o necesidad del producto.

## Cambios

- 

## Validación

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --all-targets --all-features -- -D warnings`
- [ ] `cargo test --all-features`
- [ ] `cargo test --doc`
- [ ] `cargo deny check`
- [ ] `cargo audit`

## Interfaz y producto

- [ ] Respeta docs/ui/interface-specification.md.
- [ ] No convierte decisiones **Por definir** en requisitos implícitos.
- [ ] Los datos demo están identificados y no se presentan como datos de mercado.

## Dependencias y seguridad

- [ ] Justifiqué nuevas dependencias, features, licencia y MSRV.
- [ ] No agregué secretos ni permisos innecesarios.
- [ ] Documenté riesgos, compatibilidad y migraciones.
