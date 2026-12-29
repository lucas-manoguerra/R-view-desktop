# Contribuir

Gracias por tu interés en R-view-desktop. El proyecto está en etapa temprana y prioriza cambios pequeños, verificables y coherentes con la especificación.

## Antes de abrir un PR

- Para cambios de alcance, arquitectura, dependencias o comportamiento observable, abre primero una issue o explica la motivación y alternativas en el PR.
- Lee [AGENTS.md](AGENTS.md), la [especificación de interfaz](docs/ui/interface-specification.md) y la [política de dependencias](docs/dependencies/policy.md).
- No conviertas requisitos marcados **Por definir** en decisiones implícitas.
- Evita añadir proveedores, telemetría, persistencia o funciones de trading sin una decisión explícita.

## Calidad

Ejecuta, cuando sea aplicable:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
cargo test --doc
cargo deny check
cargo audit
```

Incluye pruebas para nuevos comportamientos, errores y regresiones. No incluyas secretos, tokens, datos privados ni archivos locales.

## Pull requests de Dependabot

Los PRs de Dependabot ejecutan los mismos workflows de CI y auditoría que cualquier otro PR. No necesitan secretos ni permisos de escritura. Revisa especialmente cambios mayores, cambios de MSRV, licencias, features y dependencias transitivas. El proyecto no habilita auto-merge: el mantenedor revisa y fusiona manualmente después de comprobar los checks.

## Descripción del PR

Explica el problema, la solución, las alternativas consideradas, el alcance, los riesgos, las pruebas ejecutadas y cualquier validación pendiente.
