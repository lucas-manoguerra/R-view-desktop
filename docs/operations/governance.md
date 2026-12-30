# Gobernanza del proyecto

## Responsable

El proyecto se mantiene inicialmente bajo un único mantenedor. Esa persona es la autoridad de aprobación; no se requiere una segunda revisión ficticia.

## Pull requests

Todos los PRs deben superar los checks automatizados aplicables y recibir revisión del mantenedor antes de integrarse. Los PRs de Dependabot no son una excepción: CI y auditoría se ejecutan automáticamente con permisos de solo lectura, y la fusión es manual.

## Acciones que requieren aprobación explícita

El agente puede preparar cambios y ejecutar validaciones no destructivas dentro del alcance autorizado. Debe detenerse y pedir aprobación al mantenedor antes de:

- Publicar paquetes o binarios.
- Crear o mover tags y GitHub Releases.
- Habilitar permisos de escritura, secretos o attestations en workflows.
- Firmar artefactos usando credenciales o identidades del proyecto.
- Eliminar recursos, reescribir historia compartida o ejecutar operaciones irreversibles.
- Cambiar la protección de ramas o el modelo de acceso.

Una aprobación explícita del único mantenedor es suficiente.

## Evidencia mínima

Presenta el diff, artefactos, resultados observados de CI, riesgos y la acción concreta. Si una validación sigue pendiente o falló, indícalo sin presentarla como aprobada.
