# ADR-004: CPUI Painter como backend inicial de renderizado

- Estado: Aceptado para la primera integración; sujeto a benchmarks.
- Fecha: 2026-12-29
- Backend: CPUI 0.4.3 (`Ui::canvas` / `Painter`)

## Contexto

El motor debe dibujar gráficos financieros con coordenadas, texto, líneas,
rectángulos, paths, capas y actualizaciones frecuentes. La aplicación ya usa
CPUI y debe evitar mantener dos sistemas de ventanas o superficies gráficas
sin una ventaja medible.

## Evidencia técnica revisada

La API pública de CPUI 0.4.3 expone:

- `Ui::canvas(...).paint(|painter| ...)` para registrar comandos de dibujo.
- `Painter::line`, `rect`, `rounded`, `fill_path`,
  `stroke_path`, `text` y `measure`.
- `Painter::size` y `Painter::response` para dimensiones e interacción.
- `Canvas::track_pointer` para solicitar frames al mover el puntero.
- `Ui::custom_area` y `App::paint` como ruta de menor nivel.
- CPUI documenta renderizado CPU y ausencia de contexto GPU.

## Decisión

Usar CPUI Painter como primer backend del chart, detrás de un adaptador
específico de la aplicación. El crate `rview-charts` no dependerá de CPUI:
producirá geometría/comandos neutrales y conservará sus escalas, datos,
layout e interacción independientes del host.

Comenzar con Canvas/Painter por su API de alto nivel y ergonomía. Evaluar
`custom_area`/`Frame` para rutas de alto volumen si los benchmarks
demuestran que reduce coste de comandos o mejora el frame time.

No adoptar wgpu, Skia, femtovg ni otro backend alternativo sin una prueba
comparativa que demuestre una mejora real en Windows y Linux.

## Riesgos y mitigaciones

- CPU-bound en grandes historiales: renderizar sólo el rango visible y evitar
  recrear geometría inmutable; medir 1k, 10k y 100k barras.
- Coste de comandos: agrupar paths y evaluar custom_area si Painter no alcanza
  los objetivos de latencia.
- Texto y antialiasing: validar densidad DPI, formatos numéricos y legibilidad.
- Interacción: track_pointer puede aumentar frecuencia de frames; activarlo
  cuando el crosshair o una herramienta lo necesite, no globalmente.
- Acoplamiento: CPUI sólo se importa desde el adaptador host; no desde el core.

## Criterios para reconsiderar

Revisar la decisión si los benchmarks muestran incumplimiento sostenido de
objetivos de fluidez, limitaciones de clipping/composición, precisión visual
insuficiente o falta de una capacidad necesaria. Registrar la comparación y
mediciones antes de sustituir el backend.
