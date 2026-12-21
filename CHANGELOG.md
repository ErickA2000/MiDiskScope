# Changelog

Todos los cambios notables de MiDiskScope. Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/);
versiones según [SemVer](https://semver.org/lang/es/). Se regenera con `git-cliff` (ver `docs/EMPAQUETADO.md`, «Versiones»).

## [Unreleased]

Todavía no hay ninguna versión publicada: lo siguiente es lo hecho desde el inicio del proyecto (Fases 0 a 7).

### Added
- ✨ added main window with sidebar, empty views and themes
- ✨ added test-writer and test-validator agents with sync script
- ✨ added categories, protected paths and cancellation to core
- ✨ added disk scanner
- ✨ added cleaner with trash and permanent deletion
- ✨ added summary and explore views
- ✨ allowed cleaning inside system temporary folders
- ✨ added rule-based cleaner with elevated helper
- ✨ added clean view
- ✨ added docker disk usage and cleanup
- ✨ added docker view
- ✨ added docker daemon version and address
- ✨ added node_modules search, caches and globals
- ✨ added node view
- ✨ added installed applications inventory
- ✨ added applications view
- ✨ added scan history snapshots
- ✨ added persistent settings and scan comparison
- ✨ added cleanup rules for Cargo, pip, uv, Yarn, Gradle, Maven and Flatpak caches
- ✨ added Rust target folders to the projects search
- ✨ added midiskscope-cli command line tool
- ✨ added fast NTFS scan reading the MFT
- ✨ added MIT and Apache licence files to the packages (A2)

### Fixed
- 🐛 kept the view name visible next to the unavailable badge
- ♿ raised light amber contrast and tested WCAG AA
- 📦 fixed the polkit policy and declared runtime libraries
- ♿ made the switch off state visible
- 🐛 removed imports unused in Windows tests
- 🐛 selected Node rows by the folder they delete
- 🐛 bounded the MFT table by the number of records

### Changed
- ♻️ extracted confirmation word field
- 💄 aligned docker view with the design

### Build and CI
- 📦 added cargo workspace with empty crates
- 👷 added github actions workflow
- 📦 added gpui-kit and fluent dependencies
- 👷 updated system deps and added duplicate gpui check
- 👷 limited pull request runs to main
- 📦 added phase 1 dependencies
- 📦 added docker crate dependencies
- 📦 added node crate dependencies
- 📦 added apps crate dependencies
- 📦 added deb, rpm (Fedora), AppImage, NSIS and MSI packaging
- 👷 added cargo-deny check for licences and advisories (A3)
- 👷 added Dependabot for Cargo and GitHub Actions (A4)
