# Informes de auditoría

Los scripts `scripts/audit.sh` y `scripts/audit.ps1` ejecutan las verificaciones locales y guardan un informe de texto en `reports/`. Los informes no deben contener secretos, tokens, credenciales ni datos personales.

## Uso

- Linux: `bash scripts/audit.sh`
- Windows PowerShell: `./scripts/audit.ps1`

Los scripts ejecutan formato, Clippy, tests, doctests y generación de documentación. Si `cargo-deny` o `cargo-audit` no están instalados, sus controles se marcan como SKIP; instala las herramientas y ejecuta `cargo deny check` y `cargo audit` para cubrirlos.

## Interpretación

Cada control debe quedar como:

- PASS: el comando terminó con código cero.
- FAIL: el comando terminó con código distinto de cero.
- SKIP: no se ejecutó por una condición explícita, como herramienta ausente.
- NOT APPLICABLE: el control no corresponde a la forma o alcance del proyecto.
- BLOCKED: no pudo ejecutarse por falta de baseline, permisos o prerequisitos.

Un informe global PASS significa únicamente que todos los controles ejecutados por ese script pasaron; no implica que los controles marcados SKIP estén cubiertos ni garantiza ausencia de defectos.

## Registro y retención

Registra fecha UTC, commit, alcance, sistema operativo, versiones de herramientas, comandos, resultados, hallazgos, severidad, responsable y remediación. Conserva informes según la política del proyecto. Revisa antes de compartirlos y no los publiques si contienen información sensible.

## Revisión humana

La auditoría automatizada complementa, pero no sustituye, revisión de diseño, threat modeling, revisión de dependencias, pruebas en plataformas soportadas y aprobación del mantenedor.
