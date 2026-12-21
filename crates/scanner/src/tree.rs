use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use midiskscope_core::Category;

mod graft;

/// Posición de un nodo en su árbol. Solo es válida para el árbol que lo creó.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(u32);

impl NodeId {
    pub const ROOT: Self = Self(0);
    const NONE: u32 = u32::MAX;

    fn index(self) -> usize {
        self.0 as usize
    }

    fn from_link(link: u32) -> Option<Self> {
        (link != Self::NONE).then_some(Self(link))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum NodeKind {
    Dir,
    File,
    /// Enlaces simbólicos, sockets… Se muestran, pero no se siguen.
    Special,
}

/// Archivo o carpeta. Los totales de una carpeta incluyen todo su contenido.
#[derive(Debug)]
pub struct Node {
    /// Posición de su nombre en `Tree::names`.
    name_start: u32,
    name_len: u16,
    /// Tamaño lógico. Un hard link repetido cuenta 0.
    pub size: u64,
    /// Espacio asignado en disco.
    pub disk: u64,
    /// Última modificación en segundos desde la época Unix; 0 si no se conoce.
    pub modified: i64,
    parent: u32,
    first_child: u32,
    next_sibling: u32,
    /// Número de archivos.
    pub files: u32,
    pub kind: NodeKind,
    /// En una carpeta, la categoría de su hijo más pesado.
    pub category: Category,
    removed: bool,
}

impl Node {
    pub fn new(kind: NodeKind) -> Self {
        Self {
            name_start: 0,
            name_len: 0,
            size: 0,
            disk: 0,
            modified: 0,
            parent: NodeId::NONE,
            first_child: NodeId::NONE,
            next_sibling: NodeId::NONE,
            files: u32::from(kind == NodeKind::File),
            kind,
            category: Category::Other,
            removed: false,
        }
    }

    pub fn is_dir(&self) -> bool {
        self.kind == NodeKind::Dir
    }

    pub fn parent(&self) -> Option<NodeId> {
        NodeId::from_link(self.parent)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CategoryTotal {
    pub size: u64,
    pub files: u64,
}

/// Carpeta o archivo que no se pudo leer.
#[derive(Clone, Debug)]
pub struct ScanIssue {
    pub path: PathBuf,
    pub message: String,
}

/// Árbol de tamaños en arena. Los padres preceden siempre a sus hijos.
#[derive(Debug)]
pub struct Tree {
    root: PathBuf,
    nodes: Vec<Node>,
    /// Nombres de todos los nodos seguidos. En un solo bloque ocupan menos y, al soltar el
    /// árbol, la memoria vuelve al sistema en vez de quedar fragmentada.
    names: Vec<u8>,
    categories: [CategoryTotal; Category::COUNT],
    dirs: u64,
    issues: Vec<ScanIssue>,
    issue_count: u64,
}

impl Tree {
    const MAX_ISSUES: usize = 1000;

    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        let name = root.file_name().unwrap_or(root.as_os_str()).to_owned();
        let mut tree = Self {
            nodes: Vec::new(),
            names: Vec::new(),
            root,
            categories: Default::default(),
            dirs: 0,
            issues: Vec::new(),
            issue_count: 0,
        };
        let mut node = Node::new(NodeKind::Dir);
        tree.set_name(&mut node, &name);
        tree.nodes.push(node);
        tree
    }

    /// `None` si el nombre no cabe: pasa de 64 KiB o la suma de todos pasa de 4 GiB.
    fn set_name(&mut self, node: &mut Node, name: &OsStr) -> Option<()> {
        let bytes = name.as_encoded_bytes();
        node.name_start = u32::try_from(self.names.len()).ok()?;
        node.name_len = u16::try_from(bytes.len()).ok()?;
        self.names.extend_from_slice(bytes);
        Some(())
    }

    pub fn name(&self, id: NodeId) -> &OsStr {
        let node = self.node(id);
        let start = node.name_start as usize;
        let bytes = &self.names[start..start + usize::from(node.name_len)];
        // SAFETY: `set_name`, lo único que escribe en `names`, copia enteros los bytes de un
        // `OsStr`, y cada nodo lee exactamente el tramo que escribió.
        unsafe { OsStr::from_encoded_bytes_unchecked(bytes) }
    }

    /// Nombre para mostrar; lo que no sea Unicode se sustituye.
    pub fn display_name(&self, id: NodeId) -> String {
        self.name(id).to_string_lossy().into_owned()
    }

    /// Carpeta escaneada.
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.index()]
    }

    pub fn root_node_mut(&mut self) -> &mut Node {
        &mut self.nodes[0]
    }

    pub fn is_removed(&self, id: NodeId) -> bool {
        self.node(id).removed
    }

    /// Nodos vivos, la raíz incluida.
    pub fn iter(&self) -> impl Iterator<Item = (NodeId, &Node)> {
        self.nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| !node.removed)
            .map(|(index, node)| (NodeId(index as u32), node))
    }

