use std::path::PathBuf;

use sysinfo::Disks;

/// Unidad o volumen montado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drive {
    /// Etiqueta en Windows, dispositivo en Linux (`nvme0n1p2`).
    pub name: String,
    pub mount_point: PathBuf,
    pub file_system: String,
    pub total: u64,
    pub available: u64,
    pub removable: bool,
}

impl Drive {
    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.available)
    }

    /// Porcentaje usado, de 0 a 100.
    pub fn used_percent(&self) -> f32 {
        if self.total == 0 {
            0.
        } else {
            (self.used() as f64 / self.total as f64 * 100.) as f32
        }
    }
}

/// Unidades con espacio propio: sin sistemas de archivos virtuales, imágenes ni particiones de arranque.
pub fn list_drives() -> Vec<Drive> {
    let disks = match Disks::new_with_refreshed_list() {
        Ok(disks) => disks,
        Err(error) => {
            tracing::warn!(%error, "no se pudo obtener la lista de unidades");
            return Vec::new();
        }
    };
    let drives = disks.iter().map(|disk| Drive {
        name: short_name(&disk.name().to_string_lossy()),
        mount_point: disk.mount_point().to_owned(),
        file_system: disk.file_system().to_string_lossy().into_owned(),
        total: disk.total_space(),
        available: disk.available_space(),
        removable: disk.is_removable(),
    });
    relevant(drives.collect())
}

fn short_name(name: &str) -> String {
    name.strip_prefix("/dev/").unwrap_or(name).to_owned()
}

fn relevant(mut drives: Vec<Drive>) -> Vec<Drive> {
    const VIRTUAL: [&str; 8] = [
        "squashfs", "overlay", "tmpfs", "devtmpfs", "efivarfs", "ramfs", "iso9660", "erofs",
    ];
    drives.retain(|drive| {
        drive.total > 0
            && !VIRTUAL.contains(&drive.file_system.as_str())
            && !drive.file_system.starts_with("fuse.portal")
            && !["/boot", "/snap", "/var/snap", "/efi"]
                .iter()
                .any(|path| drive.mount_point.starts_with(path))
    });
    // Un mismo dispositivo montado varias veces (bind, subvolúmenes) cuenta una vez: la ruta más corta.
    drives.sort_by_key(|drive| {
        (
            drive.mount_point.as_os_str().len(),
            drive.mount_point.clone(),
        )
    });
    let mut seen = std::collections::HashSet::new();
    drives.retain(|drive| cfg!(windows) || seen.insert(drive.name.clone()));
    drives
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drive(name: &str, mount_point: &str, file_system: &str) -> Drive {
        Drive {
            name: name.into(),
            mount_point: mount_point.into(),
            file_system: file_system.into(),
            total: 100,
            available: 25,
            removable: false,
        }
    }

    #[test]
    #[cfg(not(windows))]
    fn hides_virtual_boot_and_repeated_mounts() {
        let drives = relevant(vec![
            drive("sda1", "/var/lib/algo", "ext4"),
            drive("loop0", "/snap/core", "squashfs"),
            drive("nvme0n1p1", "/boot/efi", "vfat"),
            drive("sda1", "/", "ext4"),
            drive("sdb1", "/media/ana/USB", "exfat"),
        ]);
        let mounts: Vec<_> = drives.iter().map(|d| d.mount_point.to_str()).collect();
        assert_eq!(mounts, [Some("/"), Some("/media/ana/USB")]);
    }

    #[test]
    fn used_percent_handles_empty_drives() {
        let mut drive = drive("sda1", "/", "ext4");
        assert_eq!(drive.used_percent(), 75.);
        drive.total = 0;
        drive.available = 0;
        assert_eq!(drive.used_percent(), 0.);
    }
}
