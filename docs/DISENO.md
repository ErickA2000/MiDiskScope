# DISENO.md — MiDiskScope

> Especificación del diseño funcional y de interfaz, escrita para que un agente de IA la implemente sin ambigüedad.
> La pila técnica, las fases y las reglas de GPUI están en `PLANIFICACION.md`.
> Convención: **DEBE** = obligatorio, **DEBERÍA** = recomendado, **PUEDE** = opcional.

---

## 1. Principios de diseño

1. **Claridad antes que densidad:** el usuario debe entender en menos de 5 segundos qué ocupa más espacio.
2. **Seguro por defecto:** las acciones destructivas son visibles pero nunca accidentales.
3. **Siempre receptiva:** toda operación larga muestra progreso y se puede cancelar.
4. **Coherencia:** mismos componentes, colores y textos para conceptos iguales en todas las vistas.
5. **Teclado completo:** todo lo que se hace con ratón se puede hacer con teclado.

---

## 2. Modelo de datos visible para el usuario

| Entidad | Campos mostrados | Fuente |
|---|---|---|
| Unidad / volumen | Nombre, punto de montaje o letra, total, usado, libre, sistema de archivos | `scanner` / SO |
| Nodo (carpeta o archivo) | Nombre, ruta, tamaño, tamaño en disco, % del padre, nº de archivos, última modificación, categoría | `scanner` |
| Categoría de archivo | Nombre, color, tamaño total, nº de archivos | `scanner` |
| Regla de limpieza | Nombre, descripción, tamaño estimado, nº de archivos, riesgo, requiere admin | `cleaner` |
| Aplicación | Nombre, versión, editor, tamaño, origen (apt, flatpak, registro…), fecha de instalación | `apps` |
| Imagen Docker | Repositorio:etiqueta, ID corto, tamaño, tamaño compartido, creada, en uso (sí/no) | `docker` |
| Contenedor Docker | Nombre, imagen, estado, tamaño de escritura, creado | `docker` |
| Volumen Docker | Nombre, tamaño, en uso, driver | `docker` |
| Caché de build | Tamaño total, tamaño reclamable | `docker` |
| Proyecto con `node_modules` | Nombre del proyecto, ruta, tamaño, gestor (npm/pnpm/yarn), última actividad | `node` |
| Caché npm / store pnpm | Ruta, tamaño, botón de limpieza | `node` |
| Paquete global | Nombre, versión, gestor, tamaño | `node` |

### 2.1 Categorías y colores

Los colores DEBEN salir del tema (tokens), no de valores fijos. Valores de referencia para el tema oscuro:

| Categoría | Token | Ejemplos de extensión | Color ref. |
|---|---|---|---|
| Video | `cat.video` | mp4, mkv, mov, avi | `#E5484D` |
| Imagen | `cat.image` | jpg, png, heic, raw, psd | `#F76B15` |
| Audio | `cat.audio` | mp3, flac, wav, ogg | `#FFC53D` |
| Documento | `cat.document` | pdf, docx, xlsx, odt, md | `#46A758` |
| Código | `cat.code` | rs, js, ts, py, json | `#12A594` |
| Comprimido | `cat.archive` | zip, tar, gz, 7z, iso | `#0090FF` |
| Ejecutable | `cat.binary` | exe, msi, AppImage, so, dll | `#8E4EC6` |
| Caché / temporal | `cat.cache` | rutas de caché, tmp | `#D6409F` |
| Sistema | `cat.system` | rutas del SO | `#8B8D98` |
| Otro | `cat.other` | resto | `#5B5B66` |

Mapa de extensiones en `crates/core/src/category.rs`, sin distinguir mayúsculas y minúsculas.

---

## 3. Estructura de la ventana

