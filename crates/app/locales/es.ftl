view-summary = Resumen
view-explore = Explorar
view-clean = Limpieza
view-apps = Aplicaciones
view-docker = Docker
view-node = Proyectos
view-duplicates = Duplicados
duplicates-subtitle = { $n ->
    [one] 1 grupo
   *[other] { $n } grupos
} · { $size } recuperables
duplicates-find = Buscar duplicados
duplicates-grouping = Agrupando los archivos por tamaño…
duplicates-progress = Comparando archivos: { $done } de { $total }
duplicates-no-scan-title = Aún no has escaneado nada
duplicates-no-scan = Los duplicados se buscan en el último escaneo. Escanea una carpeta o una unidad en Explorar.
duplicates-start-title = Busca archivos repetidos
duplicates-start = Se comparan los archivos de { $size } o más del último escaneo: primero por tamaño y luego por contenido. No se borra nada sin tu confirmación.
duplicates-none-title = No hay duplicados
duplicates-none = Ningún archivo de { $size } o más está repetido en este escaneo.
duplicates-outdated = El escaneo cambió desde la búsqueda: busca de nuevo para ver los grupos al día.
duplicates-group = { $n } copias de { $size }
duplicates-group-frees = libera { $size }
duplicates-select = Marcar { $name }
duplicates-select-copies = Marcar copias
duplicates-clear-selection = Desmarcar
duplicates-delete = Borrar marcados…
view-settings = Ajustes

view-docker-empty = Aquí verás el espacio de imágenes, contenedores, volúmenes y caché de build.

sidebar-label = Vistas
sidebar-collapse = Plegar
sidebar-expand = Desplegar

settings-general = General
settings-theme = Tema
theme-system = Sistema
theme-light = Claro
theme-dark = Oscuro
settings-language = Idioma
language-system = Sistema
language-es = Español
language-en = English
settings-scan = Escaneo
settings-excluded = Carpetas excluidas
settings-excluded-desc = El escaneo no entra en estas carpetas.
settings-excluded-none = Ninguna carpeta excluida.
settings-excluded-add = Añadir carpeta…
settings-excluded-remove = Quitar de la lista
settings-cross-fs = Cruzar sistemas de archivos
settings-cross-fs-desc = Entrar en otras unidades montadas dentro de la carpeta escaneada.
settings-fast-ntfs = Escaneo rápido de NTFS
settings-fast-ntfs-desc = Al escanear una unidad entera, lee su tabla de archivos (MFT) de una vez. Solo funciona abriendo MiDiskScope como administrador; si no, se hace el escaneo normal.
settings-scan-next = Los cambios se aplican en el próximo escaneo.
settings-start-folder = Carpeta de inicio
settings-start-folder-home = Tu carpeta personal
settings-start-folder-change = Cambiar…
settings-start-folder-reset = Usar la carpeta personal
settings-delete = Borrado
settings-delete-mode = Modo por defecto
settings-delete-mode-desc = Con qué opción empiezan los diálogos de borrado. Se puede cambiar en cada uno.
settings-delete-trash = Papelera
settings-delete-permanent = Permanente
settings-history-title = Historial
evolution-title = Evolución
evolution-count = { $n } escaneos desde el { $date }
settings-history = Guardar el último escaneo
settings-history-desc = Se guarda comprimido para compararlo con el siguiente escaneo de la misma carpeta. Al desactivarlo se borra.
settings-advanced = Avanzado
settings-hidden = Mostrar archivos ocultos
settings-hidden-desc = Si se apaga, el escaneo salta los archivos y carpetas cuyo nombre empieza por un punto (en Windows, también los marcados como ocultos) y Explorar no los muestra.
settings-docker-host = Dirección de Docker
settings-docker-host-desc = Socket o dirección del daemon. Vacía, la misma que la CLI de docker. Se guarda al pulsar Intro o al salir del campo.
settings-docker-host-placeholder = Como la CLI de docker
settings-npm-path = Ruta de npm
settings-pnpm-path = Ruta de pnpm
settings-tool-from-path = Se busca en el PATH.
settings-tool-missing = No existe { $path }: se toma como no instalado.
settings-tool-choose = Elegir…
settings-tool-reset = Buscar en el PATH
settings-logs = Carpeta de registros
settings-logs-open = Abrir

