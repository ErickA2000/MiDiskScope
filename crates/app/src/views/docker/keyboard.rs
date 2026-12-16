//! Teclado en las tablas de Docker: fila activa con ↑ ↓ y `Espacio` para marcarla
//! (DISENO.md §7).

use gpui_kit::Context;

use super::table::target;
use super::DockerView;
use crate::views::step_cursor;

impl DockerView {
    pub(crate) fn move_cursor(&mut self, delta: isize, cx: &mut Context<Self>) {
        self.cursor = step_cursor(self.cursor, delta, self.rows.len());
        cx.notify();
    }

    /// Marca o desmarca la fila activa si se puede borrar.
    pub(crate) fn toggle_cursor(&mut self, cx: &mut Context<Self>) {
        let Some(snapshot) = self.snapshot(cx) else {
            return;
        };
        if self.state.read(cx).docker.removing.is_some() {
            return;
        }
        let Some(&index) = self.cursor.and_then(|cursor| self.rows.get(cursor)) else {
            return;
        };
        let Some((target, None)) = target(&snapshot, self.tab, index, cx) else {
            return; // en uso o sin nada que marcar
        };
        self.state.update(cx, |state, cx| {
            let selected = state.docker.is_selected(&target);
            state.set_docker_selected(target, !selected, cx);
        });
    }
}
