//! Discos virtuales de Docker Desktop y de WSL en Windows (MEJORAS E6). Crecen al usarse y no
//! se reducen solos al borrar imágenes: solo se muestran, con cómo compactarlos.

use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VirtualDiskKind {
    /// Los datos de Docker Desktop: imágenes, contenedores, volúmenes y caché.
    DockerDesktop,
    /// Una distribución de WSL.
    Wsl,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VirtualDisk {
    pub kind: VirtualDiskKind,
    pub path: PathBuf,
    /// Lo que ocupa el archivo en disco.
    pub size: u64,
}

impl VirtualDisk {
    /// Pasos para compactarlo en PowerShell como administrador, con Hyper-V
    /// (`Optimize-VHD`). Antes hay que parar WSL y Docker Desktop.
    pub fn compact_command(&self) -> String {
        format!(
            "wsl --shutdown; Optimize-VHD -Path \"{}\" -Mode Full",
            self.path.display()
        )
    }
}

/// Discos de Docker Desktop y de WSL bajo `local_app_data` (`%LOCALAPPDATA%`), de mayor a
/// menor. Las distribuciones importadas a mano con `wsl --import` pueden estar en cualquier
/// carpeta y no se buscan.
pub fn find_virtual_disks(local_app_data: &Path) -> Vec<VirtualDisk> {
    let mut disks = Vec::new();
    let mut add = |kind, path: PathBuf| {
        if let Ok(metadata) = fs::metadata(&path) {
            if metadata.is_file() {
                disks.push(VirtualDisk {
                    kind,
                    size: metadata.len(),
                    path,
                });
            }
        }
    };
    let docker = local_app_data.join("Docker/wsl");
    // Docker Desktop 4.30 y posteriores, y los anteriores.
    add(
        VirtualDiskKind::DockerDesktop,
        docker.join("disk/docker_data.vhdx"),
    );
    add(
        VirtualDiskKind::DockerDesktop,
        docker.join("data/ext4.vhdx"),
    );
    // Distribuciones de la Microsoft Store y las que instala `wsl --install` desde WSL 2.4.
    let store = subfolders(&local_app_data.join("Packages")).map(|p| p.join("LocalState"));
    let wsl = subfolders(&local_app_data.join("wsl"));
    for folder in store.chain(wsl) {
        add(VirtualDiskKind::Wsl, folder.join("ext4.vhdx"));
    }
    disks.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.path.cmp(&b.path)));
    disks
}

fn subfolders(dir: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
}

/// Los de este equipo: solo en Windows.
pub fn system_virtual_disks() -> Vec<VirtualDisk> {
    if !cfg!(windows) {
        return Vec::new();
    }
    std::env::var_os("LOCALAPPDATA")
        .map(|dir| find_virtual_disks(Path::new(&dir)))
        .unwrap_or_default()
}
