mod edge_cases;

use std::io::Cursor;
use std::path::{Path, PathBuf};

use super::image::*;
use super::record::{data_runs, BootSector, Record};
use super::volume::read_mft;
use super::*;
use crate::tree::{NodeId, NodeKind, Tree};

const DOS: u8 = 2;
const WIN32: u8 = 1;
const REPARSE: u32 = 0x400;

fn file(parent: u64, name: &str, data: Attribute) -> Option<Vec<u8>> {
    let attributes = [
        standard_information(1_700_000_000, 0),
        file_name(parent, name, WIN32),
        data,
    ];
    Some(record(IN_USE, 0, &attributes))
}

fn dir(parent: u64, name: &str, attributes: u32) -> Option<Vec<u8>> {
    let attributes = [
        standard_information(1_600_000_000, attributes),
        file_name(parent, name, WIN32),
    ];
    Some(record(IN_USE | DIRECTORY, 0, &attributes))
}

/// Un volumen con un poco de todo: nombres DOS, enlaces duros, borrados, uniones, registros
/// de extensión, ciclos y flujos alternativos.
fn sample() -> Vec<u8> {
    let mut records: Vec<Option<Vec<u8>>> = vec![None; 29];
    let mut set = |number: usize, record| records[number - 1] = record;
    set(5, dir(5, ".", 0));
    set(11, dir(5, "$Extend", 0));
    set(16, dir(5, "docs", 0));
    let a = [
        standard_information(1_700_000_000, 0),
        file_name(16, "a.txt", WIN32),
        file_name(16, "A~1.TXT", DOS),
        resident_data(100, ""),
    ];
    set(17, Some(record(IN_USE, 0, &a)));
    let runs = [run(2442, Some(100)), run(2, Some(-50)), vec![0]].concat();
    set(
        18,
        file(5, "big.iso", data(10_000_000, 10_010_624, 0, &runs)),
    );
    let linked = [
        standard_information(1_700_000_000, 0),
        file_name(5, "link1", WIN32),
        file_name(16, "link2", WIN32),
        resident_data(50, ""),
    ];
    set(19, Some(record(IN_USE, 0, &linked)));
    let gone = [file_name(5, "gone.txt", WIN32), resident_data(70, "")];
    set(20, Some(record(0, 0, &gone)));
    set(21, dir(5, "junction", REPARSE));
    set(22, file(21, "inside", resident_data(400, "")));
    let base = [
        standard_information(1_700_000_000, 0),
        file_name(16, "frag.bin", WIN32),
    ];
    set(23, Some(record(IN_USE, 0, &base)));
    let extension = [data(5000, 8192, 0, &[run(2, Some(300)), vec![0]].concat())];
    set(24, Some(record(IN_USE, 23 | 0x0001 << 48, &extension)));
    let child = [
        standard_information(1_600_000_000, 0),
        file_name(25, "child", WIN32),
    ];
    set(26, Some(record(IN_USE | DIRECTORY, 0, &child)));
    // `loop` también está dentro de su propio hijo: un ciclo que no debe colgar nada.
    let looped = [
        standard_information(1_600_000_000, 0),
        file_name(5, "loop", WIN32),
        file_name(26, "back", WIN32),
    ];
    set(25, Some(record(IN_USE | DIRECTORY, 0, &looped)));
    let streams = [
        standard_information(1_700_000_000, 0),
        file_name(5, "download.zip", WIN32),
        resident_data(10, ""),
        resident_data(300, "Zone.Identifier"),
    ];
    set(27, Some(record(IN_USE, 0, &streams)));
    set(28, dir(5, "excluded", 0));
    set(29, file(28, "x", resident_data(600, "")));
    volume(records)
}

fn tree_of(image: Vec<u8>, excluded: &[&str]) -> Tree {
    let root = PathBuf::from("/vol");
    let table = read_mft(&mut Cursor::new(image), &CancelToken::new(), &mut |_| {}).unwrap();
    let options = ScanOptions {
        excluded: excluded.iter().map(|name| root.join(name)).collect(),
        ..ScanOptions::default()
    };
    let mut tree = Tree::new(&root);
    assert!(build::build(
        &mut tree,
        &table,
        &options,
        &CancelToken::new()
    ));
    tree
}

fn node(tree: &Tree, path: &str) -> Option<NodeId> {
    tree.find(&Path::new("/vol").join(path))
}

fn names(tree: &Tree, id: NodeId) -> Vec<String> {
    let mut names: Vec<_> = tree.children(id).map(|c| tree.display_name(c)).collect();
    names.sort();
    names
}

