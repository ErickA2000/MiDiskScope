view-summary = Summary
view-explore = Explore
view-clean = Clean up
view-apps = Applications
view-docker = Docker
view-node = Projects
view-duplicates = Duplicates
duplicates-subtitle = { $n ->
    [one] 1 group
   *[other] { $n } groups
} · { $size } reclaimable
duplicates-find = Find duplicates
duplicates-grouping = Grouping files by size…
duplicates-progress = Comparing files: { $done } of { $total }
duplicates-no-scan-title = You have not scanned anything yet
duplicates-no-scan = Duplicates are searched in the last scan. Scan a folder or a drive in Explore.
duplicates-start-title = Find repeated files
duplicates-start = Files of { $size } or more from the last scan are compared: first by size and then by content. Nothing is deleted without your confirmation.
duplicates-none-title = No duplicates
duplicates-none = No file of { $size } or more is repeated in this scan.
duplicates-outdated = The scan changed since the search: search again to see up-to-date groups.
duplicates-group = { $n } copies of { $size }
duplicates-group-frees = frees { $size }
duplicates-select = Mark { $name }
duplicates-select-copies = Mark copies
duplicates-clear-selection = Unmark
duplicates-delete = Delete marked…
view-settings = Settings

view-docker-empty = This view will show the space used by images, containers, volumes and build cache.

sidebar-label = Views
sidebar-collapse = Collapse
sidebar-expand = Expand

settings-general = General
settings-theme = Theme
theme-system = System
theme-light = Light
theme-dark = Dark
settings-language = Language
language-system = System
language-es = Español
language-en = English
settings-scan = Scan
settings-excluded = Excluded folders
settings-excluded-desc = The scan does not enter these folders.
settings-excluded-none = No excluded folders.
settings-excluded-add = Add folder…
settings-excluded-remove = Remove from the list
settings-cross-fs = Cross file systems
settings-cross-fs-desc = Enter other drives mounted inside the scanned folder.
settings-fast-ntfs = Fast NTFS scan
settings-fast-ntfs-desc = When scanning a whole drive, read its file table (MFT) at once. Only works when MiDiskScope runs as administrator; otherwise the normal scan is used.
settings-scan-next = Changes apply to the next scan.
settings-start-folder = Start folder
settings-start-folder-home = Your home folder
settings-start-folder-change = Change…
settings-start-folder-reset = Use the home folder
settings-delete = Deleting
settings-delete-mode = Default mode
settings-delete-mode-desc = The option delete dialogs start with. You can change it in each one.
settings-delete-trash = Trash
settings-delete-permanent = Permanent
settings-history-title = History
evolution-title = Evolution
evolution-count = { $n } scans since { $date }
settings-history = Keep the last scan
settings-history-desc = Stored compressed to compare it with the next scan of the same folder. Turning it off deletes it.
settings-advanced = Advanced
settings-hidden = Show hidden files
settings-hidden-desc = When off, the scan skips files and folders whose name starts with a dot (on Windows, also those marked hidden) and Explore doesn't show them.
settings-docker-host = Docker address
settings-docker-host-desc = Daemon socket or address. Empty: the same as the docker CLI. Saved when you press Enter or leave the field.
settings-docker-host-placeholder = Same as the docker CLI
settings-npm-path = npm path
settings-pnpm-path = pnpm path
settings-tool-from-path = Looked up in the PATH.
settings-tool-missing = { $path } doesn't exist: treated as not installed.
settings-tool-choose = Choose…
settings-tool-reset = Look up in the PATH
settings-logs = Log folder
settings-logs-open = Open

status-idle = No tasks running
status-freed = Freed this session:

action-cancel = Cancel
action-close = Close
action-retry = Retry
action-rescan = Rescan
action-see = View
action-scan = Scan
action-scan-home = Scan my home folder
action-scan-start = Scan “{ $name }”
action-choose-folder = Choose folder…
action-scan-other = Scan another…
action-rescan-folder = Rescan folder
action-export = Export
export-json = JSON
export-csv = CSV
export-done = Report saved to { $path }
export-failed = Couldn't save the report: { $error }
action-reveal = Show in file manager
action-copy-path = Copy path
action-trash = Move to trash…
action-see-explore = View in Explore
action-up = Go up one level

