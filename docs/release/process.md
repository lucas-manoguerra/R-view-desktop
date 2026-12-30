# Proceso de distribución

## Estado actual

La distribución del producto está **Por definir**. R-view-desktop es una aplicación de escritorio, no una biblioteca destinada a crates.io. Por ello, no se publican paquetes Cargo ni se generan instaladores automáticamente.

## Decisiones pendientes

Antes de automatizar releases, el mantenedor debe definir:
- Formato Windows (por ejemplo, instalador o paquete portable).
- Formato Linux (por ejemplo, AppImage, DEB u otro).
- Targets y arquitecturas oficialmente soportados.
- Requisitos de runtime y bibliotecas del sistema.
- Firma de binarios y gestión de claves.
- Canal y mecanismo de actualización.
- Política de versiones, checksums, SBOM y attestations.
- Retención, rollback y publicación.

## Validación previa

Cada release futura debe partir de un commit revisado y CI verde en Windows y Linux. Debe incluir changelog, versión, artefactos verificables, avisos de licencia y evidencia de pruebas en los sistemas objetivo.

No se debe crear ni publicar un release, tag o artefacto distribuible sin aprobación explícita del mantenedor.
