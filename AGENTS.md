# AGENTS.md

<!-- Generado desde CLAUDE.md con scripts/sync-agents.sh. No editar: edita CLAUDE.md y vuelve a ejecutar el script. -->

This file provides guidance to AI coding agents (Claude Code, Antigravity CLI) when working with code in this repository.

MiDiskScope es una aplicación de escritorio nativa (Rust + GPUI, Linux y Windows) para analizar disco, limpiar temporales y revisar Docker, Node y las aplicaciones instaladas. Estado: Fase 7 (opcional). Los documentos del proyecto están en español: `docs/PLANIFICACION.md` (fases), `docs/DISENO.md` (diseño y reglas de UI), `docs/DECISIONES.md` (registro de decisiones; añade ahí las que no cubran los otros dos), `docs/NOTAS_GPUI.md`, `docs/EMPAQUETADO.md` y `docs/MEJORAS.md` (backlog por fases con identificadores `A1`, `B3`…: al terminar un punto, márcalo y anótalo en su tabla de seguimiento).

## Comandos

```sh
cargo run -p midiskscope                      # la aplicación
cargo run -p midiskscope --example hola_mundo # solo comprueba el entorno gráfico
cargo run -p midiskscope-cli -- --help        # la CLI
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p midiskscope <nombre_del_test>   # un solo test
cargo tree -d --depth 0 --prefix none | grep '^gpui'   # debe salir vacío (gpui duplicado)
scripts/package.sh [deb|rpm|appimage|nsis|wix]         # paquetes en target/release/packages
```

CI (`.github/workflows/ci.yml`, Ubuntu y Windows) ejecuta fmt, build, clippy con `-D warnings`, tests (todo con `--locked`) y la comprobación de gpui duplicado; un job aparte pasa `cargo-deny` (`deny.toml`: licencias permisivas, RustSec, fuentes). Dependabot (`.github/dependabot.yml`) excluye `gpui-kit`. En Linux hacen falta las dependencias de sistema de GPUI (lista en `README.md`).

## Arquitectura

Workspace de 9 crates con la regla de dependencias **app/cli → dominio → core**. `core`, `scanner`, `cleaner`, `apps`, `docker`, `node` e `i18n` son lógica **sin GPUI**; `crates/app` (paquete `midiskscope`) es la aplicación y el único que depende de GPUI; `crates/cli` es `midiskscope-cli` (clap; textos en `crates/cli/locales/{es,en}.ftl`, idioma de `MIDISKSCOPE_LANG`, de los ajustes de la app o del sistema, y la ayuda de clap traducida con claves `help-<comando>-<opción>`), y el otro binario es `midiskscope-helper` (en `crates/cleaner`), que se ejecuta elevado con `pkexec`/UAC. Los crates se llaman `midiskscope-<nombre>` y sus dependencias internas se declaran solo en `[workspace.dependencies]`.

Dentro de `crates/app/src`:
- `main.rs`: `init(cx)` registra, en este orden, gpui-kit, ajustes, i18n, tema y atajos (los tests también lo usan); luego abre la ventana con barra de título propia (`WindowDecorations::Client`).
- `settings.rs`: `Settings` (idioma, tema, carpetas excluidas, cruzar sistemas de archivos, historial) en `settings.json`; `Settings::get` y `Settings::update`, que guarda al momento. En los tests nunca se lee ni escribe el archivo del equipo (`init_with_file` para probarlo con uno temporal).
- `shell.rs`: `Shell` es la vista raíz (barra lateral, contenido, barra de estado) y toma el foco al crearse para que lleguen los atajos con contexto.
- `state.rs`: `AppState`, entidad compartida por las vistas: unidades, escaneo, selección y borrados; la limpieza, en `state/clean.rs`; Docker, en `state/docker.rs`, el historial de escaneos, en `state/history.rs` (`Snapshot`, `Comparison` y `Timeline` del crate `scanner`; `history_dir` es `None` en los tests), y los duplicados, en `state/duplicates.rs` (nunca se marcan todas las copias de un grupo). El trabajo pesado va en `background_spawn`.
- `views/`: enum `View` con `title_key` e icono; las vistas aún no implementadas usan `pending.rs`.
- `widgets/treemap.rs`: cálculo del treemap, puro y sin GPUI.
- `ui_kit/`: componentes propios (`NavItem`, `Segmented`, `EmptyState`, tarjetas y barras) sobre gpui-component.
- `theme.rs` + `themes/midiskscope.json`: los colores viven en el JSON (temas Noche/Lavanda); los tokens sin equivalente directo, en `DesignTokens`. La preferencia (sistema, claro u oscuro) se guarda en los ajustes. Un test exige contraste WCAG AA (4,5:1) en todos los textos: compruébalo si cambias un color.
- `i18n.rs` + `locales/{es,en}.ftl`: Fluent, con `Catalog` y `LanguagePreference` del crate `midiskscope-i18n` (compartido con la CLI). Todo texto visible va por `i18n::t(clave)`; nunca texto fijo en las vistas. Hay tests que exigen las mismas claves en ambos idiomas y un título por vista. El idioma se cambia en caliente: una vista que guarde un texto (p. ej. el placeholder de un `InputState`) debe actualizarlo al cambiar el global `i18n::Texts` (`i18n::localized_placeholder`).
- `assets.rs`: solo se embeben los iconos por defecto; los demás se declaran con `icon_assets!`.

