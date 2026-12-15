# PLANIFICACION.md — MiDiskScope

> Documento de planificación para agentes de IA que implementen el proyecto.
> Léelo completo antes de escribir código. El diseño funcional y de UI está en `DISENO.md`.
> "MiDiskScope" es el nombre definitivo de la aplicación.

---

## 0. Reglas para el agente

1. **Lenguaje:** Rust estable (edición 2021 o superior). Nada de Electron, Tauri ni webviews.
2. **Interfaz:** **GPUI** (el framework de UI de Zed) + **gpui-component** para los componentes. Ver sección 3.
3. **Plataformas objetivo:** Linux (X11 y Wayland) y Windows 10/11 x64. macOS no es objetivo, pero no lo rompas a propósito.
4. **Seguridad primero:** ninguna función borra nada sin confirmación explícita del usuario. Ver sección 7.
5. **Trabaja por fases** (sección 5). No empieces una fase hasta que la anterior cumpla sus criterios de aceptación.
6. **No inventes APIs de GPUI.** GPUI está en desarrollo activo y su API cambia. Antes de usar un tipo o método, compruébalo en el código fuente de la versión fijada (`~/.cargo/registry/src/*/gpui-*/`; con `cargo doc --open -p gpui` o en docs.rs) y en la documentación oficial <https://gpui.rs/docs/>. Si algo no existe, adáptate a lo que haya y deja una nota en `docs/NOTAS_GPUI.md`.
6b. **GPUI se instala desde crates.io** con `cargo add` (ver §3.2). No clones ni uses dependencias git de Zed salvo el "Plan B" documentado allí.
7. **Commits pequeños** por tarea, con mensaje en español: `fase-1: escáner paralelo con jwalk`.
8. Si una decisión no está cubierta aquí ni en `DISENO.md`, elige la opción más simple y segura y anótala en `docs/DECISIONES.md`.

---

## 1. Objetivo del producto

Aplicación de escritorio nativa que:

- Muestra en detalle qué ocupa espacio en disco (carpetas, archivos, tipos de archivo, aplicaciones instaladas).
- Detecta y limpia archivos temporales y cachés de forma segura.
- Si Docker está instalado, lista imágenes, contenedores, volúmenes y caché de build con su tamaño, y permite limpiarlos.
- Detecta el espacio usado por el ecosistema Node: carpetas `node_modules`, caché de npm, store de pnpm y paquetes globales de npm y pnpm.

---

## 2. Arquitectura general

Workspace de Cargo con separación estricta entre lógica y UI. **La lógica no depende de GPUI**, así se puede probar sin ventana y reutilizar en una CLI.

```
midiskscope/
├── Cargo.toml                 # [workspace]
├── crates/
│   ├── core/                  # Tipos compartidos, errores, formato de tamaños, rutas protegidas
│   ├── scanner/               # Recorrido del disco, árbol de tamaños, agregación por tipo
│   ├── cleaner/               # Detección y borrado de temporales (a papelera o definitivo)
│   ├── apps/                  # Aplicaciones instaladas (Linux / Windows)
│   ├── docker/                # Integración con Docker vía bollard
│   ├── node/                  # node_modules, npm, pnpm
│   └── app/                   # Binario GPUI: ventanas, vistas, estado de UI
├── docs/
│   ├── DECISIONES.md
│   └── NOTAS_GPUI.md
├── PLANIFICACION.md
└── DISENO.md
```

### Regla de dependencias

```
app ──► scanner, cleaner, apps, docker, node ──► core
```

- `core` no depende de ningún otro crate del workspace.
- Ningún crate excepto `app` depende de `gpui` o `gpui-component`.
- Los módulos de dominio exponen APIs **síncronas o async sin runtime propio**, más un canal de progreso (ver 4.2).

---

## 3. Uso de GPUI (obligatorio)

### 3.1 Qué es y por qué

