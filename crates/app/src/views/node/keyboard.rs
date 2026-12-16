//! Teclado en la tabla de proyectos: fila activa con ↑ ↓, `Espacio` para marcarla y
//! `Ctrl+C` para copiar su ruta (DISENO.md §7).

use gpui_kit::{ClipboardItem, Context};
use midiskscope_node::Project;

use super::{NodeTab, NodeView};
use crate::views::step_cursor;

impl NodeView {
    /// Proyecto de la fila activa, si se ve.
    pub(crate) fn cursor_project(&self, cx: &Context<Self>) -> Option<Project> {
        if self.tab != NodeTab::Projects {
            return None;
        }
        let index = *self.visible(cx).get(self.cursor?)?;
        self.state.read(cx).node.projects.get(index).cloned()
    }

    pub(crate) fn move_cursor(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.tab != NodeTab::Projects {
            return;
        }
        self.cursor = step_cursor(self.cursor, delta, self.visible(cx).len());
        cx.notify();
    }

    /// Marca o desmarca la fila activa.
    pub(crate) fn toggle_cursor(&mut self, cx: &mut Context<Self>) {
        let Some(project) = self.cursor_project(cx) else {
            return;
        };
        let path = project.build_dir();
        self.state.update(cx, |state, cx| {
            let selected = state.node.is_selected(&path);
            state.set_node_selected(path, !selected, cx);
        });
    }

    /// Copia la ruta del proyecto de la fila activa.
    pub(crate) fn copy_cursor_path(&mut self, cx: &mut Context<Self>) {
        if let Some(project) = self.cursor_project(cx) {
            let text = project.path.display().to_string();
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }
}