```
┌────────────────────────────────────────────────────────────────────────┐
│ Barra de título (nativa o personalizada con gpui-component TitleBar)  │
├──────────────┬─────────────────────────────────────────────────────────┤
│              │  Encabezado de vista: título · acciones · búsqueda      │
│  Barra       ├─────────────────────────────────────────────────────────┤
│  lateral     │                                                         │
│              │               Contenido de la vista                     │
│  · Resumen   │                                                         │
│  · Explorar  │                                                         │
│  · Limpieza  │                                                         │
│  · Apps      │                                                         │
│  · Docker    │                                                         │
│  · Proyectos │                                                         │
│  · Duplicados│                                                         │
│  ──────────  │                                                         │
│  · Ajustes   │                                                         │
├──────────────┴─────────────────────────────────────────────────────────┤
│ Barra de estado: tarea en curso · progreso · espacio liberado en sesión│
└────────────────────────────────────────────────────────────────────────┘
```

- Tamaño mínimo de ventana: **960 × 600**. Tamaño inicial: 1280 × 800 o el último usado.
- Barra lateral: 220 px, plegable a 56 px (solo iconos) con `Ctrl+B`.
- Docker y Proyectos en la barra lateral muestran una insignia gris "No disponible" si la herramienta no está (Proyectos, solo si además no encontró proyectos); la vista sigue siendo accesible y explica cómo instalarla.
- La barra de estado DEBE mostrar siempre la tarea de fondo activa, con botón "Cancelar".

---

## 4. Vistas

Cada vista se describe con: propósito, layout, componentes, estados y acciones.
Todas las vistas DEBEN implementar estos estados: **Vacío**, **Cargando**, **Con datos**, **Error**, y cuando aplique **No disponible**.

### 4.1 Resumen (vista inicial)

**Propósito:** responder "¿dónde está mi espacio?" de un vistazo.

**Layout:**
```
┌─ Unidades ───────────────────────────────────────────────┐
│ [Tarjeta unidad]  [Tarjeta unidad]  [Tarjeta unidad]      │
└──────────────────────────────────────────────────────────┘
┌─ Por categoría ──────────────┐ ┌─ Recuperable ───────────┐
│ Barra apilada horizontal      │ │ Temporales      3.2 GiB │
│ + leyenda con tamaños         │ │ Docker          8.1 GiB │
│                               │ │ node_modules    5.4 GiB │
│                               │ │ Cachés npm/pnpm 2.0 GiB │
│                               │ │ [Ir a limpiar]          │
└───────────────────────────────┘ └─────────────────────────┘
┌─ 20 archivos más grandes ────────────────────────────────┐
│ Tabla: nombre · ruta · tamaño · categoría · modificado   │
└──────────────────────────────────────────────────────────┘
```

- **Tarjeta de unidad:** nombre, barra de uso (verde < 75 %, ámbar 75–90 %, rojo > 90 %), "usado / total" y botón "Escanear".
- **Recuperable:** cada fila enlaza a su vista. Muestra "—" si aún no se ha calculado y un spinner mientras calcula.
- **Vacío:** si no hay escaneo, mostrar las tarjetas de unidad y un botón primario grande "Escanear mi carpeta personal".
- **Evolución** (con el historial activado y dos o más escaneos completos de la misma carpeta): gráfico de área con el total de cada escaneo (hasta 100 puntos) y, en la cabecera, «N escaneos desde el …». El eje vertical no empieza en cero para que se vean los cambios; si todos los puntos son del mismo día, el eje muestra la hora. Solo hay puntos de escaneos que lanza el usuario (§11). Va antes de «Desde el último escaneo».

### 4.2 Explorar

**Propósito:** navegar el árbol de tamaños en detalle.

