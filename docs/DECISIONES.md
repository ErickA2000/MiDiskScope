# DECISIONES.md

Registro de decisiones no cubiertas por `PLANIFICACION.md` ni `DISENO.md`.

| Fecha | Decisión | Motivo |
|---|---|---|
| 2026-12-10 | Los crates se llaman `midiskscope-<nombre>` (el binario es `midiskscope`, en `crates/app`). Nombre definitivo de la aplicación: MiDiskScope. | Evita colisión de `core` con la librería estándar y deja claro el origen. |
| 2026-12-10 | Dependencias internas centralizadas en `[workspace.dependencies]`. | Un solo sitio donde mantener la regla de dependencias. |
| 2026-12-10 | Toolchain `stable` con `rustfmt` y `clippy` vía `rust-toolchain.toml`. | Requisito de la planificación: Rust estable. |
| 2026-12-10 | GPUI y gpui-component **no** se añaden aún; entran en la Fase 0. | La configuración inicial no implementa fases. |
