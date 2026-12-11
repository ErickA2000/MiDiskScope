view-summary = Summary
view-explore = Explore
view-clean = Clean up
view-apps = Applications
view-docker = Docker
view-node = Node
view-settings = Settings

view-clean-empty = This view will let you review and clean temporary files and caches. Nothing is deleted without your confirmation.
view-apps-empty = This view will show how much space each installed application takes.
view-docker-empty = This view will show the space used by images, containers, volumes and build cache.
view-node-empty = This view will show node_modules folders and the npm and pnpm caches.
view-pending = This view is not available yet

sidebar-label = Views
sidebar-collapse = Collapse
sidebar-expand = Expand

settings-general = General
settings-theme = Theme
theme-system = System
theme-light = Light
theme-dark = Dark

status-idle = No tasks running
status-freed = Freed this session:

action-cancel = Cancel
action-close = Close
action-retry = Retry
action-rescan = Rescan
action-see = View
action-scan = Scan
action-scan-home = Scan my home folder
action-choose-folder = Choose folder…
action-scan-other = Scan another…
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
scan-counters = { $files } files · { $dirs } folders · { $size } · { $time }
scan-issues = { $n } not readable
scan-failed = Could not read { $path }
scan-summary = { $path } · { $size } in { $files } files
scan-summary-full = { $size } · { $files } files · { $dirs } folders
scan-last = Last scan: { $date }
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
summary-reclaim-node = node_modules and npm / pnpm caches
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
explore-busy = Available when the current task finishes
explore-root = This is the scanned folder
tab-types = By type
tab-extensions = By extension
tab-largest = Largest
tab-old = Old
tab-waiting = Available when the scan finishes.
tab-none = There is nothing to show.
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