GPUI es el framework de UI acelerado por GPU que usa el editor Zed. Es un híbrido entre modo inmediato y modo retenido, con layout tipo flexbox (Taffy) y un API de estilos parecido a Tailwind (`.flex()`, `.gap_2()`, `.bg(...)`). Se eligió porque:

- Renderiza por GPU, así que puede pintar treemaps y listas de cientos de miles de filas con fluidez.
- Es Rust nativo, sin webview, con binarios pequeños.
- Funciona en Linux (Vulkan, vía Blade/wgpu según la versión) y Windows (DirectX 11).

GPUI no trae componentes de alto nivel. Para eso se usa **gpui-component** (de Longbridge), que aporta más de 60 componentes: botones, tablas virtualizadas, árboles, pestañas, diálogos, notificaciones, temas, etc. (se obtiene directamente o a través de `gpui-kit`; ver §3.2).

### 3.2 Dependencias

GPUI **ya se publica en crates.io** y su documentación oficial (<https://gpui.rs/docs/>) indica instalarlo con `cargo`. **No uses dependencias `git` de Zed** salvo que el punto "Plan B" de abajo lo exija.

La documentación oficial separa GPUI en dos crates:

- `gpui`: los tipos de UI (vistas, elementos, estilos, contextos).
- `gpui_platform`: conecta GPUI con el sistema operativo (ventanas, eventos, render). Aporta la función `application()`.

Con estas features (según la documentación oficial):

- `font-kit`: renderizado de texto en macOS (en Windows y Linux se puede dejar activa sin problema).
- `wayland` y `x11`: necesarias para abrir ventanas en Linux. En Windows se pueden dejar las tres activadas.

**Comando oficial** (ejecutar en `crates/app/`):

```sh
cargo add gpui gpui_platform --features gpui_platform/font-kit,gpui_platform/wayland,gpui_platform/x11
```

Esto deja en `crates/app/Cargo.toml` algo equivalente a lo siguiente (las versiones las resuelve `cargo add`; la documentación no las lista):

```toml
[dependencies]
gpui = "<VERSION_RESUELTA>"
gpui_platform = { version = "<VERSION_RESUELTA>", features = ["font-kit", "wayland", "x11"] }
```

**Componentes (gpui-component).** La documentación oficial de GPUI no cubre gpui-component. Según el README de ese proyecto, hay dos vías; decide con este orden:

1. **Preferida:** el crate `gpui-kit` (`gpui-kit = "0.7"` según su README, verificar la última versión con `cargo search gpui-kit`). Fija la versión de GPUI compatible y reexporta GPUI, los componentes y los iconos, lo que evita tener dos copias de `gpui`. En ese caso **no añadas `gpui` ni `gpui_platform` por separado**; usa `gpui_kit::application()` y `gpui_kit::init(cx)`, y revisa en su documentación cómo activar los backends de Linux.
2. **Alternativa:** `gpui` + `gpui_platform` (comando oficial de arriba) + `gpui-component` por separado. Antes de aceptarla, ejecuta `cargo tree -d` y comprueba que **solo hay una versión de `gpui`** en el árbol. Si hay dos, usa la vía 1 o el Plan B.

**Plan B (solo si la versión de crates.io no tiene algo imprescindible o choca con gpui-component):** dependencia git con revisión fija, siempre con la misma `rev` para todos los crates de Zed:

```toml
gpui          = { git = "https://github.com/zed-industries/zed", rev = "<REV_FIJADA>" }
gpui_platform = { git = "https://github.com/zed-industries/zed", rev = "<REV_FIJADA>", features = ["font-kit", "wayland", "x11"] }
```

Reglas de versionado:

1. Fija versiones exactas (`=x.y.z`) de `gpui`, `gpui_platform` y de la vía elegida para componentes. GPUI sigue en desarrollo activo y su API cambia entre versiones.
2. Sube de versión **solo** en una tarea dedicada, nunca de paso en otra, y ejecuta los tests y la galería de la app antes de aceptarla.
3. Anota en `docs/NOTAS_GPUI.md` las versiones usadas, la vía elegida y cualquier diferencia de API encontrada.
4. Commitea `Cargo.lock` (es una aplicación, no una librería).

**Punto de entrada mínimo** (de la documentación oficial; adáptalo a la versión resuelta):

```rust
use gpui::{App, AppContext, Bounds, Context, IntoElement, ParentElement, QuitMode, Render,
           SharedString, Styled, TaskExt, Window, WindowBounds, WindowOptions, div, px, rgb, size};
use gpui_platform::application;

struct HelloWorld { text: SharedString }

impl Render for HelloWorld {
    fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().flex().justify_center().items_center()
            .bg(rgb(0x505050)).text_xl().text_color(rgb(0xffffff))
            .child(format!("Hello, {}!", self.text))
    }
}

fn main() {
    application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(500.0), px(500.0)), cx);
            cx.open_window(
                WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
                |_, cx| cx.new(|_| HelloWorld { text: "World".into() }),
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
```

Este ejemplo es el **primer entregable de la Fase 0**: debe compilar y abrir una ventana en Linux y Windows antes de añadir cualquier otra cosa.

### 3.3 Conceptos de GPUI que el agente debe usar

| Concepto | Uso en este proyecto |
|---|---|
| `gpui_platform::application()` / `App` | Punto de entrada (`application().run(|cx| ...)`). Inicializa gpui-component (`init(cx)`), el tema y abre la ventana principal. |
| `Entity<T>` | Todo el estado de UI vive en entidades: `Entity<ScanState>`, `Entity<DockerState>`, etc. |
| `Render` | Cada vista (pantalla) es una entidad que implementa `Render`. |
| `RenderOnce` / `IntoElement` | Para piezas sin estado propio (tarjeta de resumen, fila de tabla, barra de tamaño). |
| `Context<T>` / `cx.notify()` | Al cambiar el estado, llamar a `cx.notify()` para repintar. |
| `cx.spawn` / `cx.background_spawn` (o `background_executor().spawn`) | El escaneo y las llamadas a Docker o npm corren en segundo plano. **Nunca bloquear el hilo de UI.** |
| `EventEmitter` / `cx.subscribe` | Comunicación entre vistas (ej.: "carpeta seleccionada" del árbol al treemap). |
| `actions!` + key bindings | Atajos: `Ctrl+R` reescanear, `Delete` mover a papelera, `Ctrl+F` buscar. |
| `uniform_list` / tabla virtualizada | Listas de archivos grandes. Prohibido renderizar todas las filas a la vez. |
| `canvas` / `paint_quad` | Dibujo del treemap a medida (ver 3.5). |
| Tema (`gpui_component::theme`) | Claro, oscuro y seguir al sistema. Colores siempre desde el tema, nunca valores fijos en las vistas. |

### 3.4 Patrón de trabajo en segundo plano

Patrón obligatorio para cualquier operación lenta (escaneo, Docker, npm, borrado):

```rust
// Esquema orientativo. Verificar firmas exactas en la versión fijada de gpui.
impl ScanView {
    fn start_scan(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        let (tx, rx) = flume::unbounded::<ScanEvent>();
        self.state = ScanStatus::Running { files: 0, bytes: 0 };
        cx.notify();

        // 1) Trabajo pesado fuera del hilo de UI
        cx.background_spawn(async move {
            scanner::scan(root, ScanOptions::default(), tx);
        }).detach();

        // 2) Recibir progreso y actualizar la entidad por lotes
        cx.spawn(async move |this, cx| {
            while let Ok(ev) = rx.recv_async().await {
                let _ = this.update(cx, |view, cx| {
                    view.apply(ev);
                    cx.notify();
                });
            }
        }).detach();
    }
}
```

Reglas:

- El escáner envía eventos **agrupados** (cada ~100 ms o cada N archivos), no uno por archivo.
- Cada tarea larga tiene un `CancellationToken` (o `Arc<AtomicBool>`) para poder cancelarla desde la UI.
- Los errores llegan como evento y se muestran como notificación, no con `panic!`.

### 3.5 Treemap a medida

gpui-component no incluye treemap. Implementarlo en `crates/app/src/widgets/treemap.rs`:

- Algoritmo **squarified** (Bruls et al.). El cálculo de rectángulos va en una función pura y probada, separada del pintado.
- Pintado con el elemento `canvas` de GPUI: un `paint_quad` por rectángulo y una etiqueta solo si cabe.
- Limitar a los ~2.000 rectángulos más grandes por nivel y agrupar el resto en "Otros".
- Interacción: hover para ver ruta y tamaño, clic para seleccionar, doble clic para entrar, `Backspace` para subir.
- Color por categoría de archivo (ver `DISENO.md`).

### 3.6 Riesgos de GPUI y mitigación

| Riesgo | Mitigación |
|---|---|
| API inestable entre versiones | Versión exacta fijada; capa fina `app/src/ui_kit/` que envuelve los componentes usados, para cambiar en un solo sitio. |
| Dos versiones de `gpui` en el árbol (por gpui-component) | `cargo tree -d` en CI; usar `gpui-kit` o el Plan B de §3.2. |
| Wayland o drivers de GPU con problemas | Activar las features `wayland` y `x11` de `gpui_platform`; probar en ambos. Documentar requisitos de Vulkan. Mensaje de error claro si no hay GPU compatible. |
| Pocas fuentes de documentación | Usar <https://gpui.rs/docs/>, docs.rs y la galería (`story`) de gpui-component como referencia. |
| Compilación lenta | `[profile.dev] opt-level = 1` para dependencias; usar `mold` (Linux) o `lld`. |

### 3.7 Requisitos de sistema para compilar

La documentación oficial pide **instalar primero las dependencias del sistema** de cada SO (capítulo *Installation → System dependencies* en <https://gpui.rs/docs/installation/>). Léelo antes de compilar y copia la lista exacta a `README.md`.

- **Linux:** punto de partida habitual: `libxkbcommon-dev`, `libwayland-dev`, `libxcb*-dev`, `libvulkan-dev`, `libfontconfig-dev`, `libssl-dev`, `pkg-config`, `clang`. **La lista oficial manda** sobre esta.
- **Windows:** MSVC toolchain y Windows SDK. Sin dependencias extra en tiempo de ejecución.
- Si falla la compilación por una librería ausente, añádela a la lista del README y al paso de CI.

---

## 4. Crates de dominio

### 4.1 Dependencias externas sugeridas

| Área | Crate | Notas |
|---|---|---|
| Recorrido de disco | `jwalk` | Paralelo. Alternativa: `walkdir` + `rayon`. |
| Tamaño real en disco | `filesize` | Tamaño asignado (bloques) además del tamaño lógico. |
| Identificar hard links | `same-file` o inode/file-id propio | Evita contar dos veces. |
| Papelera | `trash` | Linux (freedesktop) y Windows (Papelera de reciclaje). |
| Docker | `bollard` | API de Docker sin depender del CLI. |
| Async | `tokio` (solo dentro de `docker` y `node`, runtime propio en un hilo) | GPUI tiene su propio ejecutor; no mezclar sin aislar. |
| Canales | `flume` | Funciona tanto sync como async. |
| Errores | `thiserror` (libs), `anyhow` (app) | |
| Serialización | `serde`, `serde_json` | Salidas JSON de npm, pnpm y docker. |
| Rutas de sistema | `directories` / `dirs` | Caché, temp, home por plataforma. |
| Registro de Windows | `winreg` | Solo con `cfg(windows)`. |
| Logs | `tracing`, `tracing-subscriber` | Archivo de log en el directorio de datos de la app. |
| Formato de tamaños | `humansize` o función propia en `core` | Unidades IEC (KiB, MiB, GiB). |

### 4.2 Contrato común de los módulos

Cada módulo de dominio expone:

```rust
pub trait Provider {
    type Item;
    fn is_available(&self) -> Availability;          // ej.: Docker no instalado
    fn collect(&self, progress: Sender<Progress>, cancel: CancelToken) -> Result<Vec<Self::Item>>;
}

pub trait Cleanable {
    fn preview(&self, items: &[ItemId]) -> CleanPlan;          // qué se borrará y cuánto se libera
    fn execute(&self, plan: CleanPlan, mode: DeleteMode,
               progress: Sender<Progress>, cancel: CancelToken) -> CleanReport;
}

pub enum DeleteMode { ToTrash, Permanent, ViaTool }   // ViaTool = docker prune, pnpm store prune...
```

### 4.3 Detalle por crate

**`core`**
- `ByteSize`, formato IEC, `NodeId`, `Category` (Video, Imagen, Audio, Documento, Código, Comprimido, Ejecutable, Sistema, Caché, Otro).
- `ProtectedPaths`: lista de rutas que nunca se borran (`/`, `/usr`, `/etc`, `/boot`, `C:\Windows`, `C:\Program Files`, el home completo, etc.).
- Errores comunes.

**`scanner`**
- Árbol compacto en arena: `Vec<Node>` con índices, no `Box` recursivos. Objetivo: menos de 100 bytes por nodo.
- Para cada nodo: nombre, tamaño lógico, tamaño en disco, número de archivos, fecha de modificación y categoría.
- Agregados: por categoría, por extensión, top N de archivos más grandes y archivos viejos (> 1 año sin modificar).
- No seguir enlaces simbólicos. No cruzar a otros sistemas de archivos por defecto (opción configurable). En Linux, saltar `/proc`, `/sys`, `/dev` y `/run`.
- Hard links contados una sola vez (por `(dev, inode)` en Linux y por file ID en Windows).
- Errores de permisos: contarlos y listarlos, sin abortar.
- **Fase posterior (opcional):** lectura directa de la MFT de NTFS en Windows para escaneo rápido, tras flag y solo con permisos de administrador.

**`cleaner`**
- Reglas de limpieza declarativas (`rules/linux.toml`, `rules/windows.toml`) con: id, nombre, rutas o patrones, antigüedad mínima, si necesita admin y nivel de riesgo.
- Linux: `/tmp` (solo del usuario y con más de 24 h), `~/.cache/*`, papelera (`~/.local/share/Trash`), logs de journald (vía `journalctl --vacuum-*`, requiere admin), cachés de apt/dnf/pacman (requiere admin), miniaturas.
- Windows: `%TEMP%`, `C:\Windows\Temp` (admin), Papelera, cachés de navegadores (Chrome, Edge, Firefox) solo si el navegador está cerrado, `SoftwareDistribution\Download` (admin), volcados de errores.
- Saltar archivos en uso (bloqueados) sin fallar.

**`apps`**
- Linux: `dpkg-query`, `rpm -qa`, `pacman -Qi`, `flatpak list --columns=...`, `snap list` y AppImages en `~/Applications`. Detectar cuáles existen.
- Windows: registro `HKLM` y `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall` (64 y 32 bits): `DisplayName`, `EstimatedSize`, `InstallLocation`, `Publisher`, `InstallDate`. Si falta `EstimatedSize`, calcular el tamaño de `InstallLocation`.
- **No desinstalar desde la app en el MVP.** Solo mostrar y abrir el desinstalador del sistema.

**`docker`**
- Conexión con `bollard`: socket Unix en Linux y named pipe en Windows (Docker Desktop). Respetar `DOCKER_HOST`.
- Datos: `/system/df` (imágenes, contenedores, volúmenes, caché de build), con tamaño, tamaño compartido, etiquetas, fecha y si está en uso.
- Estados: no instalado, instalado pero daemon apagado, sin permisos (usuario fuera del grupo `docker`) y disponible.
- Limpieza: borrar imágenes individuales, `image prune` (huérfanas o todas sin usar), `container prune`, `volume prune` (**riesgo alto**, aviso extra) y `builder prune`.
- Fallback: si `bollard` falla, intentar `docker system df -v --format json` por CLI.

**`node`**
- Buscar carpetas `node_modules` bajo rutas elegidas por el usuario (por defecto el home), sin entrar dentro de `node_modules` anidados. Para cada uno: ruta del proyecto, tamaño, fecha del último cambio en el proyecto y gestor detectado (`package-lock.json`, `pnpm-lock.yaml`, `yarn.lock`).
- npm: `npm config get cache`, tamaño de la caché, `npm ls -g --depth=0 --json` para globales con su tamaño.
- pnpm: `pnpm store path`, tamaño real del store (cuidado con los hard links: el espacio real está en el store, no en cada `node_modules`), `pnpm ls -g --json`.
- Limpieza: borrar `node_modules` seleccionados (a papelera), `npm cache clean --force`, `pnpm store prune`.
- Si `npm` o `pnpm` no están en el PATH, marcar como no disponible pero seguir detectando `node_modules`.

---

## 5. Fases y tareas

Cada fase termina con: compila en Linux y Windows, `cargo clippy -- -D warnings` limpio, tests en verde y criterios de aceptación cumplidos.

### Fase 0 — Esqueleto (1–2 días)
- [x] Workspace con todos los crates vacíos y la regla de dependencias.
- [x] Instalar dependencias del sistema (§3.7) y añadir GPUI con `cargo add` (§3.2); fijar versiones y documentar en `docs/NOTAS_GPUI.md`.
- [ ] Compilar y ejecutar el "Hello World" oficial de §3.2 en Linux y Windows. _(Linux verificado; falta ejecutarlo en Windows)_
- [x] Decidir y documentar la vía de componentes (`gpui-kit` o `gpui-component` por separado) y verificar con `cargo tree -d` que no hay `gpui` duplicado.
- [x] Ventana GPUI con barra lateral de navegación y vistas vacías (ver `DISENO.md` §3).
- [x] Tema claro/oscuro funcionando.
- [x] CI (GitHub Actions): build + clippy + test en `ubuntu-latest` y `windows-latest`.

**Aceptación:** la app abre en ambos sistemas, se navega entre vistas vacías y cambia el tema.

### Fase 1 — Escáner y visualización (1–2 semanas)
- [x] `scanner` con jwalk, árbol en arena, hard links, cancelación y progreso.
- [x] Tests con árboles temporales (`tempfile`), incluidos symlinks, hard links y sin permisos.
- [x] Vista "Explorar": selector de unidad/carpeta, progreso, árbol + treemap + panel de detalle.
- [x] Vista "Resumen": uso por unidad, por categoría y top 20 de archivos.
- [x] Acciones: abrir en el gestor de archivos, copiar ruta, mover a papelera (con confirmación).

**Aceptación:** escanea un home de 500.000 archivos sin congelar la UI; los tamaños coinciden con `du -s` (Linux) o con las propiedades de carpeta (Windows) con un margen menor al 1 %.

### Fase 2 — Limpieza de temporales (1 semana)
- [x] `cleaner` con reglas TOML por plataforma.
- [x] Vista "Limpieza": categorías con casillas, tamaño estimado, vista previa y ejecución.
- [x] Elevación de permisos solo para reglas que la requieran (`pkexec` en Linux; relanzar con UAC en Windows, o un proceso auxiliar elevado).
- [x] Informe final: liberado, saltado y errores.

**Aceptación:** nunca toca una ruta de `ProtectedPaths` (test dedicado); los archivos en uso se saltan sin error fatal.

### Fase 3 — Docker (3–5 días)
- [x] `docker` con bollard y los cuatro estados de disponibilidad.
- [x] Vista "Docker": pestañas Imágenes / Contenedores / Volúmenes / Caché de build con tablas ordenables.
- [x] Acciones de borrado individual y prune, con confirmación y aviso reforzado para volúmenes.

**Aceptación:** con Docker apagado o sin instalar la vista muestra un estado claro, sin errores; los tamaños coinciden con `docker system df`.

### Fase 4 — Node (npm / pnpm) (3–5 días)
- [x] `node` con búsqueda de `node_modules`, cachés y globales.
- [x] Vista "Node": lista de proyectos con `node_modules` (ordenable por tamaño y antigüedad), tarjetas de caché npm y store pnpm, y globales.
- [x] Selección múltiple ("todos los de más de 90 días") y borrado.

**Aceptación:** el tamaño del store de pnpm no se duplica en los proyectos que lo enlazan; las limpiezas usan las herramientas oficiales cuando existen.

### Fase 5 — Aplicaciones instaladas (3–5 días)
- [x] `apps` para Linux (gestores detectados) y Windows (registro).
- [x] Vista "Aplicaciones": tabla con nombre, tamaño, origen, fecha y botón "Abrir desinstalador".

### Fase 6 — Pulido y distribución (1 semana)
- [x] Ajustes: carpetas excluidas, cruzar sistemas de archivos, idioma (es/en), tema.
- [x] Historial: guardar el último escaneo (opcional, comprimido) para comparar.
- [x] Empaquetado: AppImage y `.deb` en Linux (`cargo-packager` o `cargo-deb`), `.rpm` para Fedora (`cargo-generate-rpm`); instalador MSI o NSIS en Windows; icono y metadatos. Ver `docs/EMPAQUETADO.md`.
- [x] Revisión de accesibilidad: navegación completa con teclado y contraste.

### Fase 7 — Opcional
- [x] Escaneo rápido NTFS por MFT (`scanner::ntfs`; en Windows, al escanear una unidad entera con el ajuste activado y permisos de administrador).
- [x] CLI (`midiskscope-cli`) reutilizando los crates de dominio: `scan`, `clean list|run`, `apps`, `docker` y `projects`.
- [x] Otros ecosistemas: Cargo (`~/.cargo/registry`, `target/`), pip/uv, Gradle, Maven, yarn y caché de Flatpak. Las cachés son reglas de Limpieza; las carpetas `target/` aparecen junto a los `node_modules` en la vista Node.

---

## 6. Pruebas

- **Unitarias:** algoritmo squarified, formato de tamaños, reglas de limpieza y parseo de salidas JSON de npm/pnpm/docker (usar fixtures en `tests/fixtures/`).
- **Integración:** escáner sobre árboles generados con `tempfile`; cleaner en modo simulación (`dry_run`) que verifica que solo se tocan las rutas esperadas.
- **Docker y Node:** tests marcados con `#[ignore]` que se ejecutan solo si la herramienta está presente.
- **UI:** usar el soporte de tests de GPUI (`#[gpui::test]`, feature `test-support`) para la lógica de las entidades de estado. El pintado se verifica a mano.
- **Rendimiento:** benchmark (`criterion`) del escáner sobre un árbol sintético de 1 millón de entradas.

---

## 7. Seguridad (no negociable)

1. Todo borrado pasa por `preview()` → diálogo de confirmación con lista y tamaño total → `execute()`.
2. Por defecto se usa `DeleteMode::ToTrash`. El borrado permanente requiere una casilla explícita en el diálogo.
3. `ProtectedPaths` se comprueba en `execute()`, no solo en la UI.
4. No se resuelven symlinks al borrar: se borra el enlace, nunca el destino.
5. Elevación de privilegios solo por acción y nunca la app entera.
6. Modo simulación disponible en ajustes (muestra qué haría, sin borrar).
7. Cada borrado queda registrado en el log con ruta, tamaño, modo y resultado.

---

## 8. Definición de terminado (MVP = fases 0–4)

- Funciona en Ubuntu 24.04+ (X11 y Wayland), Fedora reciente y Windows 10/11.
- UI fluida (60 fps en navegación del treemap) con escaneos de más de 500.000 archivos.
- Ninguna operación destructiva sin confirmación.
- Tests y clippy en verde en CI para ambas plataformas.
- `README.md` con capturas, requisitos y cómo compilar.
