# MiDiskScope

Aplicación de escritorio nativa (Rust + GPUI) para analizar el uso de disco, limpiar temporales y revisar Docker, Node y las aplicaciones instaladas.

Estado: Fase 7 (opcional). Funcionan todas las vistas: Resumen, Explorar, Limpieza, Aplicaciones, Docker, Proyectos, Duplicados y Ajustes, con historial para comparar escaneos y ver su evolución, filtros y exportación a JSON / CSV en Explorar, escaneo rápido de NTFS en Windows y la CLI `midiskscope-cli`.

- Plan: [`docs/PLANIFICACION.md`](docs/PLANIFICACION.md)
- Diseño: [`docs/DISENO.md`](docs/DISENO.md)
- Empaquetado: [`docs/EMPAQUETADO.md`](docs/EMPAQUETADO.md)
- Mejoras pendientes y seguimiento: [`docs/MEJORAS.md`](docs/MEJORAS.md)

## Instalación

Los paquetes se generan con `scripts/package.sh` (o en CI con el flujo «Paquetes»):

- Debian y Ubuntu: `sudo apt install ./midiskscope_<versión>_amd64.deb`
- Fedora: `sudo dnf install ./midiskscope-<versión>-1.x86_64.rpm`
- Cualquier Linux: `midiskscope_<versión>_x86_64.AppImage` (sin las limpiezas que piden administrador)
- Windows: el instalador `*-setup.exe` o el `.msi`

Los ajustes se guardan en `settings.json`, en la carpeta de configuración del usuario (`~/.config/midiskscope` en Linux, `%APPDATA%\midiskscope` en Windows); el registro y el historial de escaneos, en la de datos (`~/.local/share/midiskscope`, `%LOCALAPPDATA%\midiskscope`).

## Estructura

`crates/core`, `scanner`, `cleaner`, `apps`, `docker`, `node`, `i18n` (lógica, sin GPUI), `crates/app` (binario GPUI) y `crates/cli` (`midiskscope-cli`).

## Desarrollo

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check   # licencias y avisos de seguridad (cargo install cargo-deny --locked)
# Código solo de Windows, desde Linux (CI lo comprueba en windows-latest):
cargo clippy --workspace --exclude midiskscope --lib --bins --target x86_64-pc-windows-msvc -- -D warnings
```

Cómo contribuir (ramas, commits, tests y reglas del código): [`CONTRIBUTING.md`](CONTRIBUTING.md).

Ejecutar la aplicación: `cargo run -p midiskscope`. Las limpiezas que requieren administrador usan además `midiskscope-helper`, que se busca junto al ejecutable: compílalo con `cargo build --workspace`. Para comprobar solo el entorno: `cargo run -p midiskscope --example hola_mundo`.

## CLI

`midiskscope-cli` (incluida en los paquetes) usa los mismos crates que la aplicación y habla el mismo idioma que ella (o el de `MIDISKSCOPE_LANG=es|en`). `Ctrl+C` para `scan`, `projects` y `clean run` entre elementos y muestra lo que alcanzó. Todos los subcomandos aceptan `--json`:

```sh
midiskscope-cli scan [CARPETA] [--top N] [--exclude RUTA] [--skip-hidden] [--fast-ntfs]
midiskscope-cli clean list
midiskscope-cli clean run [REGLA…] [--all] [--admin] [--permanent] [--yes]
midiskscope-cli apps [--top N]
midiskscope-cli docker
midiskscope-cli projects [CARPETA] [--older-than DÍAS] [--delete (--older-than DÍAS | --all)] [--permanent] [--yes]
midiskscope-cli completions bash|zsh|fish|powershell   # los paquetes de Linux ya lo instalan, con man midiskscope-cli
```

Solo `clean run` y `projects --delete` borran: a la papelera por defecto, siempre con `midiskscope-cleaner` y tras confirmar (sin terminal hace falta `--yes`). `projects --delete` exige además `--older-than` o `--all`. `apps` muestra el comando para desinstalar pero nunca desinstala, y `docker` solo lee.

La vista Docker se conecta como la CLI (`DOCKER_HOST`, el contexto activo o el socket por defecto; si no existe y Podman tiene el suyo, el de Podman), salvo que se elija otra dirección en Ajustes › Avanzado, donde también se pueden fijar las rutas de npm y pnpm (la CLI usa las mismas). Para ver en la terminal lo que lee: `cargo run -p midiskscope-docker --example docker_df`.

## Licencia

[Apache 2.0](LICENSE), © 2026 Erick Arevalo ([NOTICE](NOTICE)). Los paquetes instalan ambos archivos (`/usr/share/doc/midiskscope/` en Debian y Ubuntu, `/usr/share/licenses/midiskscope/` en Fedora).

## Dependencias de sistema

Lista oficial de GPUI ([Linux](https://gpui.rs/docs/platforms/linux/), [Windows](https://gpui.rs/docs/platforms/windows/)).

Debian y Ubuntu:

```sh
sudo apt install build-essential pkg-config libfontconfig-dev \
  libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1
```

Fedora:

```sh
sudo dnf install gcc pkgconf-pkg-config fontconfig-devel \
  wayland-devel libxkbcommon-devel libxcb-devel libxkbcommon-x11-devel \
  vulkan-loader
```

Arch Linux:

```sh
sudo pacman -Syu --needed gcc pkgconf fontconfig \
  wayland libxkbcommon libxcb libxkbcommon-x11 vulkan-icd-loader
```

Windows 10/11 x64: toolchain MSVC ("Desarrollo para el escritorio con C++" de Visual Studio o Build Tools) con el SDK de Windows, y una GPU con Direct3D 11.