#[test]
fn builds_the_folder_tree_from_the_mft() {
    let tree = tree_of(sample(), &["excluded"]);
    assert_eq!(
        names(&tree, NodeId::ROOT),
        [
            "big.iso",
            "docs",
            "download.zip",
            "junction",
            "link1",
            "loop"
        ]
    );
    let docs = node(&tree, "docs").unwrap();
    assert_eq!(names(&tree, docs), ["a.txt", "frag.bin", "link2"]);

    let big = tree.node(node(&tree, "big.iso").unwrap());
    assert_eq!((big.size, big.disk), (10_000_000, 10_010_624));
    assert_eq!(big.modified, 1_700_000_000);
    assert_eq!(tree.node(node(&tree, "docs/a.txt").unwrap()).size, 100);
    // El tamaño de un archivo fragmentado viene de su registro de extensión.
    let frag = tree.node(node(&tree, "docs/frag.bin").unwrap());
    assert_eq!((frag.size, frag.disk), (5000, 8192));
    // El flujo alternativo no cuenta como contenido.
    assert_eq!(tree.node(node(&tree, "download.zip").unwrap()).size, 10);
}

#[test]
fn hard_links_count_once_and_totals_add_up() {
    let tree = tree_of(sample(), &["excluded"]);
    let sizes = [
        tree.node(node(&tree, "link1").unwrap()).size,
        tree.node(node(&tree, "docs/link2").unwrap()).size,
    ];
    assert_eq!(sizes.iter().sum::<u64>(), 50, "{sizes:?}");
    let root = tree.node(NodeId::ROOT);
    assert_eq!(root.size, 100 + 10_000_000 + 50 + 5000 + 10);
    assert_eq!(root.files, 6);
}

#[test]
fn skips_metadata_deleted_files_dos_names_and_reparse_points() {
    let tree = tree_of(sample(), &[]);
    assert!(node(&tree, "$Extend").is_none());
    assert!(node(&tree, "gone.txt").is_none());
    assert!(node(&tree, "docs/A~1.TXT").is_none());
    let junction = node(&tree, "junction").unwrap();
    assert_eq!(tree.node(junction).kind, NodeKind::Special);
    assert_eq!(tree.children(junction).count(), 0);
    assert_eq!(tree.node(node(&tree, "excluded/x").unwrap()).size, 600);
}

#[test]
fn a_cycle_is_walked_once() {
    let tree = tree_of(sample(), &[]);
    let back = node(&tree, "loop/child/back").unwrap();
    assert_eq!(tree.node(back).kind, NodeKind::Dir);
    assert_eq!(tree.children(back).count(), 0);
}

#[test]
fn excluded_folders_are_left_out() {
    let tree = tree_of(sample(), &["excluded"]);
    assert!(node(&tree, "excluded").is_none());
}

#[test]
fn reads_the_boot_sector() {
    let image = volume(Vec::new());
    let boot = BootSector::parse(&image[..512]).unwrap();
    assert_eq!(
        boot,
        BootSector {
            bytes_per_sector: 512,
            cluster_size: 4096,
            mft_cluster: MFT_CLUSTER as u64,
            record_size: 1024,
        }
    );
    let mut fat = image[..512].to_vec();
    fat[3..11].copy_from_slice(b"MSDOS5.0");
    assert_eq!(BootSector::parse(&fat), None);
    // 0xF3 = 2^(256 - 243) sectores por cluster: 4 MiB, más que el máximo de NTFS (2 MiB).
    let mut huge = image[..512].to_vec();
    huge[0x0D] = 0xF3;
    assert_eq!(BootSector::parse(&huge), None);
    huge[0x0D] = 0xFF; // 2^1 = 2 sectores
    assert_eq!(BootSector::parse(&huge).unwrap().cluster_size, 1024);
}

#[test]
fn decodes_data_runs_with_negative_offsets_and_holes() {
    let bytes = [0x21, 0x18, 0x34, 0x56, 0x11, 0x05, 0xF0, 0x01, 0x04, 0x00];
    assert_eq!(
        data_runs(&bytes),
        Some(vec![
            (Some(0x5634), 0x18),
            (Some(0x5634 - 16), 5),
            (None, 4)
        ])
    );
    // Sin el 0 final, la lista está cortada.
    assert_eq!(data_runs(&bytes[..9]), None);
    assert_eq!(data_runs(&[0x21, 0x18]), None);
}

#[test]
fn a_torn_record_is_rejected() {
    let mut bytes = record(IN_USE, 0, &[file_name(5, "a", WIN32)]);
    assert!(Record::parse(&mut bytes.clone(), 30).is_some());
    bytes[1022] ^= 0xFF; // el final del segundo sector ya no lleva el contador
    assert_eq!(Record::parse(&mut bytes, 30), None);
    assert_eq!(Record::parse(&mut [0; 1024], 30), None);
}

#[test]
fn other_file_systems_and_cancellation_are_not_errors_to_show() {
    let cancel = CancelToken::new();
    let result = read_mft(&mut Cursor::new(vec![0; 8192]), &cancel, &mut |_| {});
    assert!(matches!(result, Err(Failure::Unsupported(_))));
    cancel.cancel();
    let result = read_mft(&mut Cursor::new(sample()), &cancel, &mut |_| {});
    assert_eq!(result.unwrap_err(), Failure::Cancelled);
}

