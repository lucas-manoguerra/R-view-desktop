# Seguridad de la cadena de suministro

## Dependencias

Cada PR, incluidos los de Dependabot, ejecuta:
- CI en Ubuntu y Windows.
- RustSec mediante `cargo audit`.
- `cargo deny check` para licencias, fuentes, advisories y versiones duplicadas.

La auditoría genera un lockfile en el runner para resolver el grafo de la ejecución. Al tratarse de una aplicación de escritorio, se debe versionar Cargo.lock en cuanto se disponga de una resolución validada y se confirme la compilación local/CI. Nunca edites el lockfile manualmente.

## GitHub Actions

Dependabot actualiza semanalmente las referencias de GitHub Actions. Revisa cambios de permisos, entradas, outputs y comportamiento de cada action; no aceptes una actualización únicamente por ser automática.

Los workflows usan permisos mínimos, checkout sin persistir credenciales y no exponen secretos a código de pull requests. No se usa `pull_request_target` para ejecutar código del PR.

## Artefactos y procedencia

El formato de distribución, firma, SBOM y attestations de binarios está **Por definir**. La plantilla original generaba paquetes fuente Cargo, SBOM y attestations de crates; esos flujos no representan el producto de escritorio y se han retirado hasta definir el proceso real de distribución.

Cuando se elija el formato de distribución, documenta targets, toolchain, dependencias del sistema, checksums, SBOM, firma y verificación de procedencia. Un checksum no demuestra identidad del publicador; una attestation no demuestra que el software sea seguro.
