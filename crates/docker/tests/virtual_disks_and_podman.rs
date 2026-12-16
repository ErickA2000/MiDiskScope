//! Discos virtuales de Docker Desktop y WSL (E6) y detección de Podman.

use std::fs;
use std::path::{Path, PathBuf};

use midiskscope_docker::{
    find_virtual_disks, podman_sockets, Daemon, VirtualDisk, VirtualDiskKind,
};

fn file(root: &Path, relative: &str, bytes: usize) -> PathBuf {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, vec![0u8; bytes]).unwrap();
    path
}

#[test]
fn an_empty_local_app_data_has_no_disks() {
    let dir = tempfile::tempdir().unwrap();
    assert!(find_virtual_disks(dir.path()).is_empty());
    assert!(find_virtual_disks(&dir.path().join("missing")).is_empty());
}

#[test]
fn every_known_location_is_found_with_its_kind_and_size() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let new = file(root, "Docker/wsl/disk/docker_data.vhdx", 500);
    let old = file(root, "Docker/wsl/data/ext4.vhdx", 400);
    let store = file(root, "Packages/CanonicalUbuntu_1/LocalState/ext4.vhdx", 300);
    let wsl = file(root, "wsl/{guid}/ext4.vhdx", 200);

    let disks = find_virtual_disks(root);
    let found: Vec<_> = disks
        .iter()
        .map(|d| (d.kind, d.path.clone(), d.size))
        .collect();
    assert_eq!(
        found,
        vec![
            (VirtualDiskKind::DockerDesktop, new, 500),
            (VirtualDiskKind::DockerDesktop, old, 400),
            (VirtualDiskKind::Wsl, store, 300),
            (VirtualDiskKind::Wsl, wsl, 200),
        ]
    );
}

#[test]
fn disks_are_ordered_from_largest_to_smallest_whatever_their_origin() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    file(root, "Docker/wsl/disk/docker_data.vhdx", 10);
    file(root, "wsl/a/ext4.vhdx", 30);
    file(root, "Packages/P/LocalState/ext4.vhdx", 20);
    let sizes: Vec<_> = find_virtual_disks(root).iter().map(|d| d.size).collect();
    assert_eq!(sizes, vec![30, 20, 10]);
}

#[test]
fn same_size_disks_are_ordered_by_path() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let b = file(root, "wsl/b/ext4.vhdx", 5);
    let a = file(root, "wsl/a/ext4.vhdx", 5);
    let paths: Vec<_> = find_virtual_disks(root)
        .into_iter()
        .map(|d| d.path)
        .collect();
    assert_eq!(paths, vec![a, b]);
}

#[test]
fn folders_named_like_a_disk_do_not_count() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("Docker/wsl/disk/docker_data.vhdx")).unwrap();
    fs::create_dir_all(root.join("Docker/wsl/data/ext4.vhdx")).unwrap();
    fs::create_dir_all(root.join("Packages/P/LocalState/ext4.vhdx")).unwrap();
    fs::create_dir_all(root.join("wsl/d/ext4.vhdx")).unwrap();
    assert!(find_virtual_disks(root).is_empty());
}

#[test]
fn files_in_the_wrong_place_do_not_count() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    // Un archivo suelto en `wsl` o `Packages`, y discos con otro nombre o nivel.
    file(root, "wsl/ext4.vhdx", 5);
    file(root, "Packages/ext4.vhdx", 5);
    file(root, "Packages/P/ext4.vhdx", 5);
    file(root, "wsl/d/other.vhdx", 5);
    file(root, "wsl/d/deeper/ext4.vhdx", 5);
    file(root, "Docker/wsl/disk/ext4.vhdx", 5);
    assert!(find_virtual_disks(root).is_empty());
}

#[test]
fn compact_command_stops_wsl_and_optimizes_the_disk_path() {
    let disk = VirtualDisk {
        kind: VirtualDiskKind::Wsl,
        path: PathBuf::from("C:/Users/x/AppData/Local/wsl/a/ext4.vhdx"),
        size: 1,
    };
    let command = disk.compact_command();
    assert!(command.starts_with("wsl --shutdown; "));
    assert!(command.contains("Optimize-VHD -Path \""));
    assert!(command.contains(&disk.path.display().to_string()));
    assert!(command.ends_with("-Mode Full"));
}

#[test]
fn daemon_is_podman_when_the_host_path_says_so() {
    let podman = Daemon::new(None, "unix:///run/user/1000/podman/podman.sock");
    assert!(podman.podman);
    assert_eq!(podman.engine_name(), "Podman");
    assert_eq!(podman.host, "/run/user/1000/podman/podman.sock");
}

#[test]
fn daemon_is_docker_for_docker_hosts_and_the_default() {
    let docker = Daemon::new(Some("27.0".into()), "unix:///var/run/docker.sock");
    assert!(!docker.podman);
    assert_eq!(docker.engine_name(), "Docker");
    let pipe = Daemon::new(None, "npipe:////./pipe/docker_engine");
    assert_eq!(pipe.engine_name(), "Docker");
    assert_eq!(Daemon::default().engine_name(), "Docker");
}

#[test]
fn a_daemon_flagged_as_podman_by_the_api_reports_podman() {
    let daemon = Daemon {
        podman: true,
        ..Daemon::new(None, "/var/run/docker.sock")
    };
    assert_eq!(daemon.engine_name(), "Podman");
}

#[cfg(not(windows))]
#[test]
fn podman_sockets_put_the_user_socket_first_and_the_system_one_last() {
    // No se modifica el entorno (otros tests corren a la vez): se compara con lo que hay.
    let mut expected = Vec::new();
    if let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR") {
        expected.push(PathBuf::from(runtime).join("podman/podman.sock"));
    }
    expected.push(PathBuf::from("/run/podman/podman.sock"));
    assert_eq!(podman_sockets(), expected);
}
