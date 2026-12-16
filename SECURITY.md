# Política de seguridad

MiDiskScope borra archivos y, para algunas reglas de limpieza, se ejecuta con privilegios elevados, así que los fallos de seguridad importan.

## Versiones con soporte

Solo la última versión publicada (mientras sea `0.x`, la última `0.x`) y la rama `main`.

## Cómo informar de un fallo

**No abras un issue público.** Usa los avisos privados de GitHub: pestaña *Security* del repositorio → *Report a vulnerability*. Indica la versión, el sistema operativo, los pasos para reproducirlo y su impacto. Se responde lo antes posible y se coordina la publicación del arreglo contigo.

## Modelo de amenazas

- **Rutas protegidas.** Todo borrado pasa por `midiskscope-cleaner`, que rechaza las rutas de `ProtectedPaths` (la raíz, las carpetas del sistema, el home de cada usuario y los puntos de montaje). Ninguna vista borra por su cuenta.
- **Auxiliar elevado.** `midiskscope-helper` se ejecuta con `pkexec` (Linux) o UAC (Windows) y solo acepta identificadores de un conjunto cerrado de operaciones (`AdminTask`), nunca rutas ni comandos. Lo que borra lo decide su propio código.
- **Nunca desinstala.** En Linux la app solo muestra el comando para que lo copies; en Windows solo abre el desinstalador del registro. No ejecuta gestores de paquetes con privilegios.
- **Docker y Node.** Solo se borra tras confirmar un plan, sin forzar; las cachés solo con el comando oficial de cada herramienta.
- **Sin red ni telemetría.** La aplicación no envía datos a ningún servidor.
- **Fuera de alcance:** un atacante que ya ejecuta código como tu usuario o como administrador en el equipo.

Las dependencias se revisan en CI con `cargo-deny` (licencias y avisos de RustSec) y Dependabot.
