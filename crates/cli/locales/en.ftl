# Textos de midiskscope-cli en inglés. Las claves deben ser las mismas que en es.ftl.

## Comunes
error = error: { $message }
note = note: { $text }
home-missing = could not find the home folder
not-terminal = not a terminal: pass --yes to delete without asking
confirm-suffix = [y/N]
cancelled = Cancelled.
cancelled-partial = cancelled: the results above are partial
stopping = Stopping… press Ctrl+C again to quit now.
ctrlc-warning = warning: Ctrl+C will stop the program at once: { $error }
protected-skipped = { $n } protected items skipped
failed-item = Failed: { $path } ({ $reason })

## Columnas
col-size = SIZE
col-frees = FREES
col-tool = TOOL
col-days = DAYS
col-name = NAME
col-folder = FOLDER
col-version = VERSION
col-source = SOURCE
col-uninstall = UNINSTALL WITH
col-type = TYPE
col-total = TOTAL
col-active = ACTIVE
col-reclaimable = RECLAIMABLE
col-percent = %
col-largest = LARGEST FILES
col-rule = RULE
col-risk = RISK
col-files = FILES
col-default = DEFAULT
col-note = NOTE

## scan
scan-progress = { $files } files · { $size }
scan-summary = { $path }: { $size } in { $files } files and { $dirs } folders ({ $seconds } s)
scan-issues = { $n } entries could not be read
scan-unexpected = the scan stopped unexpectedly
fast-not-drive = normal scan: --fast-ntfs only works on a whole NTFS drive (Windows)
fast-permission = normal scan: run in an administrator terminal for the fast NTFS scan
fast-unsupported = normal scan: the MFT could not be read ({ $reason })

## projects
projects-none = No projects found.
projects-can-free = Can free: { $size }
projects-needs-filter = --delete needs --older-than DAYS or --all; nothing was deleted
projects-nothing = Nothing to delete.
projects-ask-trash = Move to the trash { $n } folders ({ $size })?
projects-ask-permanent = Delete permanently { $n } folders ({ $size })?
projects-deleted = Deleted { $n } folders, freed { $size }.

## apps
apps-reading = Reading installed applications…
apps-none = No applications found.

## docker
docker-not-installed = Docker is not installed
docker-stopped = the Docker daemon is not running
docker-permission = permission denied: is the user in the docker group?
docker-no-answer = Docker did not answer
docker-images = images
docker-containers = containers
docker-volumes = volumes
docker-build-cache = build cache
docker-total = Total: { $size } · reclaimable { $reclaimable }

## clean
clean-analyzing = Analyzing…
risk-low = low
risk-medium = medium
risk-high = high
note-close-app = close { $app } first
note-unknown = size unknown
note-admin = needs admin
note-permanent = permanent only
default-yes = yes
clean-total = Total: { $size }
clean-unknown-rule = unknown rule `{ $rule }` (see `clean list`)
clean-skipped-app = { $rule }: skipped, close { $app } first
clean-skipped-admin = { $rule }: skipped, needs --admin
clean-nothing = Nothing to clean.
clean-rules = Rules: { $rules }
clean-ask-trash = Move to the trash { $n } items ({ $size })?
clean-ask-permanent = Delete permanently { $n } items ({ $size })?
clean-freed = Freed { $size }.

## Ayuda de la línea de comandos: help-<comando>[-<subcomando>]-<opción>
help-heading-usage = Usage:
help-heading-commands = Commands
help-heading-options = Options
help-heading-arguments = Arguments
help-flag-help = Print help
help-flag-version = Print version
help-subcommand-help = Print this message or the help of the given subcommand(s)
help = Disk analysis and cleanup from the terminal
help-scan = Scan a folder and show what takes the most space.
help-scan-path = Folder to scan (default: the home folder).
help-scan-top = How many folders and files to show.
help-scan-excluded = Folder to skip (repeatable).
help-scan-cross_file_systems = Also enter other file systems (mounted drives, network shares).
help-scan-fast_ntfs = Windows: read the MFT when scanning a whole NTFS drive (needs an administrator terminal; otherwise the normal scan is used).
help-scan-skip_hidden = Skip hidden files and folders (name starting with a dot; on Windows, also the hidden attribute).
help-scan-json = Print JSON instead of a table.
help-clean = Cleanup rules: temporary files, caches, trash…
help-clean-list = Show what each rule would free, without deleting anything.
help-clean-list-json = Print JSON instead of a table.
help-clean-run = Clean the given rules (default: the ones selected by default).
help-clean-run-rules = Rule ids, as shown by `clean list`.
help-clean-run-all = Clean every rule that has something to free.
help-clean-run-admin = Also run the rules that need administrator permissions (asks for them once).
help-clean-run-json = Print the result as JSON (messages go to stderr).
help-clean-run-permanent = Delete permanently instead of moving to the trash.
help-clean-run-yes = Do not ask for confirmation.
help-apps = Installed applications, largest first. Never uninstalls anything.
help-apps-top = How many applications to show (0: all).
help-apps-json = Print JSON instead of a table.
help-docker = Docker disk usage (read only).
help-docker-json = Print JSON instead of a table.
help-projects = Projects with node_modules or a build folder (Rust target, .venv, Gradle build, .next, dist, vendor…).
help-projects-path = Folder to search (default: the home folder).
help-projects-older_than = Only projects without changes for more than this many days.
help-projects-delete = Delete the node_modules or build folder of every project listed. Needs --older-than or --all.
help-projects-all = With --delete: delete in every project found, whatever its age.
help-projects-permanent = Delete permanently instead of moving to the trash.
help-projects-yes = Do not ask for confirmation.
help-projects-json = Print JSON instead of a table.
help-completions = Print the shell completion script.
help-completions-shell = bash, zsh, fish, powershell or elvish.
help-manpages = Write the manual pages (roff) to a folder.
help-manpages-dir = Folder for midiskscope-cli.1 and one page per subcommand.
