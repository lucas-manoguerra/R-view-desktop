# Modelo de amenazas inicial

Este documento es un punto de partida, no una certificación ni una afirmación de que todos los flujos ya existan. Actualízalo al incorporar datos de mercado, persistencia, actualizaciones o integraciones.

## Activos a proteger

- Integridad del binario y del mecanismo de actualización.
- Configuración y preferencias locales del usuario.
- Watchlists y, si se incorporan, credenciales o tokens de proveedores.
- Integridad de los datos financieros mostrados y su procedencia.
- Disponibilidad y estabilidad de la aplicación.
- Privacidad de la actividad y datos locales del usuario.

## Límites de confianza

- Entradas de usuario: símbolos, búsquedas, configuración y archivos importados (si se implementan).
- Datos externos: proveedores de cotizaciones, metadatos e indicadores.
- Sistema operativo: archivos locales, permisos, procesos y almacenes de credenciales.
- Cadena de suministro: crates, GitHub Actions, artefactos y futuras actualizaciones.
- Integraciones futuras: servicios de datos y mecanismos de sincronización.

Los flujos concretos, datos sensibles, almacenamiento y proveedores futuros están **Por definir**. El primer adaptador realiza conexiones salientes TLS a `data-api.binance.vision` (HTTPS) y `data-stream.binance.vision` (WSS) para datos públicos Spot. No solicita API keys, no abre puertos entrantes y no implementa operaciones de cuenta ni trading.

## Amenazas a analizar

- Datos externos malformados, manipulados, obsoletos o con unidades incorrectas.
- Dependencias vulnerables o comprometidas.
- Sustitución de binarios o actualizaciones no auténticas.
- Exposición accidental de tokens o información privada en logs.
- Denegación de servicio por datos excesivos, bucles de renderizado o entradas patológicas.
- Diferencias de permisos y rutas entre Windows y Linux.

## Mitigaciones iniciales

- Validar entradas y límites antes de procesar datos externos.
- Mantener dependencias mínimas y auditar avisos, licencias y fuentes.
- No introducir secretos ni telemetría por defecto.
- Aplicar permisos mínimos a workflows y no exponer secretos a código de PR.
- Definir firma, verificación y rollback antes de implementar actualizaciones.
- Medir consumo de memoria y latencia con escenarios reproducibles antes de declarar garantías.

## Registro de riesgos

| Activo / límite | Amenaza | Probabilidad | Impacto | Mitigación | Estado |
|---|---|---|---|---|---|
| Actualizaciones | Binario o actualización no auténtica | Por definir | Alto | Firma y verificación pendientes de diseño | Abierto |
| Datos externos | Cotizaciones malformadas o manipuladas | Por definir | Alto | Validación y procedencia pendientes | Abierto |
| Dependencias | Vulnerabilidad transitiva | Por definir | Medio/alto | cargo audit, cargo-deny y revisión de PR | Mitigación inicial |
| Privacidad local | Exposición de preferencias o credenciales futuras | Por definir | Por definir | Modelo de datos y almacenamiento pendientes | Abierto |
