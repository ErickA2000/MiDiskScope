---
name: git-commit
description: >-
  Crea commits de git atómicos con Conventional Commits + icono (ej. "feat: ✨ added env example"). Si hay muchos archivos sin commitear o en stage, los agrupa por relación y hace varios commits. Úsala cuando el usuario pida hacer commit, commitear cambios, guardar cambios en git o "/commit".
---

# git-commit

Crea commits atómicos y con mensajes consistentes siguiendo las reglas del usuario.

## Flujo

1. **Inspeccionar el estado**
   - `git status --short` para ver archivos modificados, nuevos y en stage.
   - `git diff` y `git diff --staged` para entender qué cambió realmente (leer el diff, no adivinar por el nombre del archivo).
   - `git log --oneline -10` para respetar el estilo ya usado en el repo.

2. **Agrupar en commits lógicos**
   - Cada commit contiene SOLO archivos relacionados entre sí (misma funcionalidad, mismo fix, misma documentación, misma configuración).
   - Si todo el cambio es una sola unidad lógica, un solo commit.
   - Si hay un lote grande o mezcla de temas, dividir en varios commits. Ejemplos de separación:
     - código de una feature vs. sus tests vs. su documentación (juntar tests con la feature si son pequeños y van de la mano)
     - dependencias/lockfiles (`build`) aparte del código
     - config de CI, linters, `.gitignore`, `.env.example` por separado
     - refactors aparte de nuevas features
   - Un archivo con cambios de temas distintos puede dividirse con `git add -p` solo si es necesario; de lo contrario, asignarlo al commit más afín.
   - Si hay archivos ya en stage que no corresponden al primer grupo, hacer `git restore --staged .` y volver a armar el stage por grupo.

3. **Proponer el plan antes de ejecutar**
   - Mostrar al usuario la lista de commits (mensaje + archivos de cada uno) y proceder. Si el agrupamiento es ambiguo, preguntar; si es claro, ejecutar directamente.

4. **Ejecutar cada commit**
   - `git add <archivos específicos>` (nunca `git add .` / `-A` cuando hay varios grupos).
   - `git commit` con el mensaje (usar varios `-m` o heredoc para título + descripción).
   - Verificar con `git status` al final que no quedó nada sin commitear (salvo lo que se decidió dejar fuera).

## Formato del mensaje

```
<tipo>: <icono> <título corto>

<descripción larga opcional>
```

Ejemplo: `feat: ✨ added env example`

- **tipo**: tipo de Conventional Commits, en minúsculas.
- **icono**: el emoji de la tabla, un espacio después de `:`.
- **título**: corto (idealmente ≤ 72 caracteres en total), en minúsculas, en pasado (`added`, `fixed`, `updated`), sin punto final.
- **descripción** (opcional): separada por una línea en blanco. Explica el *qué* y el *por qué* cuando el título no basta (cambios grandes, decisiones no obvias, breaking changes). Puede usar viñetas. Omitirla en cambios triviales.
- Idioma: inglés por defecto, salvo que el repo ya use otro idioma o el usuario pida lo contrario.
- Breaking changes: añadir `!` tras el tipo (`feat!: 💥 ...`) y un pie `BREAKING CHANGE: ...` en la descripción.
- Scope opcional solo si el repo ya lo usa: `feat(auth): ✨ added login`.

## Tipos e iconos

| Tipo       | Icono | Cuándo                                              |
|------------|-------|-----------------------------------------------------|
| `feat`     | ✨    | Nueva funcionalidad                                 |
| `fix`      | 🐛    | Corrección de bug                                   |
| `docs`     | 📝    | Documentación (README, comentarios, guías)          |
| `style`    | 💄    | Formato/estilos que no cambian lógica               |
| `refactor` | ♻️    | Reestructura de código sin cambiar comportamiento   |
| `perf`     | ⚡️    | Mejora de rendimiento                               |
| `test`     | ✅    | Añadir o corregir tests                             |
| `build`    | 📦    | Sistema de build, dependencias, lockfiles           |
| `ci`       | 👷    | Configuración de CI/CD                              |
| `chore`    | 🔧    | Mantenimiento, config, tareas varias, `.gitignore`  |
| `revert`   | ⏪    | Revertir un commit anterior                         |
| `init`     | 🎉    | Commit inicial del repositorio (usa `chore` como tipo si se prefiere estricto) |

Si ningún tipo encaja, usar `chore`.

## Reglas

- No hacer `git push`, `--amend`, `rebase` ni `reset --hard` salvo que el usuario lo pida.
- No usar `--no-verify`; si un hook falla, arreglar la causa y crear un commit nuevo.
- No commitear secretos (`.env`, credenciales, llaves). Avisar al usuario si aparecen; `.env.example` sí es válido.
- No inventar cambios en el mensaje: describir únicamente lo que muestra el diff.
- Terminar mostrando `git log --oneline` de los commits creados.