size-bytes = { $n } bytes
date-now = just now
date-minutes = { $n } min ago
date-hours = { $n ->
    [one] 1 hour ago
   *[other] { $n } hours ago
}
date-days = { $n ->
    [one] yesterday
   *[other] { $n } days ago
}
date-weeks = { $n } weeks ago
date-months = { $n ->
    [one] 1 month ago
   *[other] { $n } months ago
}
date-years = { $n ->
    [one] 1 year ago
   *[other] { $n } years ago
}

cat-video = Video
cat-image = Image
cat-audio = Audio
cat-document = Document
cat-code = Code
cat-archive = Archive
cat-binary = Executable
cat-cache = Cache / temporary
cat-system = System
cat-other = Other

scan-running = Scanning { $path }
scan-folder-running = Rescanning { $path }
scan-counters = { $files } files · { $dirs } folders · { $size } · { $time }
scan-issues = { $n } not readable
scan-failed = Could not read { $path }
scan-summary = { $path } · { $size } in { $files } files
scan-summary-full = { $size } · { $files } files · { $dirs } folders
scan-last = Last scan: { $date }
scan-fast-permission = Normal scan: open MiDiskScope as administrator for the fast scan
scan-fast-not-drive = Normal scan: the fast scan only works on a whole drive
scan-fast-unsupported = Normal scan: the drive's MFT could not be read
scan-cancelled = Scan cancelled: the data is partial
scan-picker-failed = Could not open the folder picker: { $error }
scan-home-hint = { $path } will be scanned

empty-title = You have not scanned anything yet
empty-summary = Scan your home folder to see what takes up the most space. Your drives stay visible above.
empty-explore = Choose what to explore: your home folder, another folder or a drive.

issues-title = Items that could not be read
issues-more = Showing the first { $n }.

drives-title = Drives
drives-loading = Reading drives…
drives-none = No drives found.
drive-used = { $used } used of { $total }

summary-categories = By category
summary-reclaimable = Reclaimable
summary-reclaim-system = System temporary files and caches
summary-reclaim-docker = Docker
summary-reclaim-node = node_modules, build folders (Rust, Python, Gradle…) and npm / pnpm caches
summary-reclaim-hint = Not calculated yet
summary-largest = 20 largest files
summary-no-files = There are no files in this folder.

col-name = Name
col-path = Path
col-size = Size
col-disk = On disk
col-parent = % of parent
col-files = Files
col-modified = Modified
col-category = Category

explore-search = Search the tree
explore-no-matches = Nothing matches your search.
explore-hint = Click: select · Double click or Enter: open · Backspace: go up
explore-tree = Tree
explore-treemap = Size map
explore-detail = Details
explore-empty-folder = This folder is empty or takes up no space.
explore-others = Others ({ $n })
explore-share = { $parent } of { $name } · { $total } of total
explore-protected = Protected system path
explore-rescan-blocked = Available once a scan has finished and nothing else is running
explore-busy = Available when the current task finishes
explore-root = This is the scanned folder
tab-types = By type
tab-extensions = By extension
tab-largest = Largest
tab-old = Old
tab-waiting = Available when the scan finishes.
tab-none = There is nothing to show.
tab-filter = Filter
filter-all = all
filter-any = any
filter-category = Category: { $value }
filter-extension = Extension: { $value }
filter-age = Untouched: { $value }
filter-size = Size: { $value }
filter-days = > { $n } days
filter-years = { $n ->
    [one] > 1 year
   *[other] > { $n } years
}
filter-clear = Clear filters
filter-summary = { $n } files · { $size }
filter-none = No file matches the filter.
filter-working = Filtering…
extension-files = { $n } files