status-idle = Sin tareas en curso
status-freed = Liberado en esta sesión:

action-cancel = Cancelar
action-close = Cerrar
action-retry = Reintentar
action-rescan = Reescanear
action-see = Ver
action-scan = Escanear
action-scan-home = Escanear mi carpeta personal
action-scan-start = Escanear «{ $name }»
action-choose-folder = Elegir carpeta…
action-scan-other = Escanear otra…
action-rescan-folder = Reescanear carpeta
action-export = Exportar
export-json = JSON
export-csv = CSV
export-done = Informe guardado en { $path }
export-failed = No se pudo guardar el informe: { $error }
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
scan-folder-running = Reescaneando { $path }
scan-counters = { $files } archivos · { $dirs } carpetas · { $size } · { $time }
scan-issues = { $n } sin permiso
scan-failed = No se pudo leer { $path }
scan-summary = { $path } · { $size } en { $files } archivos
scan-summary-full = { $size } · { $files } archivos · { $dirs } carpetas
scan-last = Último escaneo: { $date }
scan-fast-permission = Escaneo normal: abre MiDiskScope como administrador para el escaneo rápido
scan-fast-not-drive = Escaneo normal: el escaneo rápido solo sirve para una unidad entera
scan-fast-unsupported = Escaneo normal: no se pudo leer la MFT de la unidad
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
summary-reclaim-node = node_modules, carpetas de compilación (Rust, Python, Gradle…) y cachés de npm / pnpm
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
explore-rescan-blocked = Disponible cuando haya un escaneo terminado y no haya otra tarea en curso
explore-busy = Disponible cuando termine la tarea en curso
explore-root = Es la carpeta escaneada
tab-types = Por tipo
tab-extensions = Por extensión
tab-largest = Más grandes
tab-old = Viejos
tab-waiting = Disponible al terminar el escaneo.
tab-none = No hay nada que mostrar.
tab-filter = Filtrar
filter-all = todas
filter-any = cualquiera
filter-category = Categoría: { $value }
filter-extension = Extensión: { $value }
filter-age = Sin tocar: { $value }
filter-size = Tamaño: { $value }
filter-days = > { $n } días
filter-years = { $n ->
    [one] > 1 año
   *[other] > { $n } años
}
filter-clear = Quitar filtros
filter-summary = { $n } archivos · { $size }
filter-none = Ningún archivo cumple el filtro.
filter-working = Filtrando…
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

action-analyze = Analizar
action-clean = Limpiar seleccionado

clean-summary = { $n ->
    [one] Analizado el { $date } · 1 regla · { $size } detectados
   *[other] Analizado el { $date } · { $n } reglas · { $size } detectados
}
clean-selected = Total seleccionado
clean-analyzing = Buscando temporales y cachés
clean-running = Limpiando
clean-progress = { $done } de { $total } · { $size }
clean-empty-title = Nada que mostrar
clean-empty = Pulsa Analizar para buscar temporales y cachés. Nada se borra sin tu confirmación.
clean-select-all = Seleccionar todas las reglas salvo las de riesgo alto
clean-rule = Regla
clean-risk = Riesgo
clean-needs = Requisitos
clean-expand = Mostrar carpetas
clean-collapse = Ocultar carpetas
clean-admin = Admin
clean-admin-hint = Requiere permisos de administrador
clean-close-app = Cierra { $app } para limpiar
clean-note = Las reglas con Admin piden permisos una sola vez para todo el lote. Las de riesgo alto nunca vienen marcadas.
clean-count = { $n } de { $total } seleccionadas
clean-left = { $n ->
    [one] 1 elemento no se pudo limpiar.
   *[other] { $n } elementos no se pudieron limpiar.
}
clean-done = Limpieza terminada
clean-freed = Liberado
clean-trashed = Movido a la papelera
clean-skipped = Saltados
clean-errors = Errores
clean-badge-skipped = Saltado
clean-badge-error = Error
clean-reason-in-use = { $n ->
    [one] En uso
   *[other] { $n } elementos en uso
}
clean-reason-denied = Permiso denegado
clean-reason-denied-files = { $n ->
    [one] Permiso denegado
   *[other] { $n } elementos sin permiso
}
clean-reason-cancelled = Cancelado
clean-reason-no-helper = Falta midiskscope-helper junto a la aplicación
clean-reason-failed = El sistema no pudo completar la limpieza

