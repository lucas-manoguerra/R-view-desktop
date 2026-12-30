# R-view-desktop — Especificación de interfaz

**Estado:** especificación del MVP en evolución

**Alcance actual:** shell UI y primer adaptador público Binance Spot; el renderer de gráficos sigue pendiente.

## 1. Producto

R-view-desktop es una aplicación de escritorio multiplataforma orientada al análisis de gráficos de trading. Las plataformas objetivo iniciales son Windows y Linux (Ubuntu). La referencia visual es TradingView; se toma como inspiración de interacción y densidad de información, no como requisito de copiar su diseño.

La prioridad es una interfaz funcional y adaptable. Binance Spot aporta el primer catálogo de instrumentos, histórico y stream de velas; los modelos y contratos de dominio permiten añadir otros proveedores sin acoplar la UI a sus payloads.

## 2. Principios de interfaz

- La ventana debe adaptarse al espacio disponible; no fijar el ancho del gráfico.
- El gráfico ocupa todo el espacio flexible restante.
- Los paneles laterales consumen espacio del gráfico, no se superponen sobre él.
- La barra de herramientas derecha permanece anclada al borde derecho.
- Elegir el componente CPUI según la interacción: `Select` para opciones acotadas, `DropdownMenu` para acciones y `Dialog` solo para flujos complejos que necesitan una ventana independiente.
- Los buscadores deben soportar teclado además de ratón.
- Los estados vacíos y placeholders deben distinguirse claramente de las cotizaciones y velas reales.
- No asumir proveedores adicionales, persistencia, sincronización ni políticas de privacidad todavía no definidas.

## 3. Estructura principal

La ventana se divide en dos bandas verticales:

1. Header superior, a todo el ancho.
2. Área de trabajo, ocupando el alto restante.

El área de trabajo se compone horizontalmente y en este orden:

`DrawTools (37 px) | Chart (flex) | Sidebar (opcional) | RightToolbar (37 px)`

### 3.1 DrawTools

- Ancho inicial: 37 px.
- Alto: todo el alto del área de trabajo.
- Presenta herramientas compactas seleccionables: cursor, cruz, línea de tendencia, línea horizontal, rayo, pincel, texto y medición.
- La herramienta activa se distingue visualmente y puede volver a Cursor.
- La selección es estado de UI; la interacción de dibujo sobre el chart queda pendiente de integrar el renderer.

### 3.2 Chart

- Ocupa todo el ancho flexible restante.
- Su ancho cambia cuando se abre o cierra el sidebar.
- En esta fase es un área vacía/placeholder.
- No implementar todavía renderizado de velas, escalas, indicadores ni interacción de chart.

### 3.3 RightToolbar

- Permanece anclada al borde derecho de la ventana.
- No se desplaza cuando se abre o cierra el sidebar.
- Contiene botones compactos con tooltip para acceder a los paneles y acciones laterales.
- Watchlist permite mostrar/ocultar el sidebar; Indicators abre el catálogo existente y Search abre el buscador de instrumentos.
- Los paneles adicionales se incorporarán cuando exista su funcionalidad real.

### 3.4 Sidebar

- Se inserta inmediatamente a la izquierda de RightToolbar y a la derecha del Chart.
- Al abrirse reduce el ancho disponible del Chart; no lo cubre ni lo desplaza fuera de la ventana.
- Ancho configurable: **Por definir**.
- Puede cerrarse desde el control correspondiente.
- En el primer MVP implementa Watchlist.
- La Watchlist se muestra abierta al iniciar para ofrecer contexto de mercado inmediato; el usuario puede cerrarla desde el panel o la RightToolbar.
- Las filas de instrumentos permiten seleccionar el activo y actualizar el contexto del gráfico.
- Las cotizaciones se presentan en columnas compactas (último precio y variación porcentual), con estados de conexión visibles.

## 4. Header

El header contiene, de izquierda a derecha:

### 4.1 Menú de aplicación

