# ADR-001: Aplicación de escritorio Rust con CPUI en un único paquete

- Estado: Aceptado para el prototipo inicial
- Fecha: 2026-12-29
- Responsables: Mantenedor del proyecto

## Contexto

R-view-desktop es una aplicación de escritorio enfocada en análisis de gráficos financieros. La prioridad es validar la interfaz antes de implementar motor de gráficos, proveedores de datos, persistencia o distribución. Los targets iniciales son Windows y Linux.

## Opciones consideradas

- Crear un workspace con varios crates desde el inicio.
- Mantener un único paquete Rust y separar módulos según responsabilidades demostradas.
- Incorporar un framework de UI diferente o construir una capa propia.

## Decisión

Se utiliza un único paquete Rust, edition 2024, con MSRV 1.89 y CPUI 0.4.3 para la UI nativa. Los módulos permanecen privados por defecto. Los crates de renderizado e iconos que CPUI incorpora transitivamente no se añaden como dependencias directas salvo que el código consuma sus APIs directamente.

## Consecuencias

- Menos complejidad inicial y una sola matriz de compilación.
- Las fronteras de módulos se validan mediante contratos, tests y revisión.
- Se reconsiderará un workspace cuando exista una necesidad real de distribución, compilación, reutilización o aislamiento.
- Esta decisión no determina el motor de gráficos, proveedores de datos, persistencia, privacidad ni formato de distribución.