risk-low = Bajo
risk-medium = Medio
risk-high = Alto

rule-user-temp = Temporales del usuario
rule-user-temp-desc = Archivos temporales de aplicaciones con más de 24 horas
rule-thumbnails = Caché de miniaturas
rule-thumbnails-desc = Vistas previas de imágenes y vídeos; se regeneran solas
rule-trash = Papelera
rule-trash-desc = Vaciar la papelera de tu usuario; no se puede deshacer
rule-old-logs = Registros antiguos de aplicaciones
rule-old-logs-desc = Logs de más de 30 días en ~/.local/state
rule-app-cache = Caché de aplicaciones
rule-app-cache-desc = Carpetas de caché sin cambios en los últimos 30 días
rule-chrome-cache = Caché de Chrome
rule-chrome-cache-desc = Imágenes y scripts guardados por el navegador
rule-chromium-cache = Caché de Chromium
rule-chromium-cache-desc = Imágenes y scripts guardados por el navegador
rule-brave-cache = Caché de Brave
rule-brave-cache-desc = Imágenes y scripts guardados por el navegador
rule-edge-cache = Caché de Edge
rule-edge-cache-desc = Imágenes y scripts guardados por el navegador
rule-firefox-cache = Caché de Firefox
rule-firefox-cache-desc = Imágenes y scripts guardados por el navegador
rule-cargo-cache = Caché de Cargo (Rust)
rule-cargo-cache-desc = Crates descargados y descomprimidos en ~/.cargo; Cargo los vuelve a descargar al compilar
rule-pip-cache = Caché de pip (Python)
rule-pip-cache-desc = Paquetes descargados por pip; se vuelven a descargar al instalarlos
rule-uv-cache = Caché de uv (Python)
rule-uv-cache-desc = Paquetes descargados por uv. Si los entornos enlazan archivos de la caché, se libera menos
rule-yarn-cache = Caché de Yarn
rule-yarn-cache-desc = Paquetes descargados por Yarn (clásico y Berry); los proyectos no se tocan
rule-go-cache = Caché de Go
rule-go-cache-desc = Compilaciones (go-build) y módulos descargados; Go los vuelve a generar o descargar al compilar
rule-jetbrains-cache = Cachés de JetBrains
rule-jetbrains-cache-desc = Índices y cachés de los IDE de JetBrains; se reconstruyen al abrir cada proyecto. Cierra el IDE antes de limpiar
rule-vscode-cache = Caché de VS Code
rule-vscode-cache-desc = Cachés del editor y de extensiones descargadas; VS Code las vuelve a crear. Ciérralo antes de limpiar
rule-winget-cache = Caché de winget
rule-winget-cache-desc = Instaladores que descargó winget; se vuelven a descargar al instalar o actualizar
rule-scoop-cache = Caché de Scoop
rule-scoop-cache-desc = Instaladores que descargó Scoop; se vuelven a descargar al instalar o actualizar
rule-gradle-cache = Caché de Gradle
rule-gradle-cache-desc = Dependencias y resultados de compilación en ~/.gradle/caches. Cierra Gradle antes de limpiar
rule-maven-repo = Repositorio local de Maven
rule-maven-repo-desc = Dependencias de ~/.m2. Lo instalado con «mvn install» no se puede volver a descargar
rule-flatpak-cache = Caché de aplicaciones Flatpak
rule-flatpak-cache-desc = Carpetas de caché de cada aplicación Flatpak sin cambios en los últimos 30 días
rule-apt-cache = Caché de paquetes (apt)
rule-apt-cache-desc = Instaladores ya descargados en /var/cache/apt/archives
rule-dnf-cache = Caché de paquetes (dnf)
rule-dnf-cache-desc = Paquetes ya descargados
rule-pacman-cache = Caché de paquetes (pacman)
rule-pacman-cache-desc = Paquetes que ya no están instalados; se conservan los actuales
rule-journal = Registros del sistema (journal)
rule-journal-desc = Conserva los últimos 7 días
rule-core-dumps = Volcados de memoria (core dumps)
rule-core-dumps-desc = Útiles para depurar cierres inesperados de programas
rule-crash-dumps = Volcados de errores
rule-crash-dumps-desc = Informes de programas que se cerraron de forma inesperada
rule-windows-temp = Temporales de Windows
rule-windows-temp-desc = Archivos temporales del sistema
rule-windows-update = Descargas de Windows Update
rule-windows-update-desc = Actualizaciones ya descargadas; se vuelven a descargar si hacen falta
rule-system-dumps = Volcados de memoria de Windows
rule-system-dumps-desc = Útiles para depurar pantallazos azules