confirm-trash-title = { $n ->
    [one] Move 1 item to the trash?
   *[other] Move { $n } items to the trash?
}
confirm-trash-text = You can restore it from the system trash until you empty it.
confirm-delete-title = { $n ->
    [one] Delete 1 item forever?
   *[other] Delete { $n } items forever?
}
confirm-delete-text = It cannot be restored.
confirm-total-trash = Freed when you empty the trash
confirm-total-delete = Total to be freed
confirm-permanent = Delete permanently (cannot be undone)
confirm-keys = Esc closes · Enter does not confirm
confirm-do-trash = Move to trash
confirm-do-delete = Delete permanently
confirm-excluded = Protected system path · excluded
confirm-more = and { $n } more

delete-running-trash = { $n ->
    [one] Moving 1 item to the trash
   *[other] Moving { $n } items to the trash
}
delete-running = { $n ->
    [one] Deleting 1 item
   *[other] Deleting { $n } items
}
delete-done-trash = { $size } moved to the trash. The space is freed when you empty it.
delete-done = { $size } freed.
delete-failed = Could not delete { $path }: { $error }
delete-failed-protected = it is a protected system path
delete-failed-cancelled = it was cancelled

action-analyze = Analyze
action-clean = Clean selected

clean-summary = { $n ->
    [one] Analyzed on { $date } · 1 rule · { $size } found
   *[other] Analyzed on { $date } · { $n } rules · { $size } found
}
clean-selected = Total selected
clean-analyzing = Looking for temporary files and caches
clean-running = Cleaning
clean-progress = { $done } of { $total } · { $size }
clean-empty-title = Nothing to show
clean-empty = Press Analyze to look for temporary files and caches. Nothing is deleted without your confirmation.
clean-select-all = Select every rule except high-risk ones
clean-rule = Rule
clean-risk = Risk
clean-needs = Requirements
clean-expand = Show folders
clean-collapse = Hide folders
clean-admin = Admin
clean-admin-hint = Requires administrator permission
clean-close-app = Close { $app } to clean
clean-note = Admin rules ask for permission once for the whole batch. High-risk rules are never preselected.
clean-count = { $n } of { $total } selected
clean-left = { $n ->
    [one] 1 item could not be cleaned.
   *[other] { $n } items could not be cleaned.
}
clean-done = Cleanup finished
clean-freed = Freed
clean-trashed = Moved to trash
clean-skipped = Skipped
clean-errors = Errors
clean-badge-skipped = Skipped
clean-badge-error = Error
clean-reason-in-use = { $n ->
    [one] In use
   *[other] { $n } items in use
}
clean-reason-denied = Permission denied
clean-reason-denied-files = { $n ->
    [one] Permission denied
   *[other] { $n } items without permission
}
clean-reason-cancelled = Cancelled
clean-reason-no-helper = midiskscope-helper is missing next to the application
clean-reason-failed = The system could not complete the cleanup

risk-low = Low
risk-medium = Medium
risk-high = High

