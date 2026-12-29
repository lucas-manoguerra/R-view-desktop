# Estrategia de pruebas

Las pruebas se derivan de requisitos de producto, invariantes de UI y riesgos. No se persigue cobertura sin significado.

## Pruebas automatizadas

- **Unitarias:** estado de aplicación, transiciones de acciones, orden de símbolos recientes, favoritos y reglas de watchlists.
- **Integración:** contratos entre features y servicios; usa dobles para proveedores externos.
- **Regresión:** cada bug corregido debe tener un test determinista que lo reproduzca.
- **Propiedades:** úsala cuando haya reglas generales de ordenación, parsing, rangos o transformaciones con entradas amplias.
- **Documentación:** ejemplos de APIs públicas deben compilar.
- **Seguridad:** RustSec y cargo-deny se ejecutan en el pipeline.

## Pruebas de interfaz

Cuando la infraestructura de pruebas de CPUI lo permita, valida interacciones mediante eventos reproducibles. Hasta entonces, realiza smoke tests manuales en Windows y Ubuntu para:
- Redimensionar la ventana y verificar que Chart conserva el espacio flexible.
- Abrir/cerrar Watchlist y comprobar que RightToolbar permanece fija.
- Verificar navegación por teclado y persistencia de los modales cuando así lo exige la especificación.
- Comprobar temas, escalado y legibilidad en ambos sistemas.

## Datos y servicios

- Las pruebas unitarias no acceden a la red ni a proveedores reales.
- Usa datos de mercado sintéticos y claramente identificados.
- Prueba datos ausentes, inválidos, atrasados y límites cuando se implemente la integración.
- No uses cotizaciones reales en tests que deban ser deterministas.

## Rendimiento

Cuando exista un flujo de gráficos medible, define escenarios reproducibles para memoria, tiempo de arranque, latencia de interacción y coste de renderizado. No declares objetivos cumplidos sin mediciones en hardware y sistemas operativos documentados.