**Layout (tres paneles redimensionables):**
```
┌─ Ruta (breadcrumb) ─────────────────────────────────────────────────┐
├──────────────────┬──────────────────────────────────┬────────────────┤
│ Árbol            │ Treemap                          │ Detalle        │
│ (30 %)           │ (50 %)                           │ (20 %)         │
│ ▸ Documentos 12G │                                  │ Nombre         │
│ ▾ Videos     40G │   rectángulos coloreados por     │ Ruta           │
│   ▸ 2024     22G │   categoría, proporcionales      │ Tamaño         │
│   ▸ 2025     18G │   al tamaño                      │ En disco       │
│ ▸ .cache      6G │                                  │ Archivos       │
│                  │                                  │ Modificado     │
│                  │                                  │ [Acciones]     │
├──────────────────┴──────────────────────────────────┴────────────────┤
│ Pestañas inferiores: [Por tipo] [Por extensión] [Más grandes] [Viejos] [Filtrar]│
└──────────────────────────────────────────────────────────────────────┘
```

**Pestaña «Filtrar»:** cuatro desplegables (categoría, extensión entre las 30 que más ocupan, «sin tocar» desde hace más de 30 días / 90 días / 1 año / 2 años y tamaño mínimo de 10 MiB / 100 MiB / 1 GiB / 10 GiB), «Quitar filtros» si hay alguno y el resumen «N archivos · tamaño». Lista los 200 más grandes que pasan el filtro; el cálculo va en segundo plano y se repite si el árbol cambia.

**Exportar:** en el encabezado, con el escaneo terminado, un botón «Exportar» con un menú JSON / CSV guarda el informe (los mismos campos que `midiskscope-cli scan --json`) donde elija el usuario.

**Árbol:**
- Lista virtualizada. Columnas: nombre, barra de % relativa al padre, tamaño y nº de archivos.
- Ordenado por tamaño descendente por defecto; clic en la cabecera para cambiar el orden.
- Los hijos se cargan al expandir (el árbol completo ya está en memoria; solo se materializan las filas visibles).

**Treemap:**
- Muestra los hijos del nodo seleccionado. Etiqueta "nombre + tamaño" solo si el rectángulo mide más de 60 × 24 px.
- Hover: borde resaltado y tooltip con ruta completa, tamaño y %.
- Clic: selecciona (sincroniza con árbol y detalle). Doble clic o `Enter`: entra. `Backspace`: sube un nivel.
- Selección del árbol y del treemap DEBEN estar siempre sincronizadas (una sola fuente de verdad en la entidad de estado).

**Detalle — acciones:**
- "Abrir en el gestor de archivos", "Copiar ruta", "Reescanear carpeta" (solo en carpetas; vuelve a recorrer ese subárbol sin tocar el resto y no actualiza el historial) y "Mover a papelera…" (abre el diálogo de confirmación, §6.1).
- Si la ruta está en `ProtectedPaths`, el botón de borrar se muestra deshabilitado con el tooltip "Ruta protegida del sistema".

**Durante el escaneo:**
- El árbol y el treemap se actualizan progresivamente (máximo cada 250 ms).
- Barra de progreso indeterminada con contadores: archivos, carpetas, tamaño acumulado, tiempo y errores de permiso (enlace "Ver").

### 4.3 Limpieza

**Propósito:** liberar espacio de temporales y cachés del sistema de forma segura.

**Layout:**
```
┌─ Encabezado ─────────────────────────────────────────────────────┐
│ Total seleccionado: 4.7 GiB      [Analizar]  [Limpiar seleccionado]│
├──────────────────────────────────────────────────────────────────┤
│ ☑ Temporales del usuario        1.2 GiB   ● bajo                 │
│ ☑ Caché de miniaturas           340 MiB   ● bajo                 │
│ ☑ Papelera                      2.1 GiB   ● medio                │
│ ☐ Caché de paquetes (apt)       900 MiB   ● bajo   🛡 admin      │
│ ☐ Caché de Chrome               210 MiB   ● medio  ⚠ cerrar navegador│
│   ▸ (expandir muestra rutas y nº de archivos)                    │
└──────────────────────────────────────────────────────────────────┘
```