rule-user-temp = User temporary files
rule-user-temp-desc = Application temporary files older than 24 hours
rule-thumbnails = Thumbnail cache
rule-thumbnails-desc = Image and video previews; they are rebuilt automatically
rule-trash = Trash
rule-trash-desc = Empty your trash; this cannot be undone
rule-old-logs = Old application logs
rule-old-logs-desc = Logs older than 30 days in ~/.local/state
rule-app-cache = Application cache
rule-app-cache-desc = Cache folders unchanged for the last 30 days
rule-chrome-cache = Chrome cache
rule-chrome-cache-desc = Images and scripts stored by the browser
rule-chromium-cache = Chromium cache
rule-chromium-cache-desc = Images and scripts stored by the browser
rule-brave-cache = Brave cache
rule-brave-cache-desc = Images and scripts stored by the browser
rule-edge-cache = Edge cache
rule-edge-cache-desc = Images and scripts stored by the browser
rule-firefox-cache = Firefox cache
rule-firefox-cache-desc = Images and scripts stored by the browser
rule-cargo-cache = Cargo cache (Rust)
rule-cargo-cache-desc = Crates downloaded and unpacked in ~/.cargo; Cargo downloads them again when building
rule-pip-cache = pip cache (Python)
rule-pip-cache-desc = Packages downloaded by pip; they are downloaded again when installed
rule-uv-cache = uv cache (Python)
rule-uv-cache-desc = Packages downloaded by uv. If environments link files from the cache, less is freed
rule-yarn-cache = Yarn cache
rule-yarn-cache-desc = Packages downloaded by Yarn (classic and Berry); projects are not touched
rule-go-cache = Go cache
rule-go-cache-desc = Build cache (go-build) and downloaded modules; Go rebuilds or downloads them when building
rule-jetbrains-cache = JetBrains caches
rule-jetbrains-cache-desc = Indexes and caches of JetBrains IDEs; rebuilt when each project is opened. Close the IDE before cleaning
rule-vscode-cache = VS Code cache
rule-vscode-cache-desc = Editor caches and downloaded extensions; VS Code creates them again. Close it before cleaning
rule-winget-cache = winget cache
rule-winget-cache-desc = Installers downloaded by winget; downloaded again when installing or updating
rule-scoop-cache = Scoop cache
rule-scoop-cache-desc = Installers downloaded by Scoop; downloaded again when installing or updating
rule-gradle-cache = Gradle cache
rule-gradle-cache-desc = Dependencies and build outputs in ~/.gradle/caches. Close Gradle before cleaning
rule-maven-repo = Maven local repository
rule-maven-repo-desc = Dependencies in ~/.m2. What was installed with "mvn install" cannot be downloaded again
rule-flatpak-cache = Flatpak application cache
rule-flatpak-cache-desc = Cache folders of each Flatpak application unchanged for the last 30 days
rule-apt-cache = Package cache (apt)
rule-apt-cache-desc = Installers already downloaded to /var/cache/apt/archives
rule-dnf-cache = Package cache (dnf)
rule-dnf-cache-desc = Packages already downloaded
rule-pacman-cache = Package cache (pacman)
rule-pacman-cache-desc = Packages no longer installed; current ones are kept
rule-journal = System logs (journal)
rule-journal-desc = Keeps the last 7 days
rule-core-dumps = Core dumps
rule-core-dumps-desc = Useful for debugging programs that crashed
rule-crash-dumps = Crash dumps
rule-crash-dumps-desc = Reports from programs that closed unexpectedly
rule-windows-temp = Windows temporary files
rule-windows-temp-desc = System temporary files
rule-windows-update = Windows Update downloads
rule-windows-update-desc = Updates already downloaded; downloaded again if needed
rule-system-dumps = Windows memory dumps
rule-system-dumps-desc = Useful for debugging blue screens

confirm-word = DELETE
confirm-type = Type { $word } to confirm
confirm-type-hint = The button is enabled when the text matches exactly.
confirm-postponed = { $n ->
    [one] 1 rule can only delete permanently: it will not run unless you tick the box.
   *[other] { $n } rules can only delete permanently: they will not run unless you tick the box.
}