Un botón de aplicación abre un `DropdownMenu` de CPUI con acciones implementadas para mostrar/ocultar Watchlist y abrir Search Symbols. Las opciones futuras (configuración, tema, pantalla completa, idioma y atajos) se incorporarán cuando tengan comportamiento definido; no se presentan como acciones activas antes de tiempo.

### 4.2 Búsqueda de símbolos

- Abre el modal **Search Symbols**.
- Consulta el catálogo de los proveedores registrados.
- Cada resultado identifica proveedor y tipo de mercado; el símbolo por sí solo no es una identidad global.
- La navegación por resultados funciona con flechas y Enter selecciona el resultado activo.
- Al seleccionar, actualiza el instrumento activo y cierra el modal.
- Binance Spot es el primer proveedor conectado mediante endpoints públicos; no requiere API key.

### 4.3 Símbolos recientes

- Abre un `DropdownMenu` separado del buscador general.
- Incluye búsqueda dentro del menú y lista instrumentos por fecha, más recientes primero.
- Flechas arriba/abajo cambian el resultado activo y Enter selecciona.
- Al seleccionar, cambia el instrumento activo del gráfico.

### 4.4 Timeframes

- Usar un `DropdownMenu` agrupado por unidades (minutos, horas, días/semanas/meses), sin abrir un modal.
- La barra de favoritos se ordena de menor a mayor duración.
- El timeframe activo permanece visible y se distingue sutilmente aunque no sea favorito.
- Seleccionar un timeframe no implica añadirlo a favoritos.
- Una estrella junto al dropdown marca o desmarca el timeframe actualmente seleccionado.
- Los intervalos disponibles deben respetar las capacidades del proveedor activo; cada adaptador traduce el intervalo común a su formato sin perder distinciones como `1m` (minuto) y `1M` (mes).

### 4.5 Tipo de gráfico

Usar un `Select` de CPUI para elegir entre velas, línea, área, Heikin Ashi e histograma. La representación real se posterga hasta integrar el motor de gráficos.

### 4.6 Indicadores

- Abre el modal de indicadores.
- Sidebar izquierdo con las secciones Todos y Favoritos.
- Panel derecho con input de búsqueda y lista de indicadores.
- Búsqueda y navegación por teclado.
- Click o Enter agrega el indicador al gráfico.
- **Agregar un indicador no cierra el modal**: debe ser posible agregar varios indicadores, incluso repetidos, en una misma sesión.
- Catálogo y parámetros de indicadores: **Por definir**.

## 5. Watchlist

La Watchlist se abre desde el único botón inicial de RightToolbar.

- Usar un `Select` de CPUI para elegir una watchlist.
- Un `DropdownMenu` asociado al selector ofrece crear una watchlist nueva y eliminar la actual.
- La creación se realiza con un campo de texto inline en el sidebar, no con un diálogo.
- Los nombres deben ser no vacíos y únicos (sin distinguir mayúsculas/minúsculas).
- La lista recién creada queda seleccionada y empieza vacía.
- No se permite eliminar la última watchlist.
- Junto al selector hay un botón que abre un modal de búsqueda de símbolos.
- Este buscador reutiliza la interacción de búsqueda de símbolos, pero con contexto de acción distinto.
- Al seleccionar un símbolo, se agrega a la watchlist activa.
- **El modal permanece abierto** después de agregar un símbolo para permitir agregar varios.
- Cada elemento se identifica por proveedor + mercado + símbolo.
- La búsqueda consulta instrumentos de los proveedores registrados y los añade a la Watchlist activa sin cerrar el modal.
- Precio y variación porcentual de 24 h se reciben por streams combinados agrupados por proveedor.
- Persistencia y reglas avanzadas de agrupación: **Por definir**.

## 6. Comportamiento de diálogos, menús y teclado

Los diálogos se reservan para buscadores y flujos complejos. Los menús y selectores usan los componentes nativos de CPUI. Los buscadores deben ofrecer un comportamiento consistente:

- Campo de búsqueda enfocable al abrir, cuando corresponda.
- Flecha arriba/abajo para cambiar el resultado activo.
- Enter para confirmar.
- Escape para cerrar, salvo que un control interno tenga una interacción de teclado explícitamente prioritaria.
- El resultado activo debe tener un indicador visual perceptible.
- Mantener separados los contextos de acción: cambiar el gráfico, agregar a Watchlist y consultar recientes.

Excepción deliberada: el modal de indicadores y el modal de búsqueda usado desde Watchlist permanecen abiertos tras una selección.

## 7. Estado inicial de aplicación

El estado de UI debe representar, como mínimo:

- Instrumento activo (proveedor + mercado + símbolo).
- Timeframe activo.
- Tipo de gráfico activo.
- Tema activo.
- Modal activo.
- Símbolos recientes.
- Panel lateral activo y estado abierto/cerrado.
- Watchlists y watchlist activa.
- Favoritos de timeframes.
- Favoritos de indicadores.
- Visibilidad de DrawTools.

La forma concreta de los tipos y la gestión del estado se decidirán durante la implementación, evitando introducir abstracciones antes de necesitarlas.

## 8. Fuera de alcance del prototipo inicial

- Motor de gráficos y renderizado del histórico/stream de velas.
- Integración con brokers y ejecución de órdenes.
- Cálculo real de indicadores.
- Persistencia definitiva y sincronización.
- Sistema de cuentas/autenticación.
- Actualizador automático de la aplicación.
- Política final de privacidad, telemetría y distribución.

## 9. Requisitos no funcionales iniciales

- Sistemas objetivo: Windows y Linux (Ubuntu).
- Uso moderado de memoria y baja latencia como objetivos de diseño; métricas y presupuestos: **Por definir**.
- Seguridad acorde a una aplicación de escritorio que podrá manejar datos de mercado; modelo de amenazas y almacenamiento sensible: **Por definir**.
- Mantener dependencias justificadas, con features mínimos.
- Evitar trabajo costoso en el hilo de UI; las decisiones concretas dependerán de las capacidades verificadas del framework.

## 10. Decisiones pendientes

- Motor de gráficos.
- Incorporación y evaluación de proveedores adicionales, sus mercados soportados, límites y licencias.
- Persistencia local y formato de configuración.
- Política de privacidad y telemetría.
- Mecanismo de actualizaciones y firma de artefactos.
- Ancho mínimo y configurable del sidebar.
- Catálogos de símbolos, timeframes e indicadores.
- Idiomas soportados.
- Licencia definitiva del producto; confirmar antes de distribuir.
- Requisitos mínimos de Windows y Ubuntu.
- Métricas cuantitativas de rendimiento.

## 11. Criterios de aceptación del primer prototipo

- [ ] La ventana muestra Header y área de trabajo, con Watchlist abierta inicialmente.
- [ ] Las filas de Watchlist seleccionan el instrumento activo sin crear una nueva conexión por símbolo.
- [ ] DrawTools reserva 37 px.
- [ ] Chart ocupa el espacio flexible.
- [ ] RightToolbar permanece pegada al borde derecho.
- [ ] Abrir Watchlist inserta Sidebar entre Chart y RightToolbar y reduce Chart.
- [ ] Cerrar Watchlist devuelve el espacio al Chart.
- [ ] Los modales se pueden abrir y cerrar.
- [ ] La búsqueda general cambia el símbolo y cierra el modal.
- [ ] La búsqueda de Watchlist agrega símbolos sin cerrar el modal.
- [ ] Se pueden crear, seleccionar y eliminar watchlists.
- [ ] Los nombres de watchlist no pueden estar vacíos ni duplicarse.
- [ ] Siempre permanece al menos una watchlist.
- [ ] El modal de indicadores permite agregar varios elementos sin cerrarse.
- [ ] Las interacciones principales de búsqueda funcionan con teclado.
- [ ] Búsqueda, ticker inicial, histórico y stream público de Binance Spot funcionan sin API key.
- [ ] Los datos muestran proveedor/mercado y los placeholders no se presentan como cotizaciones reales.
- [ ] El renderer de gráficos debe consumir velas normalizadas del proveedor activo.