Todo borrado pasa por `midiskscope-cleaner` (`preview` y `execute`; `preview_rules` y `clean` para la limpieza por reglas), que comprueba `ProtectedPaths`; nunca borres archivos desde otro sitio. Las reglas de limpieza están en `crates/cleaner/rules/*.toml` y cada una necesita `rule-<id>` y `rule-<id>-desc` en ambos `.ftl`. El auxiliar elevado solo acepta identificadores de `AdminTask`, nunca rutas.

Docker se borra solo con `midiskscope_docker::execute` sobre un `DockerPlan` confirmado, sin forzar nunca. `DockerState` usa el trait `Engine`: en los tests es un motor falso (`state/docker/fake.rs`) y nunca se habla con el daemon del equipo.

Node: las carpetas `node_modules` (y las `target/` de Rust, con `CACHEDIR.TAG` y `Cargo.toml` al lado; `Project::build_dir`) se borran como cualquier otra ruta (`node_plan` → `confirm_delete` → `AppState::delete`, que pasa por `midiskscope-cleaner`); las cachés solo con el comando oficial (`npm cache clean --force`, `pnpm store prune`). Lo «liberable» no cuenta los enlaces duros a archivos de fuera de la carpeta (el store de pnpm). `NodeState` usa el trait `Toolchain`: en los tests es falso (`state/node/fake.rs`) y nunca se recorre el disco ni se ejecuta npm o pnpm.

Escaneo rápido NTFS (`crates/scanner/src/ntfs/`): lector de la MFT independiente del sistema, probado con imágenes fabricadas (`ntfs/image.rs`); solo se usa en Windows con `ScanOptions::fast_ntfs`, sobre una unidad entera y con permisos, y si falla se hace el recorrido normal.

Aplicaciones: **la app nunca desinstala**. En Linux muestra el comando para copiar (`sudo apt remove …`); en Windows solo abre el `UninstallString` del registro. `AppsState` usa el trait `Inventory`: en los tests es falso (`state/apps/fake.rs`) y nunca se leen los paquetes del equipo. El código de Windows (`crates/apps/src/windows.rs`, `winreg`) solo se compila allí: compruébalo con `cargo clippy -p midiskscope-apps --target x86_64-pc-windows-msvc`.

Empaquetado (`docs/EMPAQUETADO.md`): configuración en `[package.metadata.packager]` y `[package.metadata.generate-rpm]` de `crates/app/Cargo.toml`; lanzador, AppStream y política de polkit en `packaging/linux/`, e iconos generados desde `crates/app/assets/logo.svg` en `packaging/icons/`. Los paquetes siempre incluyen `midiskscope-helper` y `midiskscope-cli`.

## GPUI: reglas que no son obvias

Detalle en `docs/NOTAS_GPUI.md`.
- Usa solo `gpui-kit` (fijado con `=0.13.0`); no añadas `gpui`, `gpui_platform` ni `gpui-component` por separado. Todo se importa desde `gpui_kit::*` y los componentes desde `gpui_kit::component`.
- Las acciones se declaran con `gpui_kit::actions!`, no con la macro de GPUI.
- `open_window` devuelve un `Task`; el error llega al esperarlo.
- No fijes `font.size` en el tema (escala todos los `rem`); el tamaño base de 13 px se aplica en `Shell`.
- Los tests de UI requieren la feature `test-support` de gpui-kit (ya en dev-dependencies).

## Convenciones

- Lints de workspace: `clippy::all` en warn y CI los trata como error.
- Los archivos de código no deben superar 500 líneas: si uno se acerca al límite, divídelo en módulos.
- Sincronización con Antigravity CLI: `CLAUDE.md` y `.claude/agents/*.md` son las fuentes. `AGENTS.md` y `.agents/agents/` son generados; no los edites, ejecuta `scripts/sync-agents.sh` tras cambiar las fuentes (CI lo comprueba con `--check`).
- Flujo obligatorio de tests: cada vez que se cree una funcionalidad nueva o se modifique una existente, al terminar el código ejecuta primero el subagente `test-writer` y después el subagente `test-validator` (`.claude/agents/`). No des la tarea por terminada hasta que `test-validator` apruebe; si rechaza, corrige y repite el ciclo.
- Las vistas vacías no muestran botones sin función; no añadas acciones que no hacen nada.
- Commits con Conventional Commits + icono (ej. `feat: ✨ added env example`), como en el historial.
