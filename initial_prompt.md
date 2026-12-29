# Definición inicial — R-view-desktop

## Identidad
- Nombre: R-view-desktop.
- Descripción: aplicación de escritorio para análisis técnico de gráficos financieros.
- Repositorio: https://github.com/lucas-manoguerra/R-view-desktop.
- Licencia: **Por definir**. No hay una licencia de distribución adoptada.

## Plataformas y calidad
- Targets iniciales: Windows y Linux (Ubuntu).
- Rust edition 2024; MSRV 1.89.
- Rendimiento: bajo consumo de memoria y baja latencia como objetivos; presupuestos medibles Por definir.
- Seguridad: nivel acorde al producto; modelo de amenazas y almacenamiento sensible Por definir.
- Actualizaciones: comprobar e instalar actualizaciones disponibles; mecanismo, firma y política Por definir.
- Privacidad, telemetría y distribución: Por definir.

## UI y MVP
La especificación detallada está en [docs/ui/interface-specification.md](docs/ui/interface-specification.md).

Resumen del layout: Header arriba. Debajo, DrawTools de 40 px, Chart flexible, Sidebar opcional y RightToolbar anclada al borde derecho. El Sidebar se inserta entre Chart y RightToolbar y reduce el ancho del Chart; nunca lo cubre. El primer panel es Watchlist.

El prototipo utiliza datos simulados. El motor de gráficos se desarrollará después de validar la UI.

## Stack técnico
- Lenguaje: Rust.
- UI: CPUI 0.4.3.
- CPUI ya incorpora sus crates de renderizado e iconos como dependencias transitivas; solo añadirlos directamente si el código usa sus APIs.
- Arquitectura inicial: un paquete Rust con módulos cohesionados. Crear un workspace solo si aparece una necesidad concreta.

## Integraciones
- Proveedores de símbolos/datos: Por definir.
- Motor de gráficos: Por definir.
- Persistencia: Por definir.

## Alcance inicial
- Layout y navegación de la aplicación.
- Header y modales.
- Watchlist y RightToolbar.
- Navegación por teclado.
- Temas claro/oscuro.
- No incluye por ahora datos de mercado, trading ni motor de gráficos.

## Decisiones pendientes
- Proveedores y licencias de datos.
- Persistencia, privacidad y telemetría.
- Actualizaciones y distribución.
- Licencia final, requisitos mínimos de SO y métricas de rendimiento.
