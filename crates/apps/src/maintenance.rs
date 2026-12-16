//! Mantenimiento de los gestores del sistema (MEJORAS E4): runtimes de Flatpak sin usar,
//! revisiones viejas de Snap y kernels antiguos de apt y dnf. Como la desinstalación, solo se
//! sugiere el comando: la aplicación nunca lo ejecuta.

use std::cmp::Ordering;

use crate::model::{App, Source};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MaintenanceKind {
    /// Runtimes y extensiones de Flatpak que ya no usa ninguna aplicación.
    FlatpakUnused,
    /// Revisiones desactivadas de Snap (guarda varias de cada snap).
    SnapRevisions,
    /// Kernels de apt que ya no son el más nuevo.
    AptKernels,
    /// Kernels de dnf que ya no son el más nuevo.
    DnfKernels,
}

impl MaintenanceKind {
    /// Comando para una terminal. Los de kernels dejan el que está en uso.
    pub fn command(self) -> &'static str {
        match self {
            Self::FlatpakUnused => "flatpak uninstall --unused",
            Self::SnapRevisions => {
                "snap list --all | awk '/disabled/{print $1, $3}' | \
                 while read name rev; do sudo snap remove \"$name\" --revision=\"$rev\"; done"
            }
            Self::AptKernels => "sudo apt autoremove --purge",
            Self::DnfKernels => "sudo dnf remove --oldinstallonly",
        }
    }

    /// Identificador estable, para claves de traducción (`maintenance-<id>`).
    pub fn id(self) -> &'static str {
        match self {
            Self::FlatpakUnused => "flatpak",
            Self::SnapRevisions => "snap",
            Self::AptKernels => "apt-kernels",
            Self::DnfKernels => "dnf-kernels",
        }
    }
}

/// Una tarea de mantenimiento que tiene sentido en este equipo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Maintenance {
    pub kind: MaintenanceKind,
    /// Kernels antiguos. `None` si no se sabe cuántos elementos hay (Flatpak, Snap).
    pub count: Option<usize>,
    /// Lo que ocupan, si se sabe.
    pub size: Option<u64>,
}

/// Las tareas que se pueden sugerir según lo instalado, en un orden fijo.
pub fn maintenance(apps: &[App]) -> Vec<Maintenance> {
    let has = |source| apps.iter().any(|app| app.source == source);
    let mut tasks = Vec::new();
    if has(Source::Flatpak) {
        tasks.push(Maintenance {
            kind: MaintenanceKind::FlatpakUnused,
            count: None,
            size: None,
        });
    }
    if has(Source::Snap) {
        tasks.push(Maintenance {
            kind: MaintenanceKind::SnapRevisions,
            count: None,
            size: None,
        });
    }
    let apt = apps
        .iter()
        .filter(|app| app.source == Source::Apt && is_apt_kernel(&app.name));
    tasks.extend(old_kernels(MaintenanceKind::AptKernels, apt.collect()));
    // Fedora instala el kernel como `kernel-core`; otras, como `kernel`.
    let dnf: Vec<_> = apps.iter().filter(|a| a.source == Source::Dnf).collect();
    let name = if dnf.iter().any(|app| app.name == "kernel-core") {
        "kernel-core"
    } else {
        "kernel"
    };
    let dnf = dnf.into_iter().filter(|app| app.name == name).collect();
    tasks.extend(old_kernels(MaintenanceKind::DnfKernels, dnf));
    tasks
}

/// `linux-image-6.8.0-45-generic`, pero no el metapaquete `linux-image-generic`.
fn is_apt_kernel(name: &str) -> bool {
    name.strip_prefix("linux-image-")
        .and_then(|rest| rest.chars().next())
        .is_some_and(|c| c.is_ascii_digit())
}

/// Todos menos el más nuevo, si hay más de uno.
fn old_kernels(kind: MaintenanceKind, mut kernels: Vec<&App>) -> Option<Maintenance> {
    if kernels.len() < 2 {
        return None;
    }
    // apt pone la versión en el nombre del paquete; dnf, en `version`.
    let key = |app: &App| format!("{} {}", app.name, app.version);
    kernels.sort_by(|a, b| compare_versions(&key(a), &key(b)));
    kernels.pop();
    let sizes: Option<Vec<u64>> = kernels.iter().map(|app| app.size).collect();
    Some(Maintenance {
        kind,
        count: Some(kernels.len()),
        size: sizes.map(|sizes| sizes.iter().sum()),
    })
}

/// Compara versiones por trozos: los números como números (`6.10` va después de `6.9`).
pub(crate) fn compare_versions(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let number = |chars: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut digits = String::new();
                    while let Some(c) = chars.peek().copied().filter(char::is_ascii_digit) {
                        digits.push(c);
                        chars.next();
                    }
                    let trimmed = digits.trim_start_matches('0').to_owned();
                    (trimmed.len(), trimmed)
                };
                let order = number(&mut a).cmp(&number(&mut b));
                if order != Ordering::Equal {
                    return order;
                }
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(&y);
                }
                a.next();
                b.next();
            }
        }
    }
}
