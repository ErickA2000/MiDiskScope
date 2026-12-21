#!/usr/bin/env bash
# Genera los archivos para Antigravity CLI a partir de las fuentes de Claude Code:
#   CLAUDE.md             -> AGENTS.md
#   .claude/agents/*.md   -> .agents/agents/<nombre>/agent.md
# Uso: scripts/sync-agents.sh           (regenera)
#      scripts/sync-agents.sh --check   (falla si algo está desincronizado)
set -euo pipefail
cd "$(dirname "$0")/.."

check=0
[[ "${1:-}" == "--check" ]] && check=1

# Valor de una clave del frontmatter (una sola línea).
fm_get() {
  awk -v k="$2" '
    /^---$/ && n < 2 { n++; next }
    n == 1 && index($0, k ":") == 1 { sub(k ":[ ]*", ""); print; exit }
  ' "$1"
}

# Cuerpo del archivo (todo lo que sigue al frontmatter).
body() { awk '/^---$/ && n < 2 { n++; next } n >= 2' "$1"; }

# Herramientas de Claude Code -> Antigravity CLI.
map_tools() {
  local out=() t m
  IFS=',' read -ra items <<<"$1"
  for t in "${items[@]}"; do
    t="${t// /}"
    case "$t" in
      Read | Grep | Glob) m=read_file ;;
      Edit) m=edit_file ;;
      Write) m=write_file ;;
      Bash) m=run_command ;;
      *) echo "Herramienta sin equivalente en Antigravity: $t" >&2; exit 1 ;;
    esac
    [[ " ${out[*]:-} " == *" $m "* ]] || out+=("$m")
  done
  local IFS=', '
  echo "[${out[*]}]"
}

# Escribe el contenido de stdin en $1, o lo compara si es --check.
emit() {
  local dest="$1" tmp
  tmp="$(mktemp)"
  cat >"$tmp"
  if ((check)); then
    if ! cmp -s "$tmp" "$dest"; then
      echo "Desincronizado: $dest (ejecuta scripts/sync-agents.sh)" >&2
      rm -f "$tmp"
      status=1
      return
    fi
    rm -f "$tmp"
  else
    mkdir -p "$(dirname "$dest")"
    mv "$tmp" "$dest"
    echo "Generado: $dest"
  fi
}

status=0

# AGENTS.md: mismo contenido que CLAUDE.md salvo la cabecera.
{
  echo "# AGENTS.md"
  echo
  echo "<!-- Generado desde CLAUDE.md con scripts/sync-agents.sh. No editar: edita CLAUDE.md y vuelve a ejecutar el script. -->"
  echo
  echo "This file provides guidance to AI coding agents (Claude Code, Antigravity CLI) when working with code in this repository."
  tail -n +4 CLAUDE.md
} | emit AGENTS.md

# Subagentes.
shopt -s nullglob
for src in .claude/agents/*.md; do
  name="$(fm_get "$src" name)"
  {
    echo "---"
    echo "name: $name"
    echo "description: \"$(fm_get "$src" description | sed 's/"/\\"/g')\""
    echo "tools: $(map_tools "$(fm_get "$src" tools)")"
    echo "subagent: true"
    echo "mainAgent: false"
    echo "model: inherit"
    echo "---"
    body "$src"
  } | emit ".agents/agents/$name/agent.md"
done

exit "$status"