- Al abrir la vista se ejecuta "Analizar" de forma automática si no hay datos.
- **Riesgo:** bajo (verde), medio (ámbar) y alto (rojo). Las de riesgo alto nunca vienen marcadas por defecto.
- Reglas que requieren admin muestran un icono de escudo; al limpiar se pide elevación una sola vez para el lote.
- Reglas con condición (ej.: navegador abierto) se muestran deshabilitadas con el motivo.
- Al terminar: panel de resultado con liberado, saltados (con motivo) y errores.
- **Exportar** (JSON / CSV): el resultado de la última limpieza o, si no la hay, el análisis; el mismo formato que `midiskscope-cli clean list --json` y `clean run --json`.

### 4.4 Aplicaciones

**Propósito:** ver qué aplicaciones instaladas ocupan más.

- Tabla virtualizada: icono (si hay), nombre, versión, editor, tamaño, origen y fecha de instalación.
- Filtros: por origen (chips: apt, dnf, pacman, flatpak, snap, AppImage, Windows) y búsqueda por nombre.
- Orden por defecto: tamaño descendente. Tamaño desconocido se muestra como "—" y va al final.
- Acción por fila: "Abrir desinstalador del sistema" (Windows: `UninstallString`; Linux: mostrar el comando sugerido para copiar, ej. `sudo apt remove <paquete>`). **La app no desinstala directamente.**
- **Mantenimiento** (botón en el encabezado, solo si hay algo que sugerir): comandos para copiar que quitan runtimes de Flatpak sin usar (`flatpak uninstall --unused`), revisiones desactivadas de Snap y kernels antiguos de apt (`sudo apt autoremove --purge`) y dnf (`sudo dnf remove --oldinstallonly`), con cuántos kernels y cuánto ocupan. Tampoco se ejecutan.

### 4.5 Docker

**Propósito:** ver y limpiar el espacio que usa Docker.

**Estados especiales (DEBEN tener pantalla propia):**
| Estado | Mensaje | Acción |
|---|---|---|
| No instalado | "Docker no está instalado en este equipo." | Enlace a la documentación de instalación |
| Daemon apagado | "Docker está instalado pero no está en ejecución." | "Reintentar" |
| Sin permisos | "Tu usuario no tiene acceso al socket de Docker." | Mostrar el comando para añadirse al grupo `docker` |
| Disponible | — | Vista normal |

**Vista normal:**
```
┌─ Resumen ────────────────────────────────────────────────────────┐
│ Imágenes 12.4 GiB (reclamable 6.1) · Contenedores 1.2 GiB ·       │
│ Volúmenes 3.3 GiB · Caché de build 4.0 GiB    [Limpieza rápida ▾] │
├─ [Imágenes] [Contenedores] [Volúmenes] [Caché de build] ─────────┤
│ ☐ node:22-alpine     a1b2c3   180 MiB  hace 3 meses  en uso      │
│ ☐ postgres:16        d4e5f6   430 MiB  hace 1 año    sin usar    │
│ ☐ <none>:<none>      789abc   1.1 GiB  hace 2 años   huérfana    │
└──────────────────────────────────────────────────────────────────┘
```

- **Limpieza rápida (menú):** "Imágenes huérfanas", "Imágenes sin usar", "Contenedores detenidos", "Caché de build" y "Volúmenes sin usar ⚠".
- Imágenes en uso: casilla deshabilitada con tooltip "Usada por el contenedor X".
- Volúmenes: confirmar con un diálogo de riesgo alto (§6.1), escribiendo la palabra `BORRAR`.
- Explicar con un icono de ayuda que el "tamaño compartido" entre imágenes se cuenta una sola vez en el total.
- **Podman:** su API es compatible; sin dirección en Ajustes, si no hay socket de Docker en la ruta por defecto se usa el de Podman (`$XDG_RUNTIME_DIR/podman/podman.sock` o `/run/podman/podman.sock`) y el subtítulo dice «Podman». En Windows, la tubería de `podman machine` se elige en Ajustes.
- **Disco virtual** (solo Windows; botón en el encabezado, también con Docker parado): tamaño de `docker_data.vhdx` / `ext4.vhdx` de Docker Desktop y de las distribuciones de WSL, que no se reducen solos, y el comando para compactarlos (`wsl --shutdown; Optimize-VHD …`, o `diskpart` en Windows Home). Solo se muestra.