confirm-word = BORRAR
confirm-type = Escribe { $word } para confirmar
confirm-type-hint = El botón se activa cuando el texto coincide exactamente.
confirm-postponed = { $n ->
    [one] 1 regla solo admite el borrado permanente: no se ejecutará si no marcas la casilla.
   *[other] { $n } reglas solo admiten el borrado permanente: no se ejecutarán si no marcas la casilla.
}

# Docker
nav-unavailable = No disponible
action-reload = Recargar
action-load = Leer Docker
action-copy = Copiar
docker-checking = Comprobando si Docker está disponible…
docker-loading = Leyendo Docker…
docker-subtitle = { $engine } { $version } · { $host } · total { $size }
docker-subtitle-no-version = { $engine } · { $host } · total { $size }
docker-vdisk = Disco virtual · { $size }
docker-vdisk-title = Discos virtuales de Docker y WSL
docker-vdisk-note = Estos archivos crecen al usar Docker o WSL, pero no se reducen solos al borrar imágenes o archivos. Para devolver ese espacio a Windows hay que compactarlos: cierra Docker Desktop y ejecuta el comando en PowerShell como administrador. MiDiskScope no lo ejecuta.
docker-vdisk-docker = Datos de Docker Desktop
docker-vdisk-wsl = Distribución de WSL
docker-vdisk-home = Optimize-VHD necesita Hyper-V. En Windows Home, usa diskpart: select vdisk file="<ruta>", attach vdisk readonly, compact vdisk y detach vdisk.
docker-empty-title = Docker está disponible
docker-not-installed-title = Docker no está instalado en este equipo.
docker-not-installed = Cuando lo instales, esta vista mostrará imágenes, contenedores y volúmenes.
docker-install = Guía de instalación
docker-stopped-title = Docker está instalado pero no está en ejecución.
docker-stopped = Inicia el servicio y vuelve a intentarlo.
docker-denied-title = Tu usuario no tiene acceso al socket de Docker.
docker-denied = Añádete al grupo de Docker y vuelve a iniciar sesión.
docker-error-title = No se pudo leer Docker
docker-images = Imágenes
docker-containers = Contenedores
docker-volumes = Volúmenes
docker-build-cache = Caché de build
docker-images-none = No hay imágenes.
docker-containers-none = No hay contenedores.
docker-volumes-none = No hay volúmenes.
docker-build-cache-none = La caché de build está vacía.
docker-reclaimable = { $size } recuperables
docker-containers-count = { $n } · { $stopped } detenidos
docker-volumes-count = { $n } · { $unused } sin usar
docker-shared-hint = Las capas compartidas entre imágenes se cuentan una sola vez en el total.
docker-quick-clean = Limpieza rápida
docker-quick-dangling = Imágenes huérfanas
docker-quick-dangling-desc = Capas sin etiqueta (<none>)
docker-quick-unused-images = Imágenes sin usar
docker-quick-unused-images-desc = Sin ningún contenedor asociado
docker-quick-stopped = Contenedores detenidos
docker-quick-stopped-desc = { $n ->
    [one] 1 contenedor en estado «exited»
   *[other] { $n } contenedores en estado «exited»
}
docker-quick-build-cache = Caché de build
docker-quick-build-cache-desc = Se regenera en el próximo build
docker-quick-volumes = Volúmenes sin usar…
docker-quick-volumes-desc = Riesgo alto: pueden contener datos
docker-selected = Seleccionados:
docker-hint-images = Las imágenes en uso no se pueden marcar.
docker-hint-containers = Los contenedores en marcha no se pueden marcar.
docker-hint-volumes = Los volúmenes en uso no se pueden marcar.
docker-hint-build-cache = La caché de build se borra desde Limpieza rápida.
docker-delete = Eliminar seleccionados…
docker-delete-images = Eliminar imágenes…
docker-delete-containers = Eliminar contenedores…
docker-delete-volumes = Eliminar volúmenes…
key-delete = Supr
docker-select-all = Seleccionar todo lo que se puede borrar
docker-col-repo-tag = Repositorio:etiqueta
docker-col-id = ID
docker-col-shared = Compartido
docker-col-created-image = Creada
docker-col-created = Creado
docker-col-status = Estado
docker-col-image = Imagen
docker-col-driver = Driver
docker-col-description = Descripción
docker-col-type = Tipo
docker-col-last-used = Último uso
docker-in-use = en uso
docker-in-use-by = en uso · { $name }
docker-unused = sin usar
docker-dangling = huérfana
docker-shared = compartida
docker-unknown = desconocido
docker-state-running = en ejecución
docker-state-paused = en pausa
docker-state-created = creado
docker-state-exited = detenido
docker-state-dead = muerto
docker-used-by = Usada por el contenedor { $name }
docker-running-hint = Está activo: detenlo antes de borrarlo.
docker-volume-used-hint = Lo usa un contenedor, o Docker no sabe si está en uso.
docker-item-container = Contenedor { $name }
docker-item-volume = Volumen { $name }
docker-item-build-cache = Caché de build sin usar
docker-confirm-title = { $n ->
    [one] ¿Eliminar 1 elemento de Docker?
   *[other] ¿Eliminar { $n } elementos de Docker?
}
docker-confirm-title-images = { $n ->
    [one] ¿Eliminar 1 imagen?
   *[other] ¿Eliminar { $n } imágenes?
}
docker-confirm-title-containers = { $n ->
    [one] ¿Eliminar 1 contenedor?
   *[other] ¿Eliminar { $n } contenedores?
}
docker-confirm-title-volumes = { $n ->
    [one] ¿Eliminar 1 volumen sin usar?
   *[other] ¿Eliminar { $n } volúmenes sin usar?
}
docker-confirm-text = Docker no tiene papelera: se eliminan de forma permanente.
docker-confirm-volumes = Los volúmenes pueden guardar bases de datos y archivos de tus contenedores. Se eliminan de forma permanente: no pasan por la papelera.
docker-confirm-total = Total que se liberará
docker-confirm-do = Eliminar
docker-confirm-do-images = Eliminar imágenes
docker-confirm-do-containers = Eliminar contenedores
docker-confirm-do-volumes = Eliminar volúmenes
docker-removing = Borrando en Docker…
docker-done = Se liberaron { $size } en Docker.
docker-cancelled = { $n ->
    [one] Se canceló: 1 elemento no se borró.
   *[other] Se canceló: { $n } elementos no se borraron.
}
docker-failed = No se pudo borrar { $item }: { $error }

