# Textos de midiskscope-cli en español. Las claves deben ser las mismas que en en.ftl.

## Comunes
error = error: { $message }
note = nota: { $text }
home-missing = no se encontró la carpeta personal
not-terminal = no es una terminal: añade --yes para borrar sin preguntar
confirm-suffix = [s/N]
cancelled = Cancelado.
cancelled-partial = cancelado: los resultados de arriba son parciales
stopping = Parando… pulsa Ctrl+C otra vez para salir ya.
ctrlc-warning = aviso: Ctrl+C parará el programa en el acto: { $error }
protected-skipped = Se saltaron { $n } elementos protegidos
failed-item = Falló: { $path } ({ $reason })

## Columnas
col-size = TAMAÑO
col-frees = LIBERA
col-tool = HERRAMIENTA
col-days = DÍAS
col-name = NOMBRE
col-folder = CARPETA
col-version = VERSIÓN
col-source = ORIGEN
col-uninstall = DESINSTALAR CON
col-type = TIPO
col-total = TOTAL
col-active = ACTIVOS
col-reclaimable = RECUPERABLE
col-percent = %
col-largest = ARCHIVOS MÁS GRANDES
col-rule = REGLA
col-risk = RIESGO
col-files = ARCHIVOS
col-default = PREDETERMINADA
col-note = NOTA

## scan
scan-progress = { $files } archivos · { $size }
scan-summary = { $path }: { $size } en { $files } archivos y { $dirs } carpetas ({ $seconds } s)
scan-issues = No se pudieron leer { $n } elementos
scan-unexpected = el escaneo se paró de forma inesperada
fast-not-drive = escaneo normal: --fast-ntfs solo sirve para una unidad NTFS entera (Windows)
fast-permission = escaneo normal: abre una terminal de administrador para el escaneo rápido de NTFS
fast-unsupported = escaneo normal: no se pudo leer la MFT ({ $reason })

## projects
projects-none = No se encontraron proyectos.
projects-can-free = Se puede liberar: { $size }
projects-needs-filter = --delete necesita --older-than DÍAS o --all; no se borró nada
projects-nothing = No hay nada que borrar.
projects-ask-trash = ¿Mover a la papelera { $n } carpetas ({ $size })?
projects-ask-permanent = ¿Borrar definitivamente { $n } carpetas ({ $size })?
projects-deleted = Se borraron { $n } carpetas y se liberaron { $size }.

## apps
apps-reading = Leyendo las aplicaciones instaladas…
apps-none = No se encontraron aplicaciones.

## docker
docker-not-installed = Docker no está instalado
docker-stopped = el daemon de Docker no está en marcha
docker-permission = permiso denegado: ¿está el usuario en el grupo docker?
docker-no-answer = Docker no respondió
docker-images = imágenes
docker-containers = contenedores
docker-volumes = volúmenes
docker-build-cache = caché de build
docker-total = Total: { $size } · recuperable { $reclaimable }

## clean
clean-analyzing = Analizando…
risk-low = bajo
risk-medium = medio
risk-high = alto
note-close-app = cierra { $app } antes
note-unknown = tamaño desconocido
note-admin = requiere administrador
note-permanent = solo definitivo
default-yes = sí
clean-total = Total: { $size }
clean-unknown-rule = regla desconocida `{ $rule }` (mira `clean list`)
clean-skipped-app = { $rule }: saltada, cierra { $app } antes
clean-skipped-admin = { $rule }: saltada, necesita --admin
clean-nothing = No hay nada que limpiar.
clean-rules = Reglas: { $rules }
clean-ask-trash = ¿Mover a la papelera { $n } elementos ({ $size })?
clean-ask-permanent = ¿Borrar definitivamente { $n } elementos ({ $size })?
clean-freed = Se liberaron { $size }.

## Ayuda de la línea de comandos: help-<comando>[-<subcomando>]-<opción>
help-heading-usage = Uso:
help-heading-commands = Comandos
help-heading-options = Opciones
help-heading-arguments = Argumentos
help-flag-help = Muestra la ayuda
help-flag-version = Muestra la versión
help-subcommand-help = Muestra esta ayuda o la de los subcomandos indicados
help = Análisis y limpieza del disco desde la terminal
help-scan = Escanea una carpeta y muestra lo que más ocupa.
help-scan-path = Carpeta que escanear (por defecto, la carpeta personal).
help-scan-top = Cuántas carpetas y archivos mostrar.
help-scan-excluded = Carpeta que saltar (se puede repetir).
help-scan-cross_file_systems = Entra también en otros sistemas de archivos (unidades montadas, carpetas de red).
help-scan-fast_ntfs = Windows: lee la MFT al escanear una unidad NTFS entera (necesita una terminal de administrador; si no, se hace el escaneo normal).
help-scan-skip_hidden = Salta los archivos y carpetas ocultos (nombre que empieza por punto; en Windows, también el atributo de oculto).
help-scan-json = Muestra JSON en vez de una tabla.
help-clean = Reglas de limpieza: temporales, cachés, papelera…
help-clean-list = Muestra lo que liberaría cada regla, sin borrar nada.
help-clean-list-json = Muestra JSON en vez de una tabla.
help-clean-run = Limpia las reglas indicadas (por defecto, las marcadas por defecto).
help-clean-run-rules = Identificadores de reglas, como los muestra `clean list`.
help-clean-run-all = Limpia todas las reglas que tienen algo que liberar.
help-clean-run-admin = Ejecuta también las reglas que piden permisos de administrador (los pide una vez).
help-clean-run-json = Muestra el resultado en JSON (los mensajes van a stderr).
help-clean-run-permanent = Borra definitivamente en vez de mover a la papelera.
help-clean-run-yes = No pide confirmación.
help-apps = Aplicaciones instaladas, de mayor a menor. Nunca desinstala nada.
help-apps-top = Cuántas aplicaciones mostrar (0: todas).
help-apps-json = Muestra JSON en vez de una tabla.
help-docker = Espacio que ocupa Docker (solo lectura).
help-docker-json = Muestra JSON en vez de una tabla.
help-projects = Proyectos con node_modules o una carpeta de compilación (target de Rust, .venv, build de Gradle, .next, dist, vendor…).
help-projects-path = Carpeta en la que buscar (por defecto, la carpeta personal).
help-projects-older_than = Solo los proyectos sin cambios desde hace más de estos días.
help-projects-delete = Borra la carpeta node_modules o de compilación de cada proyecto de la lista. Necesita --older-than o --all.
help-projects-all = Con --delete: borra en todos los proyectos encontrados, sea cual sea su antigüedad.
help-projects-permanent = Borra definitivamente en vez de mover a la papelera.
help-projects-yes = No pide confirmación.
help-projects-json = Muestra JSON en vez de una tabla.
help-completions = Muestra el script de autocompletado de la shell.
help-completions-shell = bash, zsh, fish, powershell o elvish.
help-manpages = Escribe las páginas de manual (roff) en una carpeta.
help-manpages-dir = Carpeta para midiskscope-cli.1 y una página por subcomando.
