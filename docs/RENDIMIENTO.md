# Rendimiento

Objetivos de `DISENO.md` §10 y lo que se ha medido. Los números son de un contenedor Linux
(x86_64, disco virtual) y de una compilación `--release`; sirven para detectar regresiones, no
como garantía en otro equipo. **Fecha de las medidas: 2026-12-16.**

| Objetivo | Resultado | Estado |
|---|---|---|
| Memoria: menos de 300 MiB con 1 millón de nodos | 70 MiB el árbol sintético (73 bytes por nodo); escaneo real de `/` (343 mil entradas): 55 MiB de memoria residente del proceso entero, es decir, unos 160 MiB por millón | Cumplido |
| Repintado del escaneo: 4 veces por segundo como máximo | El escáner avisa del progreso cada 250 ms (`PROGRESS_INTERVAL`) y la interfaz solo se repinta al recibir un aviso | Cumplido |
| Arranque hasta ventana visible: menos de 500 ms | 150–165 ms (6 arranques seguidos); 646 ms el primero, con el disco en frío | Cumplido con renderizado por software; falta Windows |
| Treemap con 2.000 rectángulos a 60 fps | El cálculo del treemap cuesta 1,3 ms (compilación de depuración); los fotogramas no se han medido | **Pendiente**: hace falta una GPU real |

## Cómo se mide

### Escáner y árbol (D1)

```sh
cargo bench -p midiskscope-scanner --bench scanner            # completo
cargo bench -p midiskscope-scanner --bench scanner -- --quick # rápido
```

`crates/scanner/benches/scanner.rs` tiene tres grupos:

- `tree/build_1m_nodes`: construye un árbol sintético de un millón de nodos sin tocar el disco
  (74 ms, 13 millones de nodos por segundo) y **falla si ocupa más de 300 MiB**.
- `scan/disk_10k_files`: escanea 10.000 archivos reales generados en una carpeta temporal
  (7,8 ms).
- `rescan/one_folder_of_10k_files`: vuelve a recorrer una sola carpeta de 100 archivos de ese
  árbol (2,3 ms; ver D3).

El flujo `.github/workflows/bench.yml` lo ejecuta una vez por semana y a mano, y guarda el
resultado como artefacto. No forma parte de la CI normal porque tarda y depende de la máquina.

Un escaneo real, con la CLI en modo release:

```sh
cargo build --release -p midiskscope-cli
midiskscope-cli scan / --json --top 1   # "seconds" es el tiempo; la memoria, con /usr/bin/time -v
```

`/` en este contenedor: 52.180 carpetas y 291.147 archivos en 5,2 s con el disco en frío; `/usr`
(94 mil entradas) en 0,6 s.

### Arranque y fotogramas (D2)

La aplicación anota en su registro cuánto tarda en pintar la primera ventana desde que arranca el
proceso:

```
$XDG_DATA_HOME/midiskscope/midiskscope.log   # Linux; en Windows, %LOCALAPPDATA%\midiskscope
... INFO rendimiento: ventana visible en 154 ms
```

Para medirlo sin pantalla: `xvfb-run -s "-screen 0 1400x900x24" target/release/midiskscope` con
`mesa-vulkan-drivers` instalado (Vulkan por software). Esa medida es un techo: una GPU real no
tarda más. Para medir en Windows hace falta B1.

El treemap se calcula una sola vez por cambio de datos o de tamaño, no por fotograma (`layout_treemap`
guarda el resultado por revisión, carpeta y tamaño) y, durante un escaneo, como mucho cuatro
veces por segundo. Su cálculo con el máximo de 2.000 rectángulos lo cubre el test
`layout_of_the_maximum_number_of_cells_is_cheap` (1,3 ms en depuración). Lo que **no** se ha
medido es el pintado de esos rectángulos en una GPU real: queda para cuando haya un equipo con
pantalla (B1 en Windows) y se anota aquí.
