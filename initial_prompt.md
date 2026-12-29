# Definición inicial — R-view-desktop

## Identidad
- Nombre: R-view-desktop
- Descripción: terminal de trading enfocada en el análisis de gráficos financieros.
- Tipo: aplicación de escritorio.
- Repositorio: https://github.com/lucas-manoguerra/R-view-desktop
- Licencia: Por definir (la plantilla propone MIT; confirmar antes de distribuir).

## Plataformas y calidad
- Targets iniciales: Windows y Linux (Ubuntu).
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
- Framework UI solicitado: cpui, cpui-render y cpui-icons.
- Versiones, APIs y compatibilidad de crates: Por verificar antes de incorporarlos.
- Arquitectura inicial: un crate, con módulos cohesionados. Crear un workspace solo si aparece una necesidad concreta.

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
- No incluye por ahora datos de mercado, trading, ni motor de gráficos.

## Decisiones pendientes
- Framework de ventana y backend exactos.
- Proveedores y licencias de datos.
- Persistencia, privacidad y telemetría.
- Actualizaciones y distribución.
- Licencia final, requisitos mínimos de SO y métricas de rendimiento.