# Node
node-title-note = (Node · Rust)
node-selected = Seleccionados:
node-inspecting = Leyendo npm y pnpm…
node-no-tools = npm y pnpm no están en el PATH
node-npm-cache = Caché npm
node-pnpm-store = Store pnpm
node-npm-globals = Globales npm
node-pnpm-globals = Globales pnpm
node-clean-npm = Limpiar
node-prune-pnpm = Prune
node-cache-unknown = No se pudo leer dónde está
node-packages = { $n ->
    [one] 1 paquete
   *[other] { $n } paquetes
}
node-tab-projects = Proyectos (node_modules y compilación)
node-tab-globals = Globales
node-search-in = Buscar en
node-change = Cambiar
node-search = Buscar
node-searching-in = Buscando en
node-found = { $n ->
    [one] 1 encontrado
   *[other] { $n } encontrados
}
node-age-filter = Filtro por antigüedad
node-age-all = Todos
node-age-30 = > 30 días
node-age-90 = > 90 días
node-age-365 = > 1 año
node-pnpm-note = En proyectos de pnpm la mayor parte de node_modules está enlazada al store; borrar aquí libera poco espacio. Mostramos lo que se libera de verdad, sin contar los enlaces duros.
node-searching = Buscando carpetas node_modules y de compilación…
node-none = No hay carpetas node_modules ni de compilación en esta carpeta.
node-none-filtered = Ningún proyecto cumple el filtro de antigüedad.
node-select-all = Seleccionar todos
node-select = Seleccionar { $name }
node-col-project = Proyecto
node-col-path = Ruta
node-col-size = Tamaño
node-col-manager = Gestor
node-col-activity = Última actividad
node-col-name = Nombre
node-col-version = Versión
node-frees = · libera { $size }
node-will-free = se liberarán
node-delete = Borrar carpetas…
node-no-globals = No hay paquetes globales de npm ni pnpm.
node-confirm-npm-title = ¿Limpiar la caché de npm?
node-confirm-npm-text = npm volverá a descargar los paquetes cuando los necesite. Los proyectos no se tocan.
node-confirm-pnpm-title = ¿Hacer prune del store de pnpm?
node-confirm-pnpm-text = Se borran del store los paquetes que ya no usa ningún proyecto. Lo que está enlazado se conserva.
node-confirm-command = Comando
node-confirm-folder = Carpeta
node-confirm-size = Tamaño actual
node-cleaning = Limpiando la caché de { $tool }…
node-searching-status = Buscando proyectos · { $n } encontrados
node-cache-done = Caché de { $tool } limpia: se liberaron { $size }.
node-cache-failed = No se pudo limpiar la caché de { $tool }: { $error }

