# Instrucciones para agentes

## Contexto obligatorio
Lee README.md, Cargo.toml, este archivo y la documentación específica del área. Inspecciona el estado de Git y los contratos existentes antes de modificar. La aplicación es un terminal de escritorio para análisis de gráficos financieros; no asumas funciones de broker, ejecución de órdenes, cuentas, telemetría ni proveedores de datos.

## Requisitos de producto
- Objetivos de plataforma: Windows y Linux (Ubuntu).
- Rust edition 2024; MSRV 1.89.
- UI nativa basada en CPUI.
- Bajo consumo de memoria y baja latencia son objetivos, no afirmaciones de rendimiento sin mediciones.
- Prioriza el prototipo UI antes del motor de gráficos.
- Respeta la especificación en docs/ui/interface-specification.md.
- Los requisitos desconocidos deben seguir marcados **Por definir**. Pregunta antes de cerrar decisiones que afecten arquitectura, privacidad, persistencia o distribución.

## Ingeniería
- Privado por defecto; la API pública es un compromiso de compatibilidad.
- Prefiere la biblioteca estándar; justifica cada dependencia por necesidad, alternativas, mantenimiento, licencia, MSRV, seguridad y coste.
- Mantén activas solo las features necesarias.
- Modela invariantes con tipos y errores explícitos.
- Evita unwrap/expect en producción salvo invariantes demostrables y documentadas.
- No introduzcas unsafe, macros, capas o crates sin necesidad demostrada.
- No edites Cargo.lock manualmente.
- Mantén workflows con permisos mínimos; los PRs de terceros y Dependabot no deben recibir secretos ni permisos de escritura.

## Flujo obligatorio
1. Resume plan, alcance y riesgos.
2. Implementa cambios incrementales y acotados.
3. Añade pruebas de éxito, error, límites y regresión.
4. Ejecuta formato, Clippy, tests y rustdoc aplicables.
5. Ejecuta cargo deny y cargo audit si están instalados.
6. Revisa diff, API accidental, dependencias, secretos y documentación.
7. Informa únicamente comandos realmente ejecutados y sus resultados.

## Validación

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
cargo test --doc
cargo doc --no-deps
cargo deny check
cargo audit
```

Nunca declares un comando aprobado si no observaste su resultado. Consulta skills/ para procedimientos especializados. Las skills no sustituyen la aprobación humana para operaciones irreversibles.