    /// Carpetas, sin contar la raíz.
    pub fn dir_count(&self) -> u64 {
        self.dirs
    }

    pub fn category(&self, category: Category) -> CategoryTotal {
        self.categories[category.index()]
    }

    /// Primeros problemas de lectura; el total está en [`Tree::issue_count`].
    pub fn issues(&self) -> &[ScanIssue] {
        &self.issues
    }

    pub fn issue_count(&self) -> u64 {
        self.issue_count
    }

    pub fn add_issue(&mut self, path: PathBuf, message: String) {
        self.issue_count += 1;
        if self.issues.len() < Self::MAX_ISSUES {
            self.issues.push(ScanIssue { path, message });
        }
    }

    /// Añade `node` bajo `parent` y suma sus totales a todos sus ancestros.
    ///
    /// Devuelve `None` si no caben más nodos o nombres.
    pub fn push(&mut self, parent: NodeId, name: &OsStr, mut node: Node) -> Option<NodeId> {
        let id = u32::try_from(self.nodes.len())
            .ok()
            .filter(|id| *id != NodeId::NONE)?;
        self.set_name(&mut node, name)?;
        match node.kind {
            NodeKind::Dir => self.dirs += 1,
            _ => {
                let total = &mut self.categories[node.category.index()];
                total.size += node.size;
                total.files += u64::from(node.files);
            }
        }
        let (size, disk, files) = (node.size, node.disk, node.files);
        node.parent = parent.0;
        node.next_sibling = self.nodes[parent.index()].first_child;
        self.nodes[parent.index()].first_child = id;
        self.nodes.push(node);

        let mut ancestor = Some(parent);
        while let Some(current) = ancestor {
            let node = &mut self.nodes[current.index()];
            node.size += size;
            node.disk += disk;
            node.files += files;
            ancestor = node.parent();
        }
        Some(NodeId(id))
    }

    /// Memoria que ocupa el árbol: nodos, nombres y problemas guardados. Es la reservada, no la
    /// usada; tras [`Tree::shrink_to_fit`] son casi iguales.
    pub fn memory_bytes(&self) -> usize {
        let issues: usize = self
            .issues
            .iter()
            .map(|issue| {
                std::mem::size_of::<ScanIssue>()
                    + issue.path.as_os_str().len()
                    + issue.message.capacity()
            })
            .sum();
        self.nodes.capacity() * std::mem::size_of::<Node>() + self.names.capacity() + issues
    }

    /// Devuelve la memoria reservada de más mientras crecía.
    pub fn shrink_to_fit(&mut self) {
        self.nodes.shrink_to_fit();
        self.names.shrink_to_fit();
    }

    /// Hijos directos, sin orden definido.
    pub fn children(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        let mut next = NodeId::from_link(self.node(id).first_child);
        std::iter::from_fn(move || {
            let current = next?;
            next = NodeId::from_link(self.node(current).next_sibling);
            Some(current)
        })
    }

