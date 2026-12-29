# Arquitectura inicial

## Estado

La aplicación se mantiene inicialmente en un único paquete Rust. No se crea un workspace hasta que exista una frontera real de compilación, distribución, reutilización o aislamiento.

## Dirección de dependencias prevista

- La composición de la aplicación conecta estado, UI y servicios.
- Los componentes de UI presentan estado y emiten acciones; no deben contener lógica financiera.
- Las features encapsulan comportamiento de producto (símbolos, watchlists, timeframes, indicadores y chart).
- Los servicios definen puertos para capacidades externas; los adaptadores concretos se añaden cuando se elija un proveedor.
- La plataforma encapsula diferencias específicas de Windows/Linux cuando sean necesarias.

## Restricciones

- El motor de gráficos y los proveedores de datos aún no existen.
- No se debe inventar una capa de dominio financiera antes de tener invariantes y requisitos.
- No se debe añadir persistencia ni sincronización hasta decidir modelo y privacidad.
- La UI inicial usa datos demo; deben distinguirse de datos de mercado reales.
- Mantén los módulos privados hasta que haya una API pública justificada.

## Validación

Usa `cargo tree`, tests de integración y revisión de módulos para verificar límites. Registra decisiones duraderas como ADR.
