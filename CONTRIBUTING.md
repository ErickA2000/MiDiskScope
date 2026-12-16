# Cómo contribuir a MiDiskScope

Gracias por echar una mano. Este documento resume cómo se trabaja en el repositorio; el detalle técnico está en [`CLAUDE.md`](CLAUDE.md) y en [`docs/`](docs/).

## Antes de empezar

- **Dependencias de sistema (Linux):** GPUI necesita las bibliotecas que lista el [`README.md`](README.md) (Vulkan, Wayland, xkbcommon, fontconfig…). En Windows basta con la toolchain de Rust y las herramientas de compilación de Visual Studio.
- **Toolchain:** `rust-toolchain.toml` fija el canal estable con `rustfmt` y `clippy`.
- **Qué hay pendiente:** [`docs/MEJORAS.md`](docs/MEJORAS.md) es el backlog, con un identificador por punto (`C3`, `D1`…). Si vas a trabajar en uno, márcalo «En curso».
- **Fallos de seguridad:** no abras un issue; sigue [`SECURITY.md`](SECURITY.md).

## Ramas y pull requests

- La rama de integración es **`dev`**. Crea tu rama desde `dev` actualizada y abre el PR hacia `dev`; `main` solo recibe lo que se publica.
- Un PR por tema. Cita en el título y en los commits el punto de `MEJORAS.md` que cierra (`(C3)`).
- Al terminar un punto: marca su casilla en `MEJORAS.md`, añade su fila a la tabla de seguimiento y anota en `docs/DECISIONES.md` las decisiones que no cubran `DISENO.md` ni `PLANIFICACION.md`.

## Commits

[Conventional Commits](https://www.conventionalcommits.org/es/) con un icono después del tipo, en inglés y en pasado, como el historial:

```
feat: ✨ added start folder setting (C7)
fix: 🐛 required --older-than or --all to delete projects (C4)
docs: 📝 documented phase C
test: ✅ added keyboard shortcut tests
ci: 👷 published SHA256SUMS with each release
build: 📦 added i18n crate dependencies
refactor: ♻️ extracted confirmation word field
```

`CHANGELOG.md` se genera a partir de ellos con `git-cliff` (ver `docs/EMPAQUETADO.md`).

## Comprobaciones

CI (Ubuntu y Windows) ejecuta lo mismo; pásalo en local antes de abrir el PR:

```sh
cargo fmt --all
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo tree -d --depth 0 --prefix none | grep '^gpui'   # debe salir vacío
cargo deny check                                        # cargo install cargo-deny --locked
```

Los benchmarks (`cargo bench -p midiskscope-scanner --bench scanner`) no corren en la CI normal: hay un flujo semanal y manual (`bench.yml`). Los números de referencia están en `docs/RENDIMIENTO.md`.

### Clippy de Windows desde Linux

El código solo de Windows (`winreg`, la MFT, UAC) no se compila en Linux. Para revisarlo sin un Windows:

```sh
rustup target add x86_64-pc-windows-msvc
cargo clippy --workspace --exclude midiskscope --lib --bins --target x86_64-pc-windows-msvc -- -D warnings
```

La app (`midiskscope`) se excluye porque GPUI necesita el SDK de Windows, y `--lib --bins` deja fuera tests y benchmarks (las dependencias de `criterion` necesitan un compilador de C para Windows). CI lo comprueba todo en `windows-latest`.

## Tests

- Cada funcionalidad nueva o cambiada lleva sus tests. Si trabajas con Claude Code, el flujo es obligatorio: al terminar el código, el subagente **`test-writer`** escribe los tests y después **`test-validator`** los revisa; la tarea no está terminada hasta que `test-validator` aprueba.
- Los tests nunca tocan el equipo: ni el `settings.json` real, ni Docker, ni npm o pnpm, ni la lista de paquetes. Para eso están los motores falsos (`state/docker/fake.rs`, `state/node/fake.rs`, `state/apps/fake.rs`) y las carpetas temporales.
- Los tests de interfaz usan la feature `test-support` de `gpui-kit`.

## Reglas del código

- **Archivos de menos de 500 líneas.** Si uno se acerca, divídelo en módulos.
- **Todo texto visible va por i18n**, en `es.ftl` y `en.ftl` con las mismas claves (hay tests que lo exigen). En la app, `i18n::t`; en la CLI, `text::t`.
- **Todo borrado pasa por `midiskscope-cleaner`**, que respeta las rutas protegidas. La app nunca desinstala aplicaciones.
- **GPUI solo en `crates/app`**, y siempre desde `gpui-kit` (fijado con `=0.13.0`). Las notas de GPUI están en `docs/NOTAS_GPUI.md`.
- **Los colores viven en el tema** (`themes/midiskscope.json`); un test exige contraste WCAG AA en todos los textos.
- No añadas botones que no hacen nada en las vistas vacías.

## Agentes

`CLAUDE.md` y `.claude/agents/*.md` son las fuentes de las instrucciones para agentes. `AGENTS.md` y `.agents/agents/` se generan: tras cambiar las fuentes, ejecuta `scripts/sync-agents.sh` (CI lo comprueba con `--check`).