### 4.6 Proyectos (Node · Rust)

**Propósito:** encontrar y liberar el espacio de los proyectos de desarrollo: `node_modules`, las carpetas `target/` de Rust y otras de compilación o dependencias (`.venv`/`venv` y `__pycache__` de Python, `build/` de Gradle, `.next`, `dist/`, `vendor/` de Composer y de Go), y las cachés de npm y pnpm. Cada tipo solo cuenta con una señal fiable (p. ej. `pyvenv.cfg`, `CACHEDIR.TAG`, `vendor/modules.txt`, `dist` ignorada en `.gitignore`); la columna «Ruta» muestra la carpeta que se borra. En el código la vista sigue llamándose `Node` (clave `view-node`).

**Layout:**
```
┌─ Tarjetas ─────────────────────────────────────────────────────────┐
│ [Caché npm 1.4 GiB  Limpiar]  [Store pnpm 3.8 GiB  Prune]          │
│ [Globales npm: 12 paquetes]   [Globales pnpm: 5 paquetes]          │
├─ Proyectos con node_modules ─────── Buscar en: ~/ [Cambiar] [Buscar]┤
│ Filtro rápido: [Todos] [> 30 días] [> 90 días] [> 1 año]           │
│ ☐ mi-api        ~/dev/mi-api        620 MiB  npm   hace 4 meses    │
│ ☐ landing       ~/dev/landing       410 MiB  pnpm  hace 1 año      │
│ ...                                                                │
│ Seleccionados: 3 · 1.6 GiB                [Borrar node_modules…]   │
├─ [Globales] (pestaña) ─────────────────────────────────────────────┤
│ Tabla: nombre · versión · gestor · tamaño                          │
└────────────────────────────────────────────────────────────────────┘
```

- Proyectos de pnpm: mostrar el tamaño de `node_modules` con la nota "La mayor parte está enlazada al store de pnpm; borrar aquí libera poco espacio". El tamaño real que se libera DEBE calcularse sin contar hard links al store.
- Las tarjetas de npm y pnpm solo aparecen si la herramienta está instalada; sin ninguna, no hay tarjetas y la búsqueda de proyectos sigue funcionando.
- La insignia «No disponible» de la barra lateral solo aparece si no hay node, npm ni pnpm **y** una búsqueda terminó sin encontrar proyectos.
- La búsqueda es cancelable y muestra resultados a medida que los encuentra.

### 4.7 Ajustes

- **General:** idioma (Español / English), tema (Sistema / Claro / Oscuro), carpeta de inicio del escaneo.
- **Escaneo:** carpetas excluidas (lista editable), cruzar sistemas de archivos (sí/no), seguir enlaces simbólicos (no, deshabilitado por defecto), mostrar archivos ocultos.
- **Borrado:** modo por defecto (Papelera / Permanente), modo simulación (sí/no), pedir confirmación siempre (bloqueado en sí).
- **Avanzado:** ruta del socket de Docker, rutas de npm y pnpm, abrir carpeta de logs.
- Se guardan en el directorio de configuración del usuario (`settings.json`).

### 4.8 Duplicados

**Propósito:** encontrar archivos repetidos en el último escaneo y dejar una sola copia.

- Compara los archivos de 1 MiB o más: primero por tamaño, luego el hash de los primeros 64 KiB y por último el del archivo entero (SHA-256). Los hard links no son duplicados y un archivo que cambia durante el cálculo se descarta.
- Estados: sin escaneo (enlace a Explorar), sin buscar («Buscar duplicados»), buscando (progreso «Comparando archivos: N de M», cancelable con `Esc`), sin resultados y con datos.
- Con datos: grupos con «N copias de tamaño · libera X» y sus archivos (casilla, nombre, carpeta, fecha). **Nunca se pueden marcar todas las copias de un grupo**: la casilla de la última se deshabilita. «Marcar copias» marca todas menos la más antigua de cada grupo.
- Pie: seleccionados y lo que se liberará; «Borrar marcados…» abre el diálogo de §6.1.
- Si el árbol cambia después de buscar, un aviso pide buscar de nuevo; lo borrado desde esta vista se quita de los grupos.

