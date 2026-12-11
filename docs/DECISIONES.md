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
