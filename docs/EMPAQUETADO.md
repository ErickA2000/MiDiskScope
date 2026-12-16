# EMPAQUETADO.md

Cómo se generan los paquetes de MiDiskScope (Fase 6 de `PLANIFICACION.md`).

| Sistema | Formato | Herramienta | Archivo |
|---|---|---|---|
| Debian, Ubuntu y derivadas | `.deb` | cargo-packager | `midiskscope_<versión>_amd64.deb` |
| Fedora (y otras con RPM: RHEL, openSUSE…) | `.rpm` | cargo-generate-rpm | `midiskscope-<versión>-1.x86_64.rpm` |
| Cualquier Linux | AppImage | cargo-packager (linuxdeploy) | `midiskscope_<versión>_x86_64.AppImage` |
| Windows 10/11 | Instalador NSIS (`.exe`) y MSI | cargo-packager (NSIS y WiX) | `*-setup.exe` y `*.msi` (uno por idioma: es-ES y en-US) |

Todos instalan tres binarios: `midiskscope`, `midiskscope-helper` (el auxiliar elevado de la limpieza, que se busca junto al ejecutable) y `midiskscope-cli`.

## Generarlos

```sh
cargo install cargo-packager cargo-generate-rpm --locked
scripts/package.sh                 # Linux: deb, rpm y AppImage. En Windows (Git Bash): NSIS y MSI
scripts/package.sh rpm             # solo el de Fedora
```

Antes de empaquetar, `package.sh` genera con la propia CLI el autocompletado (`midiskscope-cli completions <shell>`) y las páginas de manual (`midiskscope-cli manpages <carpeta>`, en inglés) en `target/release/generated/`. En Windows no se generan: `midiskscope-cli completions powershell` imprime el script para añadirlo al perfil.

Los paquetes quedan en `target/release/packages/`. El flujo `.github/workflows/release.yml` hace lo mismo en CI (a mano o al subir una etiqueta `v*`), comprueba que el `.rpm` se instala con `dnf` en un contenedor `fedora:latest` y, con la etiqueta, los adjunta a un borrador de release.

Para el AppImage, linuxdeploy (que se descarga solo en `~/.cache/.cargo-packager/AppImage`) es a su vez un AppImage: sin FUSE, exporta `APPIMAGE_EXTRACT_AND_RUN=1`. Si un proxy con certificado propio impide la descarga, basta con dejar allí `AppRun-x86_64`, `linuxdeploy-x86_64.AppImage` y `linuxdeploy-plugin-appimage.AppImage` descargados con `curl`.

## Fedora

```sh
sudo dnf install ./midiskscope-0.1.0-1.x86_64.rpm
```

El `.rpm` declara las bibliotecas enlazadas (las detecta cargo-generate-rpm) y además `vulkan-loader` y `libwayland-client` (GPUI los carga en tiempo de ejecución), `polkit` (para `pkexec`) y `hicolor-icon-theme`. Para compilar desde el código en Fedora, las dependencias de sistema están en `README.md`.

## Qué instala en Linux

| Archivo | Destino |
|---|---|
| Binarios | `/usr/bin/midiskscope`, `/usr/bin/midiskscope-helper`, `/usr/bin/midiskscope-cli` |
| Lanzador | `/usr/share/applications/midiskscope.desktop` (`packaging/linux/`) |
| Iconos | `/usr/share/icons/hicolor/<tamaño>/apps/midiskscope.png` y `scalable/…/midiskscope.svg` (`packaging/icons/`) |
| Metadatos AppStream | `/usr/share/metainfo/io.github.ericka2000.midiskscope.metainfo.xml` |
| Licencias | `LICENSE` y `NOTICE` en `/usr/share/doc/midiskscope/` (`.deb`); `/usr/share/licenses/midiskscope/` (`.rpm`) |
| Autocompletado de la CLI | bash: `/usr/share/bash-completion/completions/midiskscope-cli`; zsh: `/usr/share/zsh/vendor-completions/` (`.deb`) o `/usr/share/zsh/site-functions/` (`.rpm`); fish: `/usr/share/fish/vendor_completions.d/` |
| Páginas de manual | `/usr/share/man/man1/midiskscope-cli.1.gz` y una por subcomando (`midiskscope-cli-scan.1.gz`…) |
| Política de polkit | `/usr/share/polkit-1/actions/io.github.ericka2000.midiskscope.policy`: `pkexec` muestra un mensaje propio al pedir la contraseña para el auxiliar |

El nombre del lanzador coincide con el `app_id` de la ventana (`midiskscope`), así Wayland asocia la ventana a su icono.

## Iconos

`packaging/icons/` se genera a partir de `crates/app/assets/logo.svg` (PNG de 16 a 512 px e `.ico` para Windows). Si cambia el logo, hay que volver a generarlos y copiar el SVG como `midiskscope.svg`.

## Versiones

Mientras no se cierren B1 (prueba manual en Windows) y B4 de `MEJORAS.md`, la versión es `0.x`. Para publicar: subir la versión en `[workspace.package]` de `Cargo.toml`, regenerar el registro con `git cliff --tag vX.Y.Z -o CHANGELOG.md` (`cargo install git-cliff --locked`; la configuración está en `cliff.toml` y respeta el icono de los commits), commitear y subir la etiqueta `vX.Y.Z`, que dispara `release.yml`.

## Verificar las descargas

Cada release incluye `SHA256SUMS` (lo genera el job `release` sobre todos los paquetes). Para comprobar uno:

```sh
sha256sum --check --ignore-missing SHA256SUMS     # Linux
Get-FileHash .\midiskscope-setup.exe -Algorithm SHA256   # Windows (PowerShell): compara con la línea de SHA256SUMS
```

## Firma en Windows

Los ejecutables y los instaladores de Windows **no están firmados** hasta que haya un certificado de firma de código; mientras tanto SmartScreen avisa de «editor desconocido» y hay que elegir «Más información → Ejecutar de todas formas». Cuando exista el certificado, el paso irá en el job `windows` de `release.yml` (`signtool sign /fd SHA256 /tr <marca de tiempo>`) sobre `midiskscope*.exe` antes de empaquetar y sobre los instaladores después. El certificado y su contraseña irán como secretos del repositorio, nunca en el código.

## Limitaciones

- El AppImage no puede ejecutar las reglas de limpieza que piden administrador: `pkexec` ejecuta el auxiliar como root y root no puede leer el sistema de archivos FUSE del AppImage montado por otro usuario. El resto de la aplicación funciona igual; para esas reglas, usa el `.deb` o el `.rpm`.
- Los paquetes no están firmados con GPG ni con Authenticode (ver «Verificar las descargas» y «Firma en Windows»).
- Solo x86_64.
