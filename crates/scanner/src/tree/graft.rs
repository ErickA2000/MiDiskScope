//! Sustituir lo que cuelga de una carpeta por el contenido de otro árbol: el reescaneo de una
//! sola carpeta (MEJORAS D3).

use super::{Node, NodeId, NodeKind, Tree};

impl Tree {
    /// Cambia el contenido de la carpeta `at` por el de `sub`, un árbol cuya raíz es esa misma
    /// carpeta. Los totales de `at` y de sus ancestros se recalculan, y los problemas de lectura
    /// de la carpeta se sustituyen por los de `sub`.
    ///
    /// Los `NodeId` de lo que había dentro dejan de ser válidos. Devuelve `false`, sin tocar
    /// nada, si `at` no es una carpeta viva.
    pub fn replace_contents(&mut self, at: NodeId, sub: &Tree) -> bool {
        if self.node(at).removed || !self.node(at).is_dir() {
            return false;
        }
        let folder = self.path(at);
        let old: Vec<_> = self.children(at).collect();
        for child in old {
            self.remove(child);
        }
        let before = self.issues.len();
        self.issues.retain(|issue| !issue.path.starts_with(&folder));
        let dropped = (before - self.issues.len()) as u64;
        self.issue_count = self.issue_count.saturating_sub(dropped);

        self.nodes[at.index()].modified = sub.nodes[0].modified;
        // Los padres preceden a los hijos: al llegar a un nodo su carpeta ya está en `placed`.
        let mut placed: Vec<Option<NodeId>> = vec![None; sub.nodes.len()];
        placed[0] = Some(at);
        for (index, source) in sub.nodes.iter().enumerate().skip(1) {
            let Some(parent) = placed[source.parent as usize].filter(|_| !source.removed) else {
                continue;
            };
            let mut node = Node::new(source.kind);
            node.modified = source.modified;
            node.category = source.category;
            if source.kind != NodeKind::Dir {
                // Las carpetas suman lo que se les añade debajo.
                node.size = source.size;
                node.disk = source.disk;
                node.files = source.files;
            }
            let name = sub.name(NodeId(index as u32));
            placed[index] = self.push(parent, name, node);
        }
        for issue in &sub.issues {
            self.add_issue(issue.path.clone(), issue.message.clone());
        }
        self.issue_count += sub.issue_count - sub.issues.len() as u64;
        true
    }
}