#[test]
fn scans_a_volume_file_and_reports_progress() {
    let dir = tempfile::tempdir().unwrap();
    let device = dir.path().join("volume.img");
    std::fs::write(&device, sample()).unwrap();
    let tree = SharedTree::new(Tree::new("/vol"));
    let (sender, events) = flume::unbounded();
    let outcome = scan(
        &tree,
        &device,
        &ScanOptions::default(),
        &CancelToken::new(),
        &sender,
    );
    assert_eq!(outcome, Ok(Outcome::Completed));
    assert!(events
        .drain()
        .any(|e| matches!(e, ScanEvent::Progress(p) if p.files == 30)));
    assert!(tree.read().find(Path::new("/vol/docs/a.txt")).is_some());

    let missing = scan(
        &tree,
        &dir.path().join("nope"),
        &ScanOptions::default(),
        &CancelToken::new(),
        &sender,
    );
    assert!(matches!(missing, Err(Failure::Unsupported(_))));
}

#[cfg(unix)]
#[test]
fn an_unreadable_device_reports_no_permission() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let device = dir.path().join("volume.img");
    std::fs::write(&device, sample()).unwrap();
    std::fs::set_permissions(&device, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::File::open(&device).is_ok() {
        return; // root lo abre igual
    }
    let tree = SharedTree::new(Tree::new("/vol"));
    let (sender, _events) = flume::unbounded();
    let result = scan(
        &tree,
        &device,
        &ScanOptions::default(),
        &CancelToken::new(),
        &sender,
    );
    assert_eq!(result, Err(Failure::NoPermission));
}

#[test]
fn only_a_drive_root_has_a_volume_to_read() {
    if cfg!(windows) {
        assert_eq!(
            device_for(Path::new(r"C:\")),
            Some(PathBuf::from(r"\\.\C:"))
        );
        assert_eq!(device_for(Path::new(r"C:\Users")), None);
        assert_eq!(device_for(Path::new(r"\\server\share\")), None);
    } else {
        assert_eq!(device_for(Path::new("/")), None);
    }
}

const HIDDEN: u32 = 0x2;

fn hidden_volume() -> Vec<u8> {
    let mut records: Vec<Option<Vec<u8>>> = vec![None; 21];
    records[4] = dir(5, ".", 0);
    records[15] = dir(5, "secret", HIDDEN);
    records[16] = file(16, "inside.txt", resident_data(100, ""));
    records[17] = file(5, ".dotfile", resident_data(10, ""));
    records[18] = dir(5, "shown", 0);
    records[19] = file(19, "kept.txt", resident_data(1, ""));
    records[20] = file(5, "plain.txt", resident_data(400, ""));
    volume(records)
}

fn hidden_tree(skip_hidden: bool) -> Tree {
    let root = PathBuf::from("/vol");
    let table = read_mft(
        &mut Cursor::new(hidden_volume()),
        &CancelToken::new(),
        &mut |_| {},
    )
    .unwrap();
    let options = ScanOptions {
        skip_hidden,
        ..ScanOptions::default()
    };
    let mut tree = Tree::new(&root);
    assert!(build::build(
        &mut tree,
        &table,
        &options,
        &CancelToken::new()
    ));
    tree
}

#[test]
fn skip_hidden_leaves_out_hidden_attribute_and_dot_names_in_the_mft() {
    let tree = hidden_tree(true);
    assert_eq!(names(&tree, NodeId::ROOT), ["plain.txt", "shown"]);
    assert!(node(&tree, "secret/inside.txt").is_none());
    assert_eq!(tree.node(NodeId::ROOT).size, 401);
}

#[test]
fn hidden_entries_stay_in_the_mft_tree_by_default() {
    let tree = hidden_tree(false);
    assert_eq!(
        names(&tree, NodeId::ROOT),
        [".dotfile", "plain.txt", "secret", "shown"]
    );
    assert_eq!(
        tree.node(node(&tree, "secret/inside.txt").unwrap()).size,
        100
    );
    assert_eq!(tree.node(NodeId::ROOT).size, 511);
}

#[test]
fn the_hidden_attribute_is_read_from_standard_information() {
    let parse = |attributes| {
        let mut bytes = record(
            IN_USE,
            0,
            &[
                standard_information(1_700_000_000, attributes),
                file_name(5, "a", WIN32),
            ],
        );
        Record::parse(&mut bytes, 30).unwrap()
    };
    assert!(parse(HIDDEN).is_hidden);
    assert!(parse(HIDDEN | REPARSE).is_hidden);
    assert!(!parse(0).is_hidden);
    assert!(!parse(REPARSE).is_hidden);
}
