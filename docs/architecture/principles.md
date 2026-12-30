# Arquitectura inicial

## Estado

La aplicación principal conserva su paquete Rust y comparte un Cargo workspace con crates independientes cuando existe una frontera real de reutilización, compilación o aislamiento. El motor gráfico vive en crates/rview-charts y no depende de la UI ni de proveedores.

## Dirección de dependencias prevista

- La composición de la aplicación conecta estado, UI y servicios.
- Los componentes de UI presentan estado y emiten acciones; no deben contener lógica financiera.
- Las features encapsulan comportamiento de producto (símbolos, watchlists, timeframes, indicadores y chart).
- Los servicios definen puertos para capacidades externas; los adaptadores concretos implementan contratos independientes del proveedor.
- La plataforma encapsula diferencias específicas de Windows/Linux cuando sean necesarias.

## Restricciones

- El motor de gráficos aún no existe; Binance Spot es el primer adaptador de datos de mercado.
- No se debe inventar una capa de dominio financiera antes de tener invariantes y requisitos.
- No se debe añadir persistencia ni sincronización hasta decidir modelo y privacidad.
- Los datos de mercado reales deben distinguirse de placeholders; las features no deben consumir payloads específicos de un proveedor.
- Mantén los módulos privados hasta que haya una API pública justificada.

## Validación

Usa `cargo tree`, tests de integración y revisión de módulos para verificar límites. Registra decisiones duraderas como ADR.
