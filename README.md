# MiDiskScope

Aplicación de escritorio nativa (Rust + GPUI) para analizar el uso de disco, limpiar temporales y revisar Docker y Node.

Estado: configuración inicial del repositorio; ninguna fase implementada.

- Plan: [`docs/PLANIFICACION.md`](docs/PLANIFICACION.md)
- Diseño: [`docs/DISENO.md`](docs/DISENO.md)

## Estructura

`crates/core`, `scanner`, `cleaner`, `apps`, `docker`, `node` (lógica, sin GPUI) y `crates/app` (binario GPUI).

## Desarrollo

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Las dependencias de sistema de GPUI se documentarán aquí en la Fase 0.
