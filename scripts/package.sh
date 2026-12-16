#!/usr/bin/env bash
# Genera los paquetes de MiDiskScope en target/release/packages (docs/EMPAQUETADO.md).
#
#   scripts/package.sh            # Linux: deb, rpm (Fedora) y AppImage; Windows: NSIS y MSI
#   scripts/package.sh deb rpm    # solo los formatos indicados
#
# Formatos: deb, rpm, appimage (Linux); nsis, wix (Windows).
# Herramientas: cargo-packager (deb, appimage, nsis, wix) y cargo-generate-rpm (rpm):
#   cargo install cargo-packager --locked && cargo install cargo-generate-rpm --locked
set -euo pipefail

cd "$(dirname "$0")/.."
out="$PWD/target/release/packages"

if [[ $# -gt 0 ]]; then
    formats=("$@")
elif [[ "${OS:-}" == "Windows_NT" ]]; then
    formats=(nsis wix)
else
    formats=(deb rpm appimage)
fi

packager=()
rpm=false
for format in "${formats[@]}"; do
    case "$format" in
        deb | appimage | nsis | wix) packager+=("$format") ;;
        rpm) rpm=true ;;
        *)
            echo "Formato desconocido: $format (deb, rpm, appimage, nsis, wix)" >&2
            exit 2
            ;;
    esac
done

# La aplicación y el auxiliar elevado van siempre juntos.
cargo build --release --locked -p midiskscope -p midiskscope-cleaner -p midiskscope-cli
mkdir -p "$out"

# Autocompletado y páginas de manual de la CLI, que instalan los paquetes de Linux.
if [[ "${OS:-}" != "Windows_NT" ]]; then
    generated="$PWD/target/release/generated"
    cli="$PWD/target/release/midiskscope-cli"
    rm -rf "$generated"
    mkdir -p "$generated/completions"
    "$cli" manpages "$generated/man"
    gzip -9n "$generated"/man/*.1
    "$cli" completions bash > "$generated/completions/midiskscope-cli"
    "$cli" completions zsh > "$generated/completions/_midiskscope-cli"
    "$cli" completions fish > "$generated/completions/midiskscope-cli.fish"
fi

if [[ ${#packager[@]} -gt 0 ]]; then
    (IFS=,; cargo packager --release -p midiskscope --formats "${packager[*]}" --out-dir "$out")
fi

if $rpm; then
    # cargo-generate-rpm no quita los símbolos: el perfil release ya lo hace (strip = true).
    cargo generate-rpm -p crates/app -o "$out/"
fi

echo "Paquetes en $out:"
ls -1 "$out"