    /// Hijos directos de mayor a menor tamaño; a igual tamaño, por nombre.
    pub fn children_by_size(&self, id: NodeId) -> Vec<NodeId> {
        let mut children: Vec<_> = self.children(id).collect();
        children.sort_unstable_by(|a, b| {
            let size = |id: &NodeId| self.node(*id).size;
            size(b)
                .cmp(&size(a))
                .then_with(|| self.name(*a).cmp(self.name(*b)))
        });
        children
    }

    /// De `id` hacia la raíz, ambos incluidos.
    pub fn ancestors(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        std::iter::successors(Some(id), |id| self.node(*id).parent())
    }

    pub fn path(&self, id: NodeId) -> PathBuf {
        let mut names: Vec<_> = self.ancestors(id).collect();
        names.pop(); // la raíz ya está en `self.root`
        let mut path = self.root.clone();
        path.extend(names.into_iter().rev().map(|id| self.name(id)));
        path
    }

    /// Nodo de una ruta dentro del árbol.
    pub fn find(&self, path: &Path) -> Option<NodeId> {
        let relative = path.strip_prefix(&self.root).ok()?;
        relative.components().try_fold(NodeId::ROOT, |id, part| {
            self.children(id)
                .find(|child| self.name(*child) == part.as_os_str())
        })
    }

    /// Quita `id` y su contenido, y resta sus totales. La raíz no se puede quitar.
    pub fn remove(&mut self, id: NodeId) -> bool {
        if self.node(id).removed {
            return false;
        }
        let Some(parent) = self.node(id).parent() else {
            return false;
        };
        let next = self.node(id).next_sibling;
        if self.node(parent).first_child == id.0 {
            self.nodes[parent.index()].first_child = next;
        } else {
            let previous = self
                .children(parent)
                .find(|child| self.node(*child).next_sibling == id.0);
            let Some(previous) = previous else {
                return false;
            };
            self.nodes[previous.index()].next_sibling = next;
        }

        let (size, disk, files) = {
            let node = self.node(id);
            (node.size, node.disk, node.files)
        };
        let ancestors: Vec<_> = self.ancestors(parent).collect();
        for ancestor in ancestors {
            let node = &mut self.nodes[ancestor.index()];
            node.size -= size;
            node.disk -= disk;
            node.files -= files;
        }

        let mut pending = vec![id];
        while let Some(current) = pending.pop() {
            pending.extend(self.children(current));
            let node = &mut self.nodes[current.index()];
            node.removed = true;
            match node.kind {
                NodeKind::Dir => self.dirs -= 1,
                _ => {
                    let total = &mut self.categories[node.category.index()];
                    total.size -= node.size;
                    total.files -= u64::from(node.files);
                }
            }
        }
        true
    }

    /// Recalcula la categoría de cada carpeta: la de su hijo más pesado.
    pub fn refresh_dir_categories(&mut self) {
        let mut heaviest = vec![0u64; self.nodes.len()];
        for index in (1..self.nodes.len()).rev() {
            let node = &self.nodes[index];
            let (size, category, parent) = (node.size, node.category, node.parent as usize);
            if !node.removed && size > heaviest[parent] {
                heaviest[parent] = size;
                self.nodes[parent].category = category;
            }
        }
    }
}

/// Árbol compartido: el escáner lo llena mientras la interfaz lo lee.
#[derive(Clone, Debug)]
pub struct SharedTree(Arc<RwLock<Tree>>);

impl SharedTree {
    pub fn new(tree: Tree) -> Self {
        Self(Arc::new(RwLock::new(tree)))
    }

    pub fn read(&self) -> RwLockReadGuard<'_, Tree> {
        self.0.read().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn write(&self) -> RwLockWriteGuard<'_, Tree> {
        self.0.write().unwrap_or_else(PoisonError::into_inner)
    }
}
