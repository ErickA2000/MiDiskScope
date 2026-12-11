# NOTAS_GPUI.md

Versiones usadas, vía elegida y diferencias de API encontradas.

## Vía elegida

`gpui-kit` (vía 1 de `PLANIFICACION.md` §3.2). No añadir `gpui`, `gpui_platform` ni `gpui-component` por separado.

## Versiones

| Crate | Versión |
|---|---|
| gpui-kit | 0.13.0 (fijada con `=`) |
| gpui-component, gpui-base, gpui-kit-assets | 0.13.0 |
| gpui (publicado como `gpui-pre`) | 0.3.16 |
| gpui_platform (publicado como `gpui-pre-platform`) | 0.3.16 |

Comprobación de duplicados: `cargo tree -d --depth 0 --prefix none | grep '^gpui'` no debe mostrar nada.
gpui-kit activa `wayland` y `font-kit` siempre; `x11` viene en sus features por defecto.

## Diferencias de API

- Todo se importa desde `gpui_kit::*`; los componentes, desde `gpui_kit::component`.
- `cx.open_window` y `gpui_kit::open_window` devuelven un `Task`, no un `Result`: el error llega al esperarlo.
- `gpui_kit::open_window` ya envuelve la vista en `Root`, necesario para tabulación, diálogos y avisos.
- Las acciones se declaran con `gpui_kit::actions!`; la macro de GPUI no resuelve a través de gpui-kit.
- Solo se embeben los iconos por defecto. Los demás se declaran con `icon_assets!` en `crates/app/src/assets.rs`.
- Con `WindowOptions` por defecto se piden decoraciones del servidor. Como la barra de título es propia, se pide `WindowDecorations::Client`.
- Los colores propios se cargan como `ThemeConfig` (JSON) en `Theme::light_theme` y `dark_theme`. Los tokens sin equivalente directo están en `theme::DesignTokens`.
- No fijar `font.size` en el tema para cambiar el texto base: escala los `rem` de todos los componentes. El tamaño de 13 px se aplica en `Shell`.
- Los atajos con contexto solo llegan si el foco está dentro de ese contexto: `Shell` toma el foco al crearse.
- Intro en un `Dialog` lanza `Confirm` y lo cierra: para que no confirme, `on_ok(|..| false)`.
- `open_dialog` y `push_notification` hacen panic sin `Root`: en los tests hay que crear la ventana con él.
- Las variantes `danger` y `custom` de `Button` no pintan el fondo sólido; para que lo sea hay que añadir `.bg(color)`.
- `role()` exige un elemento con `id`. No existe `flex_grow_2/3`: para columnas proporcionales, `grid` con `col_span`.