# Docker
nav-unavailable = Unavailable
action-reload = Reload
action-load = Read Docker
action-copy = Copy
docker-checking = Checking whether Docker is available…
docker-loading = Reading Docker…
docker-subtitle = { $engine } { $version } · { $host } · { $size } total
docker-subtitle-no-version = { $engine } · { $host } · { $size } total
docker-vdisk = Virtual disk · { $size }
docker-vdisk-title = Docker and WSL virtual disks
docker-vdisk-note = These files grow as you use Docker or WSL, but do not shrink on their own when you delete images or files. To give that space back to Windows they must be compacted: quit Docker Desktop and run the command in PowerShell as administrator. MiDiskScope does not run it.
docker-vdisk-docker = Docker Desktop data
docker-vdisk-wsl = WSL distribution
docker-vdisk-home = Optimize-VHD needs Hyper-V. On Windows Home, use diskpart: select vdisk file="<path>", attach vdisk readonly, compact vdisk and detach vdisk.
docker-empty-title = Docker is available
docker-not-installed-title = Docker is not installed on this computer.
docker-not-installed = Once you install it, this view will show images, containers and volumes.
docker-install = Installation guide
docker-stopped-title = Docker is installed but not running.
docker-stopped = Start the service and try again.
docker-denied-title = Your user cannot access the Docker socket.
docker-denied = Add yourself to the Docker group and sign in again.
docker-error-title = Docker could not be read
docker-images = Images
docker-containers = Containers
docker-volumes = Volumes
docker-build-cache = Build cache
docker-images-none = There are no images.
docker-containers-none = There are no containers.
docker-volumes-none = There are no volumes.
docker-build-cache-none = The build cache is empty.
docker-reclaimable = { $size } reclaimable
docker-containers-count = { $n } · { $stopped } stopped
docker-volumes-count = { $n } · { $unused } unused
docker-shared-hint = Layers shared between images count only once in the total.
docker-quick-clean = Quick clean
docker-quick-dangling = Dangling images
docker-quick-dangling-desc = Untagged layers (<none>)
docker-quick-unused-images = Unused images
docker-quick-unused-images-desc = Not used by any container
docker-quick-stopped = Stopped containers
docker-quick-stopped-desc = { $n ->
    [one] 1 container in the “exited” state
   *[other] { $n } containers in the “exited” state
}
docker-quick-build-cache = Build cache
docker-quick-build-cache-desc = Rebuilt on the next build
docker-quick-volumes = Unused volumes…
docker-quick-volumes-desc = High risk: they may hold data
docker-selected = Selected:
docker-hint-images = Images in use cannot be selected.
docker-hint-containers = Running containers cannot be selected.
docker-hint-volumes = Volumes in use cannot be selected.
docker-hint-build-cache = The build cache is cleared from Quick clean.
docker-delete = Delete selected…
docker-delete-images = Delete images…
docker-delete-containers = Delete containers…
docker-delete-volumes = Delete volumes…
key-delete = Del
docker-select-all = Select everything that can be deleted
docker-col-repo-tag = Repository:tag
docker-col-id = ID
docker-col-shared = Shared
docker-col-created-image = Created
docker-col-created = Created
docker-col-status = Status
docker-col-image = Image
docker-col-driver = Driver
docker-col-description = Description
docker-col-type = Type
docker-col-last-used = Last used
docker-in-use = in use
docker-in-use-by = in use · { $name }
docker-unused = unused
docker-dangling = dangling
docker-shared = shared
docker-unknown = unknown
docker-state-running = running
docker-state-paused = paused
docker-state-created = created
docker-state-exited = stopped
docker-state-dead = dead
docker-used-by = Used by container { $name }
docker-running-hint = It is active: stop it before deleting it.
docker-volume-used-hint = A container uses it, or Docker does not know whether it is in use.
docker-item-container = Container { $name }
docker-item-volume = Volume { $name }
docker-item-build-cache = Unused build cache
docker-confirm-title = { $n ->
    [one] Delete 1 Docker item?
   *[other] Delete { $n } Docker items?
}
docker-confirm-title-images = { $n ->
    [one] Delete 1 image?
   *[other] Delete { $n } images?
}
docker-confirm-title-containers = { $n ->
    [one] Delete 1 container?
   *[other] Delete { $n } containers?
}
docker-confirm-title-volumes = { $n ->
    [one] Delete 1 unused volume?
   *[other] Delete { $n } unused volumes?
}
docker-confirm-text = Docker has no trash: they are deleted permanently.
docker-confirm-volumes = Volumes may hold databases and files from your containers. They are deleted permanently: they do not go to the trash.
docker-confirm-total = Total to be freed
docker-confirm-do = Delete
docker-confirm-do-images = Delete images
docker-confirm-do-containers = Delete containers
docker-confirm-do-volumes = Delete volumes
docker-removing = Deleting in Docker…
docker-done = Freed { $size } in Docker.
docker-cancelled = { $n ->
    [one] Cancelled: 1 item was not deleted.
   *[other] Cancelled: { $n } items were not deleted.
}
docker-failed = Could not delete { $item }: { $error }