---

## 5. Componentes reutilizables

Implementar en `crates/app/src/ui_kit/` envolviendo gpui-component cuando exista equivalente.

| Componente | Descripción | Base |
|---|---|---|
| `SizeLabel` | Muestra bytes en IEC (`1.4 GiB`); tooltip con bytes exactos | propio (`RenderOnce`) |
| `UsageBar` | Barra horizontal de % con color por umbral o por categoría | propio |
| `StackedBar` | Barra apilada por categorías + leyenda | propio |
| `Treemap` | Ver PLANIFICACION §3.5 | propio (`canvas`) |
| `StatCard` | Título, valor grande, subtítulo y acción opcional | propio |
| `RiskBadge` | Bajo / Medio / Alto con color | gpui-component `Badge`/`Tag` |
| `AdminBadge` | Icono de escudo + tooltip "Requiere permisos de administrador" | propio |
| `DataTable` | Tabla virtualizada, ordenable, con selección múltiple | gpui-component `Table` |
| `TreeList` | Árbol virtualizado con columnas | gpui-component `List`/`Tree` |
| `EmptyState` | Icono, título, texto y acción | propio |
| `UnavailableState` | Variante de `EmptyState` para herramientas ausentes | propio |
| `ConfirmDeleteDialog` | Ver §6.1 | gpui-component `Dialog`/`Modal` |
| `ProgressFooter` | Tarea, progreso, contadores y cancelar (barra de estado) | gpui-component `Progress` |
| `Toast` | Notificaciones de éxito y error | gpui-component `Notification` |

---

## 6. Flujos críticos

### 6.1 Confirmación de borrado (todas las vistas)

```
Usuario selecciona elementos → pulsa "Borrar / Limpiar"
    → core::preview() calcula el CleanPlan
    → ConfirmDeleteDialog:
         · Título: "¿Mover 14 elementos a la papelera?"
         · Lista desplazable de rutas (máx. 200 visibles + "y N más")
         · Total que se liberará
         · Casilla "Borrar permanentemente (no se puede deshacer)"  [desmarcada]
         · Si riesgo alto: campo de texto que exige escribir BORRAR
         · Botones: [Cancelar] (foco por defecto)  [Mover a papelera] (rojo)
    → execute() en segundo plano, progreso en la barra de estado
    → Toast con resultado + enlace "Ver detalles"
    → Se actualizan los tamaños de la vista sin reescanear todo
```

Reglas:
- `Esc` cierra el diálogo; `Enter` **no** confirma (evita borrados accidentales).
- Si el plan incluye rutas protegidas, se excluyen y se muestran tachadas con su motivo.

### 6.2 Primer arranque

1. Pantalla de bienvenida corta: qué hace la app y su compromiso de no borrar nada sin preguntar.
2. Botón "Escanear mi carpeta personal" (por defecto) o "Elegir carpeta / unidad".
3. En paralelo y sin bloquear: detectar Docker, npm y pnpm, y calcular la limpieza rápida.
4. Al terminar el escaneo, abrir Resumen.

### 6.3 Elevación de permisos

- Solo se pide cuando el usuario confirma una acción que la necesita.
- Linux: `pkexec` sobre un binario auxiliar `midiskscope-helper` con un conjunto cerrado de operaciones.
- Windows: relanzar el auxiliar con UAC (`runas`).
- Si se rechaza, la regla se marca como "Saltada: permiso denegado" y el resto sigue.

---

## 7. Interacción y atajos

