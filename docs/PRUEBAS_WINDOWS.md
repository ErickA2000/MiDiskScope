# PRUEBAS_WINDOWS.md — Prueba manual en Windows (B1)

Lista de comprobación para ejecutar en **Windows 10 y Windows 11** antes de publicar `v0.1.0`. Nada de lo específico de Windows se ha ejecutado nunca fuera de CI (compila y pasa clippy, pero no corre): el escaneo NTFS por MFT, el interruptor de Ajustes, el desinstalador del registro y la elevación con UAC.

**Estado: sin ejecutar.** Cada fallo que salga se añade a `MEJORAS.md` como punto nuevo.

Anota en cada fila: ✅ / ❌ y la versión de Windows. Usa un equipo o una máquina virtual con una unidad NTFS con datos reales y una copia de seguridad a mano.

## 1. Instalación

| # | Comprobación | W10 | W11 |
|---|---|---|---|
| 1.1 | Instalar con el `.exe` NSIS (idioma es-ES y en-US): se instala, crea acceso directo y abre. | | |
| 1.2 | Instalar con el `.msi`: igual que arriba. | | |
| 1.3 | SmartScreen avisa de editor desconocido (esperado, ver «Firma en Windows» en `EMPAQUETADO.md`) y se puede continuar. | | |
| 1.4 | `midiskscope.exe`, `midiskscope-helper.exe` y `midiskscope-cli.exe` están en la carpeta de instalación. | | |
| 1.5 | La ventana abre con el logo en la barra de tareas y el tema sigue al del sistema. | | |

## 2. Escaneo

| # | Comprobación | W10 | W11 |
|---|---|---|---|
| 2.1 | Escanear una carpeta normal (Documentos): termina y los totales cuadran con el Explorador de archivos. | | |
| 2.2 | Escanear `C:\` **sin** administrador: termina, con «sin permiso» en las carpetas protegidas. | | |
| 2.3 | Escanear `C:\` **como administrador**: termina y no hay más elementos sin leer de lo razonable. | | |
| 2.4 | Ajustes → «Escaneo rápido de NTFS» activado, **sin** administrador: escaneo normal y aviso «abre MiDiskScope como administrador» en la barra de estado (B2). | | |
| 2.5 | Ídem **con** administrador: usa la MFT, es claramente más rápido y el total coincide (±1 %) con el escaneo normal. | | |
| 2.6 | Escaneo rápido en una carpeta que no es una unidad entera, y en una unidad no NTFS (USB exFAT): escaneo normal con su aviso. | | |
| 2.7 | Cancelar a mitad (`Esc`) con el escaneo rápido: el estado queda «cancelado». | | |
| 2.8 | `midiskscope-cli scan C:\ --fast-ntfs` en terminal normal y en terminal de administrador: la primera escribe la nota por stderr. | | |

## 3. Limpieza y elevación

| # | Comprobación | W10 | W11 |
|---|---|---|---|
| 3.1 | Limpieza → analizar: aparecen las reglas de Windows (temporales, caché de miniaturas…). | | |
| 3.2 | Ejecutar una regla que no pide administrador: borra y suma a «liberado». | | |
| 3.3 | Ejecutar una regla que pide administrador: aparece el aviso de UAC, al aceptar borra; al rechazar, no borra y la app no se rompe. | | |
| 3.4 | Mover a la papelera desde Explorar: el archivo está en la Papelera de Windows y se puede restaurar. | | |
| 3.5 | Las rutas protegidas (`C:\`, `C:\Windows`, el perfil del usuario) no se pueden borrar desde ninguna vista. | | |

## 4. Aplicaciones, Docker y Node

| # | Comprobación | W10 | W11 |
|---|---|---|---|
| 4.1 | Apps: lista las aplicaciones instaladas con tamaño y editor razonables. | | |
| 4.2 | «Desinstalar» solo abre el desinstalador del registro (`UninstallString`); la app no desinstala nada por sí misma. Probar con una aplicación inofensiva. | | |
| 4.3 | Docker sin Docker Desktop: la vista degrada con elegancia. Con Docker Desktop: lista y borra con confirmación. | | |
| 4.4 | Node: busca `node_modules` y `target/`; borrarlos pasa por la confirmación. | | |

## 5. Desinstalar MiDiskScope

| # | Comprobación | W10 | W11 |
|---|---|---|---|
| 5.1 | Desinstalar desde «Aplicaciones instaladas» (NSIS y MSI): se quitan los binarios y el acceso directo. | | |
| 5.2 | Los ajustes y el historial (`%APPDATA%`) se quedan o se quitan según lo documentado. | | |

## Cuándo está completa

Cuando todas las filas tengan resultado en W10 y W11 y cada ❌ tenga su punto en `MEJORAS.md`. Entonces se marca B1 como hecho.
