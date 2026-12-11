# DECISIONES.md

Registro de decisiones no cubiertas por `PLANIFICACION.md` ni `DISENO.md`.

| Fecha | Decisión | Motivo |
|---|---|---|
| 2026-12-10 | Los crates se llaman `midiskscope-<nombre>` (el binario es `midiskscope`, en `crates/app`). Nombre definitivo de la aplicación: MiDiskScope. | Evita colisión de `core` con la librería estándar y deja claro el origen. |
| 2026-12-10 | Dependencias internas centralizadas en `[workspace.dependencies]`. | Un solo sitio donde mantener la regla de dependencias. |
| 2026-12-10 | Toolchain `stable` con `rustfmt` y `clippy` vía `rust-toolchain.toml`. | Requisito de la planificación: Rust estable. |
| 2026-12-10 | Vía de componentes: `gpui-kit` (vía 1 de §3.2). | Fija una versión de GPUI compatible y evita duplicados. Detalles en `NOTAS_GPUI.md`. |
| 2026-12-10 | Temas Noche (oscuro) y Lavanda (claro) del artefacto de diseño, en `crates/app/themes/midiskscope.json`. | Usa el sistema de temas de gpui-component: un único sitio para los colores. |
| 2026-12-10 | El tema elegido no se guarda todavía: cada arranque sigue al sistema. | `settings.json` llega con Ajustes en la Fase 6. |
| 2026-12-10 | Las vistas vacías dicen que aún no están disponibles y no muestran botones del diseño sin función. | No ofrecer acciones que no hacen nada. |
| 2026-12-10 | La insignia "No disponible" de Docker y Node se pospone a las fases 3 y 4. | Requiere la detección de esas herramientas. |
| 2026-12-10 | Textos con Fluent desde la Fase 0 (`crates/app/locales/`); idioma según el sistema. | DISENO §9 prohíbe texto fijo en las vistas; migrarlo después cuesta más. |
| 2026-12-10 | Fuente de interfaz del sistema, sin empaquetar Inter ni JetBrains Mono. | DISENO §8 permite ambas; es lo más simple. |