## Aplicaciones
apps-search = Buscar por nombre
apps-loading = Leyendo las aplicaciones instaladas…
apps-count = { $n ->
    [one] { $n } aplicación
   *[other] { $n } aplicaciones
}
apps-unknown-size = tamaño desconocido en { $n }
apps-all = Todas
apps-filter = Filtrar por origen
apps-none-title = No se encontraron aplicaciones
apps-none = No hay gestores de paquetes conocidos ni AppImages en ~/Applications.
apps-none-filtered = Ninguna aplicación coincide con el filtro.
apps-col-name = Nombre
apps-col-version = Versión
apps-col-publisher = Editor
apps-col-size = Tamaño
apps-col-source = Origen
apps-col-installed = Instalada
apps-size-unknown = Tamaño desconocido
apps-see-command = Ver comando
apps-open-uninstaller = Abrir desinstalador
apps-uninstall-title = Desinstalar { $name }
apps-no-uninstall = MiDiskScope no desinstala aplicaciones. Copia el comando y ejecútalo en tu terminal.
apps-origin = Origen: { $source }
apps-package = paquete { $package }
apps-would-free = liberaría ≈ { $size }
apps-uninstaller-failed = No se pudo abrir el desinstalador de { $name }
maintenance = Mantenimiento
maintenance-title = Mantenimiento del sistema
maintenance-note = MiDiskScope no ejecuta estos comandos. Cópialos y ejecútalos en tu terminal si quieres liberar ese espacio.
maintenance-kernels = { $n ->
    [one] { $n } kernel antiguo
   *[other] { $n } kernels antiguos
}
maintenance-flatpak = Runtimes de Flatpak sin usar
maintenance-flatpak-desc = Runtimes y extensiones que ya no necesita ninguna aplicación instalada.
maintenance-snap = Revisiones antiguas de Snap
maintenance-snap-desc = Snap guarda versiones anteriores desactivadas de cada snap. Este comando las quita y deja la que está en uso.
maintenance-apt-kernels = Kernels antiguos (apt)
maintenance-apt-kernels-desc = Quita los kernels y paquetes que ya no hacen falta. apt conserva el kernel en uso y el más reciente.
maintenance-dnf-kernels = Kernels antiguos (dnf)
maintenance-dnf-kernels-desc = Quita los kernels anteriores al más reciente. dnf nunca quita el que está en uso.

history-title = Desde el último escaneo
history-previous = Anterior: { $date }
history-total = Total: { $before } → { $after } ({ $delta })
history-before-after = { $before } → { $after }
history-no-changes = Ninguna carpeta cambió más de { $size }.
history-before = Antes: { $size } ({ $date })
history-before-small = Antes ocupaba menos de { $size } o no existía ({ $date })
col-change = Cambio
