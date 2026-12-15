# MiDiskScope

Aplicación de escritorio nativa (Rust + GPUI) para analizar el uso de disco, limpiar temporales y revisar Docker, Node y las aplicaciones instaladas.

Estado: Fase 6 (pulido y distribución). Funcionan todas las vistas: Resumen, Explorar, Limpieza, Aplicaciones, Docker, Node y Ajustes, con historial para comparar escaneos.

- Plan: [`docs/PLANIFICACION.md`](docs/PLANIFICACION.md)
- Diseño: [`docs/DISENO.md`](docs/DISENO.md)
- Empaquetado: [`docs/EMPAQUETADO.md`](docs/EMPAQUETADO.md)

## Instalación

Los paquetes se generan con `scripts/package.sh` (o en CI con el flujo «Paquetes»):

- Debian y Ubuntu: `sudo apt install ./midiskscope_<versión>_amd64.deb`
- Fedora: `sudo dnf install ./midiskscope-<versión>-1.x86_64.rpm`
- Cualquier Linux: `MiDiskScope_<versión>_x86_64.AppImage` (sin las limpiezas que piden administrador)
- Windows: `MiDiskScope_<versión>_x64-setup.exe` o el `.msi`

Los ajustes se guardan en `settings.json`, en la carpeta de configuración del usuario (`~/.config/midiskscope` en Linux, `%APPDATA%\midiskscope` en Windows); el registro y el historial de escaneos, en la de datos (`~/.local/share/midiskscope`, `%LOCALAPPDATA%\midiskscope`).

## Estructura

`crates/core`, `scanner`, `cleaner`, `apps`, `docker`, `node` (lógica, sin GPUI) y `crates/app` (binario GPUI).

## Desarrollo

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Ejecutar la aplicación: `cargo run -p midiskscope`. Las limpiezas que requieren administrador usan además `midiskscope-helper`, que se busca junto al ejecutable: compílalo con `cargo build --workspace`. Para comprobar solo el entorno: `cargo run -p midiskscope --example hola_mundo`.

La vista Docker se conecta como la CLI (`DOCKER_HOST`, el contexto activo o el socket por defecto). Para ver en la terminal lo que lee: `cargo run -p midiskscope-docker --example docker_df`.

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
