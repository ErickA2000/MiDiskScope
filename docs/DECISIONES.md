# DECISIONES.md

Registro de decisiones no cubiertas por `PLANIFICACION.md` ni `DISENO.md`.

| Fecha | Decisión | Motivo |
|---|---|---|
| 2026-12-10 | Los crates se llaman `midiskscope-<nombre>` (el binario es `midiskscope`, en `crates/app`). Nombre definitivo de la aplicación: MiDiskScope. | Evita colisión de `core` con la librería estándar y deja claro el origen. |
| 2026-12-10 | Dependencias internas centralizadas en `[workspace.dependencies]`. | Un solo sitio donde mantener la regla de dependencias. |
| 2026-12-10 | Toolchain `stable` con `rustfmt` y `clippy` vía `rust-toolchain.toml`. | Requisito de la planificación: Rust estable. |
| 2026-12-10 | Vía de componentes: `gpui-kit` (vía 1 de §3.2). | Fija una versión de GPUI compatible y evita duplicados. Detalles en `NOTAS_GPUI.md`. |
| 2026-12-10 | Temas Noche (oscuro) y Lavanda (claro) del artefacto de diseño, en `crates/app/themes/midiskscope.json`. | Usa el sistema de temas de gpui-component: un único sitio para los colores. |
| 2026-12-10 | El tema elegido no se guarda todavía: cada arranque sigue al sistema. | `settings.json` llega con Ajustes en la Fase 6. |
| 2026-12-10 | Las vistas vacías dicen que aún no están disponibles y no muestran botones del diseño sin función. | No ofrecer acciones que no hacen nada. |
| 2026-12-10 | La insignia "No disponible" de Docker y Node se pospone a las fases 3 y 4. | Requiere la detección de esas herramientas. |
| 2026-12-10 | Textos con Fluent desde la Fase 0 (`crates/app/locales/`); idioma según el sistema. | DISENO §9 prohíbe texto fijo en las vistas; migrarlo después cuesta más. |
| 2026-12-10 | Fuente de interfaz del sistema, sin empaquetar Inter ni JetBrains Mono. | DISENO §8 permite ambas; es lo más simple. |
| 2026-12-10 | El tamaño principal es el lógico; "En disco" es el asignado e incluye los bloques de las carpetas. | Es el que coincide con `du -s`; con archivos dispersos (discos virtuales) ambos difieren mucho. |
| 2026-12-10 | El árbol guarda los nombres en un único bloque de bytes, no uno por nodo. | Con millones de archivos, menos memoria y sin fragmentación al reescanear. Requiere un `unsafe` acotado en `tree.rs`. |
| 2026-12-10 | Mover a la papelera no suma en "Liberado en esta sesión"; solo lo hace el borrado permanente. | El espacio no se libera hasta vaciar la papelera. |
| 2026-12-10 | No se puede borrar mientras se escanea, ni escanear mientras se borra. | Evita que el árbol cambie por dos motivos a la vez. |
| 2026-12-10 | Los puntos de montaje y las carpetas personales enteras son rutas protegidas. | Un borrado accidental ahí afectaría a otra unidad o a todo un usuario. |
| 2026-12-10 | En el diálogo de borrado, Intro no confirma y el foco empieza en Cancelar. | Una pulsación repetida no debe borrar nada. |
| 2026-12-10 | En el treemap, un clic selecciona y doble clic entra. | El panel de detalle necesita poder seleccionar sin navegar. |
| 2026-12-10 | La búsqueda solo está en Explorar; Ctrl+F desde otra vista lleva allí. | Es donde está el árbol. |
| 2026-12-10 | "Recuperable" en Resumen muestra "—" y enlaza a sus vistas, sin botón "Ir a limpiar". | Sus datos llegan en las fases 2 a 4. |
| 2026-12-10 | No hay pantalla de Bienvenida: la sustituye el estado vacío de Resumen. | Ofrece las mismas acciones. |
| 2026-12-10 | `.raw` no cuenta como imagen. | Suele ser un disco virtual (Docker Desktop). |
| 2026-12-10 | El registro se escribe en `midiskscope.log`, en la carpeta de datos del usuario. | Deja constancia de cada borrado. |
| 2026-12-10 | El benchmark con criterion se pospone. | `crates/scanner/examples/escanear.rs` basta para medir por ahora. |
| 2026-12-11 | La limpieza también usa la papelera por defecto; vaciar la papelera y las reglas de administrador solo se ejecutan si se marca "Borrar permanentemente". | PLANIFICACION §7.2 no admite excepciones, y esas reglas no pueden pasar por la papelera. |
| 2026-12-11 | Un elemento se borra entero o nada: si algo dentro es reciente, está abierto o es un socket, se salta. | Borrar solo los archivos viejos de una carpeta en uso puede romper el programa que la usa. |
| 2026-12-11 | En Linux "en uso" se detecta leyendo `/proc`; en Windows, por el error al borrar. | En Linux borrar un archivo abierto no falla. |
| 2026-12-11 | La antigüedad cuenta también la fecha en que apareció el archivo (ctime o creación). | Al extraer o copiar se conservan fechas antiguas. |
| 2026-12-11 | No se usa `$XDG_CACHE_HOME` ni un `%TEMP%` que no se llame Temp o Tmp. | Un valor equivocado convertiría en "caché" cualquier carpeta. |
| 2026-12-11 | `/var/tmp`, `/var/crash`, `/var/lib/systemd/coredump` y, en Windows, `Temp`, `SoftwareDistribution\Download` y `Minidump` dejan de proteger su contenido, no la propia carpeta. | Son las únicas carpetas del sistema que limpian las reglas. |
| 2026-12-11 | `midiskscope-helper` solo recibe nombres de operaciones y responde con un código de salida (un bit por fallo); lo liberado se mide después. | Con UAC no se puede leer su salida, y así nunca recibe rutas. |
| 2026-12-11 | Regla extra "Caché de aplicaciones" (`~/.cache` sin cambios en 30 días), de riesgo medio y sin marcar. | La pide PLANIFICACION §4.3 pero no está en el diseño. |
| 2026-12-11 | Las reglas sin carpetas en el equipo no se muestran, y las cachés de miniaturas de Windows no tienen regla. | Las primeras no aplican; las segundas las bloquea el Explorador. |
| 2026-12-14 | Imágenes y contenedores se leen con sus endpoints de listado; volúmenes, caché de build y totales, con `/system/df`. | Los listados son iguales en todas las versiones de la API; `df` es lo único que da el tamaño de volúmenes y caché, y sus totales coinciden con `docker system df`. |
| 2026-12-14 | Con daemons cuya API es anterior a la 1.52 (formato antiguo de `/system/df`, que bollard 0.22 no lee), volúmenes, caché y totales salen de `docker system df [-v] --format json`. Si la CLI tampoco responde, los totales se estiman. | Es el respaldo por CLI de PLANIFICACION §4.3; Podman también responde así. |
| 2026-12-14 | Cada llamada a Docker crea su propio runtime de tokio de un hilo y se ejecuta en `background_spawn`. | PLANIFICACION §4.1: tokio aislado dentro de `docker`, sin mezclarlo con el ejecutor de GPUI. |
| 2026-12-14 | Docker nunca se borra forzando (`force=false`): el propio daemon se niega con contenedores activos e imágenes o volúmenes en uso. | Es la comprobación en `execute()` equivalente a `ProtectedPaths` (PLANIFICACION §7.3), aunque el estado cambie tras confirmar. |
| 2026-12-14 | La limpieza rápida de imágenes, contenedores y volúmenes borra uno a uno lo que se mostró en el diálogo, en vez de llamar a `prune`. La caché de build sí usa `builder prune --all`. | Solo se borra lo confirmado (§7.1). La caché no se puede borrar por elementos de forma fiable y se regenera. |
| 2026-12-14 | Una imagen etiquetada se borra quitando sus etiquetas, y solo las que siguen apuntando a ella. | Borrar por ID exige forzar si tiene varias etiquetas; y un `pull` posterior puede mover la etiqueta a otra imagen. |
| 2026-12-14 | «En uso» para imágenes significa usada por cualquier contenedor, aunque esté parado; los volúmenes cuyo uso no se conoce también se consideran en uso. | Docker no deja borrar esas imágenes sin forzar; ante la duda, no se ofrece borrar. |
| 2026-12-14 | El espacio liberado de una imagen es su tamaño menos la parte compartida, y suma en «Liberado en esta sesión». | Lo compartido sigue ocupado por otras imágenes; en Docker no hay papelera, el borrado siempre es definitivo. |
| 2026-12-14 | El diálogo de Docker no tiene casilla de borrado permanente: dice que no hay papelera. Con volúmenes pide escribir BORRAR. | DISENO §4.5 y §6.1; ofrecer una papelera que no existe confundiría. |
| 2026-12-14 | Al arrancar solo se comprueba si Docker responde (para la insignia «No disponible»); los datos se leen al abrir la vista o con Ctrl+R. | DISENO §6.2 pide detectar Docker sin bloquear; leer todo con `size=true` puede tardar. |
| 2026-12-14 | La caché de build se muestra pero no se marca por elementos: se limpia con «Limpieza rápida → Caché de build». | Ver la decisión sobre `builder prune`. |
| 2026-12-14 | La vista Docker sigue el artefacto de diseño (`Docker`, `ConfirmarAlto` y `Estados`): eliminar va en el pie de la tabla con la selección, «Limpieza rápida» es el botón principal y su menú describe cada opción. | El artefacto es la referencia visual; DISENO.md no fija esa disposición. |
| 2026-12-14 | Diferencias con el artefacto: el diálogo no muestra «último uso» de los volúmenes y la etiqueta de riesgo es la compartida («Alto»). | Docker no informa cuándo se usó un volumen por última vez; la etiqueta de riesgo es la misma que en Limpieza. |
| 2026-12-14 | La vista Node sigue el artefacto de diseño (`Node` y `Estados`): cuatro tarjetas, pestañas «Proyectos con node_modules» y «Globales», chips de antigüedad y borrado en el pie de la tabla. | El artefacto es la referencia visual. |
| 2026-12-14 | Los `node_modules` se borran con el diálogo y el borrado de Explorar (papelera por defecto, casilla de permanente). | Son carpetas normales: deben pasar por `midiskscope-cleaner` y `ProtectedPaths` como cualquier otra. |
| 2026-12-14 | El tamaño de un `node_modules` cuenta cada archivo una vez; «libera» solo cuenta los archivos con todos sus enlaces duros dentro de la carpeta. | Criterio de aceptación de la Fase 4: el store de pnpm no se duplica en los proyectos que lo enlazan. |
| 2026-12-14 | La búsqueda no entra en carpetas ocultas ni enlaces simbólicos y excluye las carpetas de paquetes globales (`npm root -g`, `pnpm root -g`). | Las ocultas son cachés y herramientas (`~/.cache`, `~/.nvm`…); borrar la carpeta global desinstalaría esos paquetes. |
| 2026-12-14 | Los paquetes globales solo se muestran; no se desinstalan desde la app. | La fase no pide desinstalarlos; hacerlo con `npm rm -g` queda para más adelante. |
| 2026-12-14 | La búsqueda empieza al abrir la vista Node por primera vez, en la carpeta personal; «Cambiar» elige otra con el selector del sistema. | DISENO §4.6: la búsqueda es cancelable y muestra resultados a medida que llegan. |
| 2026-12-14 | «Recuperable» de Node en Resumen = caché de npm + lo que liberan los `node_modules` encontrados. El store de pnpm no cuenta. | `pnpm store prune` solo borra lo que nadie usa, que no se puede saber sin ejecutarlo. |
| 2026-12-14 | La insignia «No disponible» de Node aparece si no hay node, npm ni pnpm, y en la barra lateral ocupa el sitio del atajo. | Así lo muestra el artefacto (`Sidebar`); antes tapaba el nombre de la vista. |
| 2026-12-14 | La vista Aplicaciones sigue el artefacto de diseño (`Apps`): búsqueda con Ctrl+F y «Recargar» en el encabezado, chips de origen con su número y, en Linux, «Ver comando» abre un popover con el comando y «Copiar». | El artefacto es la referencia visual. |
| 2026-12-14 | En Linux se listan todos los paquetes del gestor (también bibliotecas), no solo las aplicaciones con entrada de escritorio. | Es lo que ocupa disco y lo que el gestor deja desinstalar; el orden por tamaño ya pone delante lo relevante. |
| 2026-12-14 | pacman se lee de su base de datos (`/var/lib/pacman/local/*/desc`) en vez de `pacman -Qi`; dpkg y rpm, con un formato fijo de `dpkg-query`/`rpm --queryformat`; flatpak y snap, con su CLI en idioma `C`. | `pacman -Qi` escribe fechas y tamaños según el idioma; los formatos fijos no dependen de él. |
| 2026-12-14 | Fecha de instalación: en dpkg, la del archivo `/var/lib/dpkg/info/<paquete>.list`; en flatpak, la de su carpeta; en snap y AppImage, la del archivo. | Estos gestores no guardan la fecha de instalación. |
| 2026-12-14 | El tamaño de un snap es el de su archivo `.snap`; el de flatpak, el que da `flatpak list` (sin los runtimes compartidos). | Es lo que se libera al desinstalar solo esa aplicación. |
| 2026-12-14 | En Windows se omiten las entradas con `SystemComponent=1`, `ParentKeyName` o `ReleaseType` de actualización, y las que se repiten entre las vistas de 32 y 64 bits. | Son componentes y parches que el Panel de control tampoco lista como aplicaciones. |
| 2026-12-14 | El desinstalador de Windows se lanza con `cmd /C` y la línea del registro tal cual; si falla, se avisa con una notificación. Sin `UninstallString` no hay botón. | El propio desinstalador pide confirmación; no se muestran botones sin función. |
| 2026-12-14 | Las aplicaciones se leen al abrir la vista por primera vez y con «Recargar» o Ctrl+R; la lectura se puede cancelar desde la barra de estado. | Leer todos los paquetes puede tardar unos segundos. |
| 2026-12-14 | La fecha de instalación se muestra como día (`14/03/2026`) con la hora en el tooltip. | El artefacto muestra «12 mar 2026»; se usa el mismo formato numérico que el resto de la app para no traducir meses. |