# Node
node-title-note = (Node · Rust)
node-selected = Selected:
node-inspecting = Reading npm and pnpm…
node-no-tools = npm and pnpm are not in the PATH
node-npm-cache = npm cache
node-pnpm-store = pnpm store
node-npm-globals = npm globals
node-pnpm-globals = pnpm globals
node-clean-npm = Clean
node-prune-pnpm = Prune
node-cache-unknown = Could not read where it is
node-packages = { $n ->
    [one] 1 package
   *[other] { $n } packages
}
node-tab-projects = Projects (node_modules and builds)
node-tab-globals = Globals
node-search-in = Search in
node-change = Change
node-search = Search
node-searching-in = Searching in
node-found = { $n } found
node-age-filter = Filter by age
node-age-all = All
node-age-30 = > 30 days
node-age-90 = > 90 days
node-age-365 = > 1 year
node-pnpm-note = In pnpm projects most of node_modules is linked to the store; deleting it here frees little space. We show what is really freed, without counting hard links.
node-searching = Searching for node_modules and build folders…
node-none = There are no node_modules or build folders in this folder.
node-none-filtered = No project matches the age filter.
node-select-all = Select all
node-select = Select { $name }
node-col-project = Project
node-col-path = Path
node-col-size = Size
node-col-manager = Manager
node-col-activity = Last activity
node-col-name = Name
node-col-version = Version
node-frees = · frees { $size }
node-will-free = will free
node-delete = Delete folders…
node-no-globals = There are no global npm or pnpm packages.
node-confirm-npm-title = Clean the npm cache?
node-confirm-npm-text = npm will download packages again when it needs them. Projects are not touched.
node-confirm-pnpm-title = Prune the pnpm store?
node-confirm-pnpm-text = Packages no project uses any more are removed from the store. Linked ones are kept.
node-confirm-command = Command
node-confirm-folder = Folder
node-confirm-size = Current size
node-cleaning = Cleaning the { $tool } cache…
node-searching-status = Searching for projects · { $n } found
node-cache-done = { $tool } cache cleaned: { $size } freed.
node-cache-failed = Could not clean the { $tool } cache: { $error }

## Applications
apps-search = Search by name
apps-loading = Reading installed applications…
apps-count = { $n ->
    [one] { $n } application
   *[other] { $n } applications
}
apps-unknown-size = unknown size for { $n }
apps-all = All
apps-filter = Filter by source
apps-none-title = No applications found
apps-none = There are no known package managers nor AppImages in ~/Applications.
apps-none-filtered = No application matches the filter.
apps-col-name = Name
apps-col-version = Version
apps-col-publisher = Publisher
apps-col-size = Size
apps-col-source = Source
apps-col-installed = Installed
apps-size-unknown = Unknown size
apps-see-command = See command
apps-open-uninstaller = Open uninstaller
apps-uninstall-title = Uninstall { $name }
apps-no-uninstall = MiDiskScope does not uninstall applications. Copy the command and run it in your terminal.
apps-origin = Source: { $source }
apps-package = package { $package }
apps-would-free = would free ≈ { $size }
apps-uninstaller-failed = Could not open the uninstaller of { $name }
maintenance = Maintenance
maintenance-title = System maintenance
maintenance-note = MiDiskScope does not run these commands. Copy them and run them in your terminal if you want to free that space.
maintenance-kernels = { $n ->
    [one] { $n } old kernel
   *[other] { $n } old kernels
}
maintenance-flatpak = Unused Flatpak runtimes
maintenance-flatpak-desc = Runtimes and extensions that no installed application needs anymore.
maintenance-snap = Old Snap revisions
maintenance-snap-desc = Snap keeps disabled older versions of each snap. This command removes them and keeps the one in use.
maintenance-apt-kernels = Old kernels (apt)
maintenance-apt-kernels-desc = Removes kernels and packages that are no longer needed. apt keeps the running kernel and the newest one.
maintenance-dnf-kernels = Old kernels (dnf)
maintenance-dnf-kernels-desc = Removes the kernels older than the newest one. dnf never removes the running one.

history-title = Since the last scan
history-previous = Previous: { $date }
history-total = Total: { $before } → { $after } ({ $delta })
history-before-after = { $before } → { $after }
history-no-changes = No folder changed by more than { $size }.
history-before = Before: { $size } ({ $date })
history-before-small = Before it took less than { $size } or did not exist ({ $date })
col-change = Change