| Atajo | Acción | Contexto |
|---|---|---|
| `Ctrl+1` … `Ctrl+7` | Ir a Resumen, Explorar, Limpieza, Apps, Docker, Proyectos, Duplicados | Global |
| `Ctrl+,` | Ajustes | Global |
| `Ctrl+B` | Plegar barra lateral | Global |
| `Ctrl+R` / `F5` | Reescanear o recargar la vista actual | Global |
| `Esc` | Cancelar tarea en curso / cerrar diálogo | Global |
| `Ctrl+F` | Buscar en la vista | Vistas con tabla/árbol |
| `↑ ↓ ← →` | Navegar árbol y treemap | Explorar |
| `Enter` / `Backspace` | Entrar / subir nivel | Explorar |
| `Espacio` | Marcar o desmarcar la fila | Tablas con selección |
| `Ctrl+A` | Seleccionar todo lo visible | Tablas con selección |
| `Supr` | Abrir diálogo de mover a papelera | Explorar, Proyectos, Docker, Duplicados |
| `Ctrl+C` | Copiar ruta del elemento seleccionado | Explorar, Proyectos |

Definir los atajos con `actions!` y key bindings de GPUI, agrupados por contexto (`key_context`).

---

## 8. Estilo visual

- **Tema:** basado en el sistema de temas de gpui-component; claro y oscuro con los mismos tokens.
- **Tipografía:** fuente de UI del sistema (o Inter empaquetada); tamaños 12 / 13 (base) / 15 / 20 / 28 px. Números de tamaño con cifras tabulares, alineados a la derecha.
- **Espaciado:** escala de 4 px (4, 8, 12, 16, 24, 32).
- **Bordes:** radio 6 px en tarjetas y 4 px en controles.
- **Iconos:** Lucide (los incluye gpui-component). Un icono por vista en la barra lateral.
- **Contraste:** texto mínimo 4.5:1 (WCAG AA). El color nunca es la única señal: el riesgo lleva texto, y las categorías llevan leyenda.
- **Animación:** solo transiciones cortas (≤ 150 ms) en hover y en la apertura de diálogos. Nada animado durante escaneos aparte del progreso.

---

## 9. Textos e internacionalización

- Idioma por defecto: el del sistema; si no es español ni inglés, español.
- Todas las cadenas en archivos de recursos (`locales/es.ftl`, `locales/en.ftl`, con `fluent` o similar). Nada de texto fijo en las vistas.
- Tamaños en unidades IEC con separador decimal según el idioma (`1,4 GiB` en es, `1.4 GiB` en en).
- Fechas relativas ("hace 3 meses") con la fecha exacta en el tooltip.
- Tono: directo y tranquilo. Ejemplos:
  - ✅ "Se liberaron 3,2 GiB. 4 archivos estaban en uso y se saltaron."
  - ❌ "¡Éxito! ¡Tu PC ahora es más rápido!"

---

## 10. Rendimiento percibido

| Métrica | Objetivo |
|---|---|
| Arranque hasta ventana visible | < 500 ms |
| Respuesta a un clic | < 50 ms |
| Frecuencia de repintado durante escaneo | ≤ 4 veces por segundo |
| Navegación del treemap | 60 fps con 2.000 rectángulos |
| Memoria con 1 millón de nodos escaneados | < 300 MiB |

---

## 11. Fuera de alcance (MVP)

- Desinstalar aplicaciones directamente.
- Limpiar el registro de Windows.
- Monitorización en tiempo real o servicio en segundo plano.
- Sincronización en la nube o telemetría.

---

## 12. Checklist de aceptación de diseño

- [ ] Las 7 vistas existen y cada una implementa sus estados Vacío / Cargando / Con datos / Error (/ No disponible).
- [ ] Árbol y treemap sincronizados en Explorar.
- [ ] Todo borrado pasa por `ConfirmDeleteDialog` y `Enter` no lo confirma.
- [ ] Docker y Node degradan con elegancia si la herramienta falta.
- [ ] Todos los atajos de §7 funcionan.
- [ ] Tema claro y oscuro sin colores fijos en el código de vistas.
- [ ] Textos en español e inglés desde archivos de recursos.
- [ ] Navegación completa con teclado verificada.
