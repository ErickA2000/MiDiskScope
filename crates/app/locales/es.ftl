view-summary = Resumen
view-explore = Explorar
view-clean = Limpieza
view-apps = Aplicaciones
view-docker = Docker
view-node = Node
view-settings = Ajustes

view-clean-empty = Aquí podrás revisar y limpiar temporales y cachés. Nada se borra sin tu confirmación.
view-apps-empty = Aquí verás cuánto ocupa cada aplicación instalada.
view-docker-empty = Aquí verás el espacio de imágenes, contenedores, volúmenes y caché de build.
view-node-empty = Aquí verás las carpetas node_modules y las cachés de npm y pnpm.
view-pending = Esta vista aún no está disponible

sidebar-label = Vistas
sidebar-collapse = Plegar
sidebar-expand = Desplegar

settings-general = General
settings-theme = Tema
theme-system = Sistema
theme-light = Claro
theme-dark = Oscuro

status-idle = Sin tareas en curso
status-freed = Liberado en esta sesión:

action-cancel = Cancelar
action-close = Cerrar
action-retry = Reintentar
action-rescan = Reescanear
action-see = Ver
action-scan = Escanear
action-scan-home = Escanear mi carpeta personal
action-choose-folder = Elegir carpeta…
action-scan-other = Escanear otra…
action-reveal = Abrir en el gestor
action-copy-path = Copiar ruta
action-trash = Mover a papelera…
action-see-explore = Ver en Explorar
action-up = Subir un nivel

size-bytes = { $n } bytes
date-now = hace un momento
date-minutes = hace { $n } min
date-hours = { $n ->
    [one] hace 1 hora
   *[other] hace { $n } horas
}
date-days = { $n ->
    [one] ayer
   *[other] hace { $n } días
}
date-weeks = hace { $n } semanas
date-months = { $n ->
    [one] hace 1 mes
   *[other] hace { $n } meses
}
date-years = { $n ->
    [one] hace 1 año
   *[other] hace { $n } años
}

cat-video = Video
cat-image = Imagen
cat-audio = Audio
cat-document = Documento
cat-code = Código
cat-archive = Comprimido
cat-binary = Ejecutable
cat-cache = Caché / temporal
cat-system = Sistema
cat-other = Otro

scan-running = Escaneando { $path }
scan-counters = { $files } archivos · { $dirs } carpetas · { $size } · { $time }
scan-issues = { $n } sin permiso
scan-failed = No se pudo leer { $path }
scan-summary = { $path } · { $size } en { $files } archivos
scan-summary-full = { $size } · { $files } archivos · { $dirs } carpetas
scan-last = Último escaneo: { $date }
scan-cancelled = Escaneo cancelado: los datos son parciales
scan-picker-failed = No se pudo abrir el selector de carpetas: { $error }
scan-home-hint = Se escaneará { $path }

empty-title = Aún no has escaneado nada
empty-summary = Escanea tu carpeta personal para ver qué ocupa más espacio. Las unidades siguen visibles arriba.
empty-explore = Elige qué quieres recorrer: tu carpeta personal, otra carpeta o una unidad.

issues-title = Elementos que no se pudieron leer
issues-more = Se muestran los primeros { $n }.

drives-title = Unidades
drives-loading = Leyendo unidades…
drives-none = No se encontró ninguna unidad.
drive-used = { $used } usados de { $total }

summary-categories = Por categoría
summary-reclaimable = Recuperable
summary-reclaim-system = Temporales y cachés del sistema
summary-reclaim-docker = Docker
summary-reclaim-node = node_modules y cachés de npm / pnpm
summary-reclaim-hint = Aún sin calcular
summary-largest = 20 archivos más grandes
summary-no-files = No hay archivos en esta carpeta.

col-name = Nombre
col-path = Ruta
col-size = Tamaño
col-disk = En disco
col-parent = % del padre
col-files = Archivos
col-modified = Modificado
col-category = Categoría

explore-search = Buscar en el árbol
explore-no-matches = Nada coincide con la búsqueda.
explore-hint = Clic: seleccionar · Doble clic o Intro: entrar · Retroceso: subir
explore-tree = Árbol
explore-treemap = Mapa de tamaños
explore-detail = Detalle
explore-empty-folder = Esta carpeta está vacía o no ocupa espacio.
explore-others = Otros ({ $n })
explore-share = { $parent } de { $name } · { $total } del total
explore-protected = Ruta protegida del sistema
explore-busy = Disponible cuando termine la tarea en curso
explore-root = Es la carpeta escaneada
tab-types = Por tipo
tab-extensions = Por extensión
tab-largest = Más grandes
tab-old = Viejos
tab-waiting = Disponible al terminar el escaneo.
tab-none = No hay nada que mostrar.
extension-files = { $n } archivos

confirm-trash-title = { $n ->
    [one] ¿Mover 1 elemento a la papelera?
   *[other] ¿Mover { $n } elementos a la papelera?
}
confirm-trash-text = Podrás recuperarlo desde la papelera del sistema mientras no la vacíes.
confirm-delete-title = { $n ->
    [one] ¿Borrar 1 elemento para siempre?
   *[other] ¿Borrar { $n } elementos para siempre?
}
confirm-delete-text = No se podrá recuperar.
confirm-total-trash = Se liberará al vaciar la papelera
confirm-total-delete = Total que se liberará
confirm-permanent = Borrar permanentemente (no se puede deshacer)
confirm-keys = Esc cierra · Intro no confirma
confirm-do-trash = Mover a papelera
confirm-do-delete = Borrar permanentemente
confirm-excluded = Ruta protegida del sistema · excluida
confirm-more = y { $n } más

delete-running-trash = { $n ->
    [one] Moviendo 1 elemento a la papelera
   *[other] Moviendo { $n } elementos a la papelera
}
delete-running = { $n ->
    [one] Borrando 1 elemento
   *[other] Borrando { $n } elementos
}
delete-done-trash = { $size } en la papelera. El espacio se libera al vaciarla.
delete-done = Se liberaron { $size }.
delete-failed = No se pudo borrar { $path }: { $error }
delete-failed-protected = es una ruta protegida del sistema
delete-failed-cancelled = se canceló
