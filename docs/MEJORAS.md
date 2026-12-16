# MEJORAS.md — Backlog de mejoras y nuevas funciones

Registro de lo que falta por hacer tras la Fase 7 y de lo que se va completando. Nace del análisis del proyecto del 2026-12-15 sobre `dev` (con el PR #9 fusionado).

Complementa a los otros documentos, no los sustituye:

- `PLANIFICACION.md`: las fases del proyecto original (0 a 7), todas hechas.
- `DISENO.md`: cómo debe verse y comportarse la interfaz. Varias mejoras de aquí cierran huecos con él.
- `DECISIONES.md`: el porqué de cada decisión. Al terminar un punto, anota allí lo que no cubran los otros documentos.

## Cómo se usa

- Cada punto tiene un identificador estable (`A1`, `B3`…). Se cita en los commits y en los PR (`feat: ✨ added dev branch to CI (A1)`).
- Las fases van en orden de prioridad. Dentro de una fase, los puntos son independientes salvo que se indique lo contrario en «Depende de».
- **Estado:** `Pendiente`, `En curso` o `Hecho`. Al terminar un punto: marca su casilla, pon la fecha y el PR en la tabla de seguimiento del final y anota la decisión en `DECISIONES.md` si la hay.
- **Esfuerzo:** S (menos de medio día), M (1 a 2 días), L (3 días o más). Es una estimación, no un compromiso.
- Las reglas de `CLAUDE.md` siguen valiendo: todo texto visible por `i18n`, todo borrado por `midiskscope-cleaner`, archivos de menos de 500 líneas y el flujo `test-writer` → `test-validator` en cada punto con código.

## Resumen por fases

| Fase | Objetivo | Puntos | Hechos |
|---|---|---|---|
| A | Base del proyecto: CI, licencias y dependencias | 5 | 4 (falta A1) |
| B | Listo para la primera versión pública | 6 | 4 (faltan B1 y B6) |
| C | Mejoras rápidas de lo que ya existe | 10 | 10 |
| D | Rendimiento y escaneo | 4 | 2 (faltan D2 y D4) |
| E | Funciones nuevas | 8 | 8 |
| F | Distribución y comunidad | 5 | 0 |

---

## Fase A — Base del proyecto

Lo más urgente: sin esto, los cambios llegan a `dev` sin que nadie los compruebe.

- [ ] **A1 · CI también en `dev`** · S
  - **Por qué:** `ci.yml` solo se lanza con push o PR a `main`. Los PR #8 y #9, hacia `dev`, no pasaron por la CI en Linux ni en Windows; por eso dos imports que rompían el clippy de Windows llegaron a `dev`.
  - **Qué:** añadir `dev` a `branches` en `push` y `pull_request` de `.github/workflows/ci.yml`.
  - **Hecho cuando:** un PR hacia `dev` muestra las comprobaciones de Ubuntu y Windows.
- [x] **A2 · Archivos de licencia** · S
  - **Por qué:** `Cargo.toml` y los paquetes declaran «MIT OR Apache-2.0», pero no hay texto de licencia en el repositorio.
  - **Qué:** `LICENSE-MIT` y `LICENSE-APACHE` en la raíz, con el titular acordado; incluirlos en los paquetes (`.deb`, `.rpm`, instaladores) y mencionarlos en el README.
  - **Hecho cuando:** los paquetes los instalan (`/usr/share/doc/midiskscope/`) y el README los enlaza.
- [x] **A3 · Revisión de dependencias en CI** · M
  - **Qué:** `cargo-deny` (licencias permitidas, vulnerabilidades de RustSec, fuentes y crates duplicados) con `deny.toml`, ejecutado en CI. Tendrá que convivir con los duplicados que arrastra GPUI.
  - **Hecho cuando:** un paso de CI falla si entra una dependencia con licencia no permitida o con un aviso de seguridad.
- [x] **A4 · Actualización automática de dependencias** · S
  - **Qué:** `.github/dependabot.yml` para Cargo y GitHub Actions, agrupando las actualizaciones menores. `gpui-kit` sigue fijado con `=0.13.0` (ver `NOTAS_GPUI.md`) y se excluye.
  - **Depende de:** A1, para que los PR de Dependabot pasen CI.
- [x] **A5 · Clippy de Windows para todos los crates en CI** · S
  - **Por qué:** CI ya compila en `windows-latest`, pero conviene que ese paso sea explícito y que el target `x86_64-pc-windows-msvc` quede documentado para quien trabaje desde Linux.
  - **Qué:** mantener el job de Windows con `clippy -D warnings` y anotar en `CONTRIBUTING.md` (C9) cómo comprobarlo en local.

---

## Fase B — Listo para la primera versión pública

Lo que hace falta antes de publicar un `v0.1.0` que otros instalen.

- [ ] **B1 · Prueba manual en Windows real** · M — *pendiente: necesita un Windows real. La lista ya está escrita en `docs/PRUEBAS_WINDOWS.md`; falta ejecutarla.*
  - **Por qué:** nada de lo específico de Windows se ha ejecutado nunca: el escaneo NTFS por MFT, el interruptor de Ajustes, el desinstalador del registro y la elevación con UAC.
  - **Qué:** lista de comprobación en `docs/PRUEBAS_WINDOWS.md` y ejecutarla en Windows 10 y 11: instalar con NSIS y con MSI, escanear `C:\` con y sin administrador, activar el escaneo rápido, limpiar con UAC, abrir un desinstalador, desinstalar la app.
  - **Hecho cuando:** la lista está completa y los fallos que salgan tienen su punto en este documento.
- [x] **B2 · Aviso cuando el escaneo rápido de NTFS no se puede usar** · S
  - **Por qué:** si el ajuste está activado pero la app no se abrió como administrador, vuelve al escaneo normal sin decir nada.
  - **Qué:** un aviso discreto («Escaneo normal: abre MiDiskScope como administrador para el escaneo rápido») en la barra de estado o en el resumen del escaneo; en la CLI, una línea por stderr. Requiere que `scan` informe de por qué cayó al recorrido normal.
  - **Hecho cuando:** hay test del motivo (`Unsupported`) y texto en `es.ftl` y `en.ftl`.
- [x] **B3 · `CHANGELOG.md` y versionado** · S
  - **Qué:** `CHANGELOG.md` en formato «Keep a Changelog», generado desde los Conventional Commits con `git-cliff` (el icono de los commits queda en el texto); política de versiones (`0.x` hasta B1 y B4) y el tag `v*` que ya dispara `release.yml`.
- [x] **B4 · Sumas SHA-256 y firma de los paquetes** · M
  - **Qué:** publicar `SHA256SUMS` junto a cada release (paso en `release.yml`). Windows: firmar los ejecutables y los instaladores (SmartScreen avisa si no) cuando haya certificado; hasta entonces, documentarlo en `EMPAQUETADO.md`.
- [x] **B5 · `SECURITY.md`** · S
  - **Por qué:** la herramienta borra archivos y se eleva; conviene un canal para avisar de fallos.
  - **Qué:** versiones con soporte, cómo informar en privado (GitHub Security Advisories) y el modelo de amenazas en pocas líneas: rutas protegidas, auxiliar con conjunto cerrado de operaciones, nunca desinstala.
- [ ] **B6 · Repaso del checklist de DISENO §12** · S — *pendiente: pide recorrer la app abierta. Revisión previa por código en el seguimiento.*
  - **Por qué:** casi todo está hecho, pero la lista sigue sin marcar.
  - **Qué:** recorrer los ocho puntos con la app abierta, marcar los que cumplen y convertir los que no en puntos de este documento.

---

## Fase C — Mejoras rápidas de lo que ya existe

Cambios pequeños, casi todos de la interfaz y de la CLI.

- [x] **C1 · Recordar tamaño y posición de la ventana** · S
  - **Por qué:** DISENO §3 pide abrir con «el último tamaño usado»; hoy siempre abre centrada a 1280×800.
  - **Qué:** guardar los límites de la ventana en `settings.json` (con un tope para que no quede fuera de pantalla si cambió el monitor) y restaurarlos al abrir.
- [x] **C2 · Atajos de DISENO §7 que faltan** · S
  - **Qué:** `Ctrl+C` (copiar ruta) en Node, y `Espacio` para marcar o desmarcar la fila en las tablas de Docker y Node. Añadir test de cada atajo con `simulate_keystrokes`.
- [x] **C3 · Renombrar la vista «Node» a «Proyectos»** · M
  - **Por qué:** ya lista `target/` de Rust, pero su título, su atajo (`Ctrl+6`) y su insignia «No disponible» dependen solo de node, npm y pnpm. Quien solo tiene Rust ve «No disponible» aunque la búsqueda le sirva.
  - **Qué:** título «Proyectos» (o «Desarrollo»), la insignia solo cuando falta cualquier herramienta *y* no hay proyectos, y las tarjetas de caché de npm y pnpm solo si existen. Actualizar `DISENO.md` §4.6 y los textos de ambos idiomas.
  - **Cuidado:** mantener el nombre de clave `view-node` o migrarlo a la vez en los dos `.ftl` (los tests exigen las mismas claves).
- [x] **C4 · `projects --delete` de la CLI sin filtro** · S
  - **Por qué:** `midiskscope-cli projects --delete --yes` borra todas las carpetas de todos los proyectos encontrados sin ningún filtro.
  - **Qué:** exigir `--older-than` o `--all` para borrar; sin ellos, listar y avisar.
- [x] **C5 · Cancelar limpiamente con Ctrl+C en la CLI** · M
  - **Qué:** conectar la señal a un `CancelToken` para que `scan`, `projects` y `clean run` paren entre elementos y muestren lo que alcanzaron, en vez de morir a medias.
- [x] **C6 · CLI en español** · M
  - **Qué:** mover `i18n` (Fluent y la detección de idioma) a un crate compartido sin GPUI y usarlo en la CLI, con el mismo idioma que la app.
  - **Cuidado:** la regla «app → dominio → core» exige que ese crate dependa solo de `core`, y los tests de claves deben cubrir también los textos de la CLI.
- [x] **C7 · Ajustes que se dejaron fuera en la fase 6** · M
  - **Qué:** carpeta de inicio del escaneo, modo de borrado por defecto (papelera o permanente), mostrar archivos ocultos y rutas de Docker, npm y pnpm. Empezar por los dos primeros, que son los que más se echan de menos. Cada uno con su prueba y su texto.
- [x] **C8 · Autocompletado y página de manual de la CLI** · S
  - **Qué:** `clap_complete` (bash, zsh, fish, PowerShell) y `clap_mangen`, instalados por los paquetes de Linux.
- [x] **C9 · `CONTRIBUTING.md`** · S
  - **Qué:** flujo de ramas (`dev`), commits con icono, el ciclo `test-writer` → `test-validator`, cómo comprobar el clippy de Windows desde Linux, dependencias de sistema y el límite de 500 líneas.
- [x] **C10 · El resto de ajustes de DISENO §4.7** · M
  - **Por qué:** C7 hizo los dos que más se echaban de menos (carpeta de inicio y modo de borrado).
  - **Qué:** mostrar archivos ocultos (afecta al escaneo y a Explorar) y las rutas de Docker, npm y pnpm (hoy salen de `DOCKER_HOST`, el contexto activo y el `PATH`). Cada uno con su prueba y su texto.

---

## Fase D — Rendimiento y escaneo

- [x] **D1 · Benchmark del escáner** · M
  - **Por qué:** PLANIFICACION §6 pide un benchmark con `criterion` sobre un millón de entradas y DISENO §10 fija objetivos que hoy nadie mide.
  - **Qué:** árbol sintético de 1 millón de nodos para medir tiempo de escaneo y memoria, en `crates/scanner/benches/`, fuera de la CI normal (job manual o semanal).
  - **Objetivos:** menos de 300 MiB con 1 millón de nodos; repintado de 4 veces por segundo como máximo durante el escaneo.
- [ ] **D2 · Medir arranque y fluidez de la interfaz** · M
  - **Qué:** medir el arranque hasta ventana visible (objetivo, menos de 500 ms) y los fotogramas del treemap con 2.000 rectángulos (objetivo, 60 fps) y dejar los números en `docs/RENDIMIENTO.md`.
  - **Hecho:** el arranque (150–165 ms con renderizado por software, anotado en el registro) y el cálculo del treemap (1,3 ms). **Falta:** los fotogramas del pintado, que piden una GPU real, y el arranque en Windows (B1).
- [x] **D3 · Reescanear solo una carpeta** · L
  - **Por qué:** tras borrar o instalar algo hay que reescanear todo el disco.
  - **Qué:** «Reescanear esta carpeta» en Explorar: recorre solo ese subárbol, lo sustituye en el árbol y recalcula los totales de sus ancestros. `Tree` hoy solo sabe eliminar nodos.
  - **Cuidado:** hard links ya contados y el historial, que solo guarda escaneos completos.
- [ ] **D4 · Escaneo rápido de NTFS: comparar con el escaneo normal** · M
  - **Por qué:** la lectura de la MFT solo se ha comprobado con imágenes pequeñas.
  - **Qué:** con B1, medir en un volumen real cuánto gana y comprobar que los totales coinciden con el recorrido normal (diferencias esperables: archivos del sistema y flujos alternativos). Anotar el resultado en `DECISIONES.md`.
  - **Depende de:** B1.

---

## Fase E — Funciones nuevas

Ordenadas por valor para el usuario. Cada una puede ir en su propio PR.

- [x] **E1 · Archivos duplicados** · L
  - **Por qué:** DISENO §11 la deja para una versión posterior; es lo que más espacio suele recuperar.
  - **Qué:** nueva vista. Agrupa los archivos del árbol ya escaneado por tamaño, calcula el hash solo de los candidatos (primero los primeros KiB, luego el archivo completo) y muestra los grupos con lo que se liberaría. Se conserva siempre al menos una copia por grupo. El borrado pasa por `midiskscope-cleaner`.
  - **Cuidado:** hard links (no son duplicados), enlaces simbólicos y archivos que cambian durante el cálculo.
- [x] **E2 · Más carpetas de compilación en la vista de proyectos** · M
  - **Qué:** `.venv` y `venv` de Python, `__pycache__`, `build/` de Gradle, `.next`, `dist`, `vendor/` de Composer y de Go. Cada tipo, detectado con una señal fiable (como `CACHEDIR.TAG` en Rust) para no borrar carpetas que no son de compilación.
  - **Depende de:** C3.
- [x] **E3 · Más cachés de herramientas** · S
  - **Qué:** reglas nuevas de Limpieza para Go (`~/go/pkg/mod/cache`), cachés de JetBrains y de VS Code, y `winget` y `scoop` en Windows. Cada regla con `rule-<id>` y `rule-<id>-desc` en ambos `.ftl`.
- [x] **E4 · Mantenimiento de los gestores del sistema** · M
  - **Qué:** mostrar (sin ejecutar) el comando para quitar runtimes de Flatpak sin usar (`flatpak uninstall --unused`), revisiones viejas de Snap y kernels antiguos en apt y dnf, como ya hace Aplicaciones con el comando para copiar.
- [x] **E5 · Filtros en Explorar** · M
  - **Qué:** por categoría, extensión, antigüedad y tamaño mínimo («archivos de más de 1 GiB sin tocar en un año»). `Insights` ya calcula parte de esto.
- [x] **E6 · Podman y discos virtuales de Docker** · M
  - **Qué:** Podman (su API es compatible con la de Docker) y, en Windows, el tamaño del disco virtual de Docker Desktop o WSL (`ext4.vhdx`), que crece y no se reduce solo; solo mostrarlo y explicar cómo compactarlo.
- [x] **E7 · Exportar informes** · S
  - **Qué:** exportar a CSV o JSON el resultado de un escaneo o de una limpieza desde la app, con el mismo formato que ya produce la CLI.
- [x] **E8 · Historial con evolución** · L
  - **Por qué:** hoy solo se guarda el último escaneo y se compara «desde el último».
  - **Qué:** guardar varios escaneos por carpeta (con un tope) y mostrar una gráfica del uso a lo largo del tiempo en Resumen. La compresión y el límite de carpetas del historial actual siguen valiendo.
  - **Cuidado:** DISENO §11 excluye la monitorización en segundo plano: los puntos de la gráfica solo salen de escaneos que el usuario lanza.

---

## Fase F — Distribución y comunidad

Para cuando haya una versión pública estable.

- [ ] **F1 · Flatpak en Flathub** · L
  - **Por qué:** el archivo AppStream ya existe.
  - **Cuidado:** el entorno aislado de Flatpak choca con el auxiliar elevado y con leer todo el disco; hace falta decidir qué limpiezas se ofrecen dentro.
- [ ] **F2 · Paquete del AUR (Arch Linux)** · M
- [ ] **F3 · `winget` y Chocolatey (Windows)** · M
  - **Depende de:** B4 (firma).
- [ ] **F4 · macOS** · L
  - **Por qué:** GPUI lo soporta, pero el plan solo cubre Linux y Windows. Habría que decidir si entra en el alcance antes de empezar: rutas protegidas, reglas de limpieza, inventario de aplicaciones, `.dmg` y firma con notarización.
- [ ] **F5 · Plantillas de GitHub** · S
  - **Qué:** plantillas de issue (error y petición) y de PR, y etiquetas coherentes con las fases de este documento.

---

## Seguimiento

Una fila por punto terminado, de más reciente a más antiguo. Al cerrar un punto, marca su casilla arriba y añade aquí la fila.

| Punto | Fecha | PR | Notas |
|---|---|---|---|
| E8 | 2026-12-16 | — | Evolución en Resumen: `Timeline` (`<hash>.timeline.json` junto a la instantánea) guarda el total y los archivos de cada escaneo completo, hasta 100 puntos; la comparación detallada sigue con la última `Snapshot`. Con un historial anterior, la evolución empieza por el escaneo previo. Gráfico de área de gpui-component (`AreaChart`) con 2+ puntos. Probado con la aplicación real bajo Xvfb. |
| E1 | 2026-12-16 | — | Vista Duplicados (`Ctrl+7`): `candidates` agrupa por tamaño (≥ 1 MiB) y `find_duplicates` compara SHA-256 de los primeros 64 KiB y luego del archivo entero (`sha2`, ya en el lockfile). Hard links fuera; un archivo que cambia durante el cálculo se descarta. Nunca se pueden marcar todas las copias de un grupo y el borrado pasa por `AppState::delete`. Probado de extremo a extremo bajo Xvfb (buscar, «Marcar copias», mover a la papelera). |
| E6 | 2026-12-16 | — | Podman: sin dirección en Ajustes y sin socket de Docker en la ruta por defecto, se usa el de Podman; el subtítulo dice «Podman» (por la ruta o por los componentes de `/version`). Windows: `find_virtual_disks` lista `docker_data.vhdx`/`ext4.vhdx` de Docker Desktop y de WSL con el comando para compactarlos (botón «Disco virtual»). Sin probar con Podman ni en Windows reales: el código de Windows solo se ha comprobado con clippy cruzado y tests con carpetas fabricadas. |
| E5 | 2026-12-16 | — | Pestaña «Filtrar» en Explorar: `FileFilter` (categoría, extensión, antigüedad y tamaño mínimo) sobre el árbol, en segundo plano, con los 200 más grandes y el total. Probado bajo Xvfb. |
| E4 | 2026-12-16 | — | «Mantenimiento» en Aplicaciones: `maintenance(apps)` sugiere `flatpak uninstall --unused`, quitar revisiones desactivadas de Snap y los kernels antiguos de apt (`apt autoremove --purge`) y dnf (`dnf remove --oldinstallonly`), con cuántos y cuánto ocupan. Solo se copian. |
| E2 | 2026-12-16 | — | Proyectos: `.venv`/`venv` (`pyvenv.cfg`), `__pycache__` (solo `.pyc`), `build/` de Gradle (con `tmp`, `intermediates` o `classes`), `.next` (`BUILD_ID` o `build-manifest.json`), `dist/` (ignorada en `.gitignore` de un proyecto con `package.json`), `vendor/` de Composer (`installed.json`) y de Go (`modules.txt`). Sin la señal se sigue recorriendo dentro. |
| E7 | 2026-12-16 | — | «Exportar» (JSON / CSV) en Explorar y Limpieza. Los formatos viven en `ScanReport` (scanner) y `report.rs` (cleaner), compartidos con la CLI, que gana `clean run --json`. |
| E3 | 2026-12-16 | — | Reglas `go-cache`, `jetbrains-cache` y `vscode-cache` (Linux y Windows) y `winget-cache` y `scoop-cache` (Windows), con los lugares nuevos `{config}` y `{app_data}`. |
| D3 | 2026-12-16 | — | «Reescanear carpeta» en el detalle de Explorar: `rescan` recorre solo ese subárbol en un árbol aparte y, si termina, `Tree::replace_contents` lo sustituye y recalcula los totales de los ancestros; si se cancela o falla, el árbol queda como estaba. No toca el historial. Probado con la aplicación real bajo Xvfb. |
| D1 | 2026-12-16 | — | `crates/scanner/benches/scanner.rs` (criterion): árbol sintético de un millón de nodos (70 MiB, falla si pasa de 300), escaneo de 10.000 archivos y reescaneo de una carpeta. `Tree::memory_bytes`. Flujo `bench.yml` semanal y manual. Números en `docs/RENDIMIENTO.md`. |
| D2 (parcial) | 2026-12-16 | — | `docs/RENDIMIENTO.md` con los números; la aplicación anota «ventana visible en N ms» en su registro. Quedan sin medir los fotogramas del treemap (GPU real) y Windows. |
| C9 | 2026-12-16 | — | `CONTRIBUTING.md`: ramas hacia `dev`, commits con icono, comprobaciones de CI, clippy de Windows desde Linux, ciclo `test-writer` → `test-validator` y reglas del código. Enlazado desde el README. |
| C8 | 2026-12-16 | — | `midiskscope-cli completions <shell>` (clap_complete) y el comando oculto `manpages <carpeta>` (clap_mangen, una página por subcomando, en inglés). `scripts/package.sh` los genera en `target/release/generated/` y el `.deb` y el `.rpm` los instalan (comprobado con `dpkg -c` y `rpm -qlp`). |
| C10 | 2026-12-16 | — | Ajuste «Mostrar archivos ocultos» (Escaneo; activado por defecto): si se apaga, `ScanOptions::skip_hidden` salta los nombres con punto y, en Windows, el atributo de oculto (también al leer la MFT), así que Explorar no los muestra. En Avanzado, la dirección de Docker (una ruta se completa a `unix://` o `npipe://`; vacía, la de la CLI) y las rutas de npm y pnpm (vacías, el `PATH`; una ruta que no existe cuenta como no instalada); al cambiarlas se vuelve a comprobar la herramienta. La CLI toma esas rutas del `settings.json` y gana `scan --skip-hidden`. |
| C7 | 2026-12-16 | — | Ajustes «Carpeta de inicio» (General; `None` es la carpeta personal) y sección «Borrado» con el modo por defecto, con el que empiezan los diálogos de borrado y de limpieza. Ocultos y rutas de herramientas pasan a C10. |
| C6 | 2026-12-16 | — | Crate nuevo `midiskscope-i18n` (sin dependencias internas): `Language`, `LanguagePreference` y `Catalog` sobre Fluent. La CLI tiene sus `locales/{es,en}.ftl`, toma el idioma de `MIDISKSCOPE_LANG`, del `settings.json` de la app o del sistema, usa coma decimal en español y traduce la ayuda de clap con claves `help-<comando>-<opción>` (un test exige todas). Los errores de clap y el JSON siguen en inglés. |
| C5 | 2026-12-16 | — | Ctrl+C cancela un `CancelToken` (crate `ctrlc`): `scan` muestra lo leído, `projects` no borra de una búsqueda a medias y `clean` para entre elementos; sale con 130. Un segundo Ctrl+C sale al momento. |
| C4 | 2026-12-16 | — | `projects --delete` exige `--older-than` o `--all` (nuevo); sin ellos lista, avisa y sale con error sin borrar. |
| C3 | 2026-12-16 | — | Título «Proyectos» / «Projects» (clave `view-node` sin cambiar) y nota «(Node · Rust)». La insignia solo si no hay node, npm ni pnpm **y** una búsqueda terminó sin proyectos; antes de buscar no sale. Las tarjetas de npm y pnpm solo de las herramientas instaladas. DISENO §4.6 actualizado. |
| C2 | 2026-12-16 | — | Fila activa en las tablas de Docker y Node: ↑ ↓ la mueven (borde con el color `ring`), un clic la fija, `Espacio` la marca y `Ctrl+C` copia la ruta del proyecto en Node. Al cambiar de pestaña se olvida. |
| C1 | 2026-12-16 | — | `settings.window` guarda límites y si estaba maximizada al cerrar la ventana o salir (no en cada redimensionado). Al abrir se ajustan a la pantalla principal: nunca más grande que ella ni menor que 960×600, y desplazada para quedar dentro. |
| B5 | 2026-12-16 | — | `SECURITY.md`: versiones con soporte, aviso privado por GitHub Security Advisories y modelo de amenazas. |
| B4 | 2026-12-16 | — | `release.yml` genera `SHA256SUMS` con todos los paquetes. La firma de Windows queda documentada en `EMPAQUETADO.md` («Firma en Windows») hasta que haya certificado. |
| B3 | 2026-12-16 | — | `CHANGELOG.md` (Keep a Changelog) y `cliff.toml` para `git-cliff`. El primer `CHANGELOG.md` se generó con un script equivalente porque `git-cliff` no estaba instalado: la primera vez conviene regenerarlo con `git cliff`. Política de versiones en `EMPAQUETADO.md`. |
| B2 | 2026-12-16 | — | `ScanEvent::Finished` lleva `fast_fallback: Option<FastFallback>` (`NotWholeDrive`, `NoPermission`, `Unsupported`); `ntfs::Failure` gana `NoPermission`. Aviso en la barra de estado y nota por stderr en la CLI. |
| B1, B6 | — | — | Siguen pendientes. B1: lista en `docs/PRUEBAS_WINDOWS.md`, sin ejecutar. B6, revisión por código de §12: sin colores fijos en las vistas; atajos de §7 enlazados salvo `Espacio` (marcar fila) que no tiene acción propia; textos es/en con tests de claves; el resto (estados de las 7 vistas, árbol/treemap, degradación de Docker/Node, teclado completo) requiere verlo con la app abierta. |
| A5 | 2026-12-15 | — | El paso `clippy -D warnings` ya corre en `windows-latest` (matriz de `ci.yml`); se anota en el workflow. Cómo comprobarlo desde Linux (`--target x86_64-pc-windows-msvc`) queda en el README hasta que exista `CONTRIBUTING.md` (C9). |
| A4 | 2026-12-15 | — | `.github/dependabot.yml` (Cargo y Actions, semanal, agrupa minor/patch, PR hacia `dev`, `gpui-kit` excluido). Sus PR solo pasarán CI cuando se haga A1. |
| A3 | 2026-12-15 | — | `deny.toml` + job `deny` en CI. Licencias permisivas, fuentes solo crates.io, duplicados en aviso. Ignora RUSTSEC-2026-0543 (chrono sin mantenimiento, sin vulnerabilidad). |
| A2 | 2026-12-15 | — | Solo Apache 2.0 (`LICENSE` y `NOTICE`, titular Erick Arevalo). Los paquetes los instalan; el README los enlaza. |

## Ideas descartadas o aplazadas

Lo que se valoró y no se hará ahora, para no volver a discutirlo.

| Idea | Motivo |
|---|---|
| Monitorización en segundo plano y avisos de espacio bajo | DISENO §11 la excluye del MVP. Si se retoma, debe ser opcional y solo al abrir la app. |
| Desinstalar aplicaciones desde la app | La app nunca desinstala (CLAUDE.md); solo muestra el comando o abre el desinstalador del sistema. |
| Limpiar el registro de Windows | DISENO §11 lo excluye. |
| Sincronización en la nube y telemetría | DISENO §11 las excluye. |
