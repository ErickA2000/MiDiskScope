//! Casos límite del lector de la MFT: extensiones, archivos dispersos, huecos, nombres POSIX y
//! registros dañados.

use std::io::Cursor;

use super::super::image::*;
use super::super::record::{FileName, Record};
use super::super::volume::{read_mft, Table};
use super::*;

const POSIX: u8 = 0;
const WIN32_AND_DOS: u8 = 3;
const SPARSE: u16 = 0x8000;
const COMPRESSED: u16 = 0x0001;

fn tree_from(records: Vec<Option<Vec<u8>>>) -> Tree {
    tree_of(volume(records), &[])
}

fn size_and_disk(tree: &Tree, path: &str) -> (u64, u64) {
    let node = tree.node(node(tree, path).unwrap());
    (node.size, node.disk)
}

#[test]
fn an_extension_record_that_comes_before_its_base_still_completes_it() {
    // El registro 17 es la extensión del 18, que va después.
    let extension = [data(5000, 8192, 0, &[run(2, Some(300)), vec![0]].concat())];
    let base = [
        standard_information(1_700_000_000, 0),
        file_name(5, "late.bin", WIN32),
    ];
    let mut records: Vec<Option<Vec<u8>>> = vec![None; 18];
    records[4] = dir(5, ".", 0);
    records[16] = Some(record(IN_USE, 18, &extension));
    records[17] = Some(record(IN_USE, 0, &base));
    let tree = tree_from(records);

    assert_eq!(size_and_disk(&tree, "late.bin"), (5000, 8192));
    // Ni la extensión ni el hueco que dejó aparecen como archivos.
    assert_eq!(names(&tree, NodeId::ROOT), ["late.bin"]);
    assert_eq!(
        tree.node(node(&tree, "late.bin").unwrap()).modified,
        1_700_000_000
    );
}

#[test]
fn a_later_extent_of_a_fragmented_file_does_not_replace_its_size() {
    let first = [
        standard_information(1_700_000_000, 0),
        file_name(5, "frag.bin", WIN32),
        data(9000, 12_288, 0, &[run(3, Some(300)), vec![0]].concat()),
    ];
    // Segundo tramo (VCN 3): no lleva el tamaño y no debe pisar el del primero.
    let more = [data(0, 0, 3, &[run(1, Some(10)), vec![0]].concat())];
    let mut records: Vec<Option<Vec<u8>>> = vec![None; 18];
    records[4] = dir(5, ".", 0);
    records[16] = Some(record(IN_USE, 0, &first));
    records[17] = Some(record(IN_USE, 17, &more));
    let tree = tree_from(records);
    assert_eq!(size_and_disk(&tree, "frag.bin"), (9000, 12_288));
}

#[test]
fn a_sparse_file_counts_its_compressed_size_on_disk() {
    let runs = [run(4, Some(100)), run(250, None), vec![0]].concat();
    let sparse = data_compressed(1_040_384, 1_040_384, 16_384, SPARSE, 4, &runs);
    let mut records: Vec<Option<Vec<u8>>> = vec![None; 17];
    records[4] = dir(5, ".", 0);
    records[16] = Some(record(
        IN_USE,
        0,
        &[
            standard_information(1_700_000_000, 0),
            file_name(5, "sparse.img", WIN32),
            sparse,
        ],
    ));
    let tree = tree_from(records);
    // El tamaño lógico es el declarado; en disco solo están los clusters escritos.
    assert_eq!(size_and_disk(&tree, "sparse.img"), (1_040_384, 16_384));
}

#[test]
fn a_compressed_file_counts_its_compressed_size_on_disk() {
    let compressed = data_compressed(
        100_000,
        102_400,
        40_960,
        COMPRESSED,
        4,
        &[run(10, Some(200)), vec![0]].concat(),
    );
    let tree = tree_from(vec![
        None,
        None,
        None,
        None,
        dir(5, ".", 0),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        file(5, "doc.zip", compressed),
    ]);
    assert_eq!(size_and_disk(&tree, "doc.zip"), (100_000, 40_960));
}

#[test]
fn the_flag_without_a_compression_unit_uses_the_allocated_size() {
    // Marcado como disperso pero sin unidad de compresión: el tamaño comprimido no vale.
    let odd = data_compressed(
        8000,
        8192,
        0,
        SPARSE,
        0,
        &[run(2, Some(50)), vec![0]].concat(),
    );
    let mut records: Vec<Option<Vec<u8>>> = vec![None; 17];
    records[4] = dir(5, ".", 0);
    records[16] = file(5, "odd.bin", odd);
    let tree = tree_from(records);
    assert_eq!(size_and_disk(&tree, "odd.bin"), (8000, 8192));
}

#[test]
fn a_plain_file_uses_the_allocated_size_even_with_a_compressed_field() {
    // Sin las marcas de compresión o dispersión, 0x40 no se mira.
    let plain = data_compressed(8000, 8192, 1, 0, 4, &[run(2, Some(50)), vec![0]].concat());
    let mut records: Vec<Option<Vec<u8>>> = vec![None; 17];
    records[4] = dir(5, ".", 0);
    records[16] = file(5, "plain.bin", plain);
    let tree = tree_from(records);
    assert_eq!(size_and_disk(&tree, "plain.bin"), (8000, 8192));
}

#[test]
fn posix_and_win32_dos_names_are_kept_and_only_dos_alone_is_dropped() {
    let mut records: Vec<Option<Vec<u8>>> = vec![None; 19];
    records[4] = dir(5, ".", 0);
    let posix = |name: &str| {
        [
            standard_information(1_700_000_000, 0),
            file_name(5, name, POSIX),
            resident_data(10, ""),
        ]
    };
    // Dos nombres que solo se distinguen por mayúsculas: válidos en POSIX.
    records[16] = Some(record(IN_USE, 0, &posix("Readme")));
    records[17] = Some(record(IN_USE, 0, &posix("README")));
    let both = [
        standard_information(1_700_000_000, 0),
        file_name(5, "mixed.txt", WIN32_AND_DOS),
        resident_data(10, ""),
    ];
    records[18] = Some(record(IN_USE, 0, &both));
    let tree = tree_from(records);
    assert_eq!(
        names(&tree, NodeId::ROOT),
        ["README", "Readme", "mixed.txt"]
    );
}

#[test]
fn a_file_with_only_a_dos_name_is_not_listed() {
    let only_dos = [
        standard_information(1_700_000_000, 0),
        file_name(5, "ONLYDO~1.TXT", DOS),
        resident_data(10, ""),
    ];
    let mut records: Vec<Option<Vec<u8>>> = vec![None; 17];
    records[4] = dir(5, ".", 0);
    records[16] = Some(record(IN_USE, 0, &only_dos));
    let tree = tree_from(records);
    assert_eq!(tree.children(NodeId::ROOT).count(), 0);
}

#[test]
fn non_ascii_names_survive_utf16() {
    let mut records: Vec<Option<Vec<u8>>> = vec![None; 17];
    records[4] = dir(5, ".", 0);
    records[16] = file(5, "canción 🎵.mp3", resident_data(10, ""));
    let tree = tree_from(records);
    assert_eq!(names(&tree, NodeId::ROOT), ["canción 🎵.mp3"]);
}

/// Una MFT en tres tramos: registros 0-3, un hueco (4-15) y los registros 16-19.
fn mft_with_a_hole() -> Vec<u8> {
    let first = RECORD * 4 / CLUSTER;
    let runs = [
        run(first as u64, Some(MFT_CLUSTER as i64)),
        run(3, None),
        run(1, Some(2)),
        vec![0],
    ]
    .concat();
    let mft = record(
        IN_USE,
        0,
        &[data(20 * RECORD as u64, 5 * CLUSTER as u64, 0, &runs)],
    );
    let mut image = vec![0; (MFT_CLUSTER + 3) * CLUSTER];
    image[3..11].copy_from_slice(b"NTFS    ");
    image[0x0B..0x0D].copy_from_slice(&512u16.to_le_bytes());
    image[0x0D] = (CLUSTER / 512) as u8;
    image[0x30..0x38].copy_from_slice(&(MFT_CLUSTER as u64).to_le_bytes());
    image[0x40] = (-10i8) as u8;
    let start = MFT_CLUSTER * CLUSTER;
    image[start..start + RECORD].copy_from_slice(&mft);
    // Tercer tramo: está dos clusters después del primero.
    let third = (MFT_CLUSTER + 2) * CLUSTER;
    let file = record(
        IN_USE,
        0,
        &[
            standard_information(1_700_000_000, 0),
            file_name(5, "after-hole.txt", WIN32),
            resident_data(77, ""),
        ],
    );
    image[third..third + RECORD].copy_from_slice(&file);
    image
}

#[test]
fn a_hole_in_the_mft_itself_skips_its_records_and_keeps_numbering() {
    let image = mft_with_a_hole();
    let mut seen = Vec::new();
    let table = read_mft(
        &mut Cursor::new(image.clone()),
        &CancelToken::new(),
        &mut |n| seen.push(n),
    )
    .unwrap();
    // El registro 16 es el primero del tercer tramo: la numeración salta el hueco.
    let entry = table.get(16).unwrap();
    assert!(entry.in_use);
    assert_eq!(entry.names[0].name, "after-hole.txt");
    assert_eq!(entry.size, 77);
    assert!(table.get(4).is_none_or(|e| !e.in_use));
    assert_eq!(seen.last(), Some(&20));

    let tree = tree_of(image, &[]);
    assert_eq!(names(&tree, NodeId::ROOT), ["after-hole.txt"]);
}

#[test]
fn an_absurd_base_record_number_does_not_allocate() {
    let mut table = Table::new(64);
    let orphan = Record {
        in_use: true,
        base: Some(0xFFFF_FFFF_FFFF),
        names: vec![FileName {
            parent: 5,
            name: "x".into(),
        }],
        ..Record::default()
    };
    table.add(30, orphan.clone());
    assert!(table.entries.is_empty(), "{}", table.entries.len());
    // Aunque esté cerca: lo que pasa del tamaño de la MFT no cabe.
    table.add(
        30,
        Record {
            base: Some(64),
            ..orphan
        },
    );
    assert!(table.entries.is_empty(), "{}", table.entries.len());
    assert!(table.get(0xFFFF_FFFF_FFFF).is_none());
}

#[test]
fn an_absurd_base_in_a_real_record_is_ignored_by_the_scan() {
    let extension = [file_name(5, "ghost", WIN32), resident_data(10, "")];
    let mut records: Vec<Option<Vec<u8>>> = vec![None; 18];
    records[4] = dir(5, ".", 0);
    records[16] = Some(record(IN_USE, 0xFFFF_FFFF_FFFF, &extension));
    records[17] = file(5, "real.txt", resident_data(5, ""));
    let image = volume(records);
    let table = read_mft(
        &mut Cursor::new(image.clone()),
        &CancelToken::new(),
        &mut |_| {},
    )
    .unwrap();
    assert!(table.entries.len() < 100, "{}", table.entries.len());
    let tree = tree_of(image, &[]);
    assert_eq!(names(&tree, NodeId::ROOT), ["real.txt"]);
}

#[test]
fn a_base_pointing_to_itself_is_a_base_record() {
    let own = [
        standard_information(1_700_000_000, 0),
        file_name(5, "self.txt", WIN32),
        resident_data(9, ""),
    ];
    let mut bytes = record(IN_USE, 17, &own);
    let parsed = Record::parse(&mut bytes, 17).unwrap();
    assert_eq!(parsed.base, None);
}

#[test]
fn a_truncated_image_is_unsupported_not_a_panic() {
    let image = volume(vec![dir(5, ".", 0)]);
    // Sin el final de la MFT, la lectura falla de forma controlada.
    let cut = image[..MFT_CLUSTER * CLUSTER + 100].to_vec();
    let result = read_mft(&mut Cursor::new(cut), &CancelToken::new(), &mut |_| {});
    assert!(matches!(result, Err(Failure::Unsupported(_))));
    let result = read_mft(
        &mut Cursor::new(image[..100].to_vec()),
        &CancelToken::new(),
        &mut |_| {},
    );
    assert!(matches!(result, Err(Failure::Unsupported(_))));
}

#[test]
fn garbage_attributes_do_not_panic() {
    let mut bytes = record(IN_USE, 0, &[file_name(5, "a", WIN32)]);
    // Longitud de atributo mayor que el registro: se corta sin entrar en pánico.
    bytes[0x38 + 4..0x38 + 8].copy_from_slice(&u32::MAX.to_le_bytes());
    let parsed = Record::parse(&mut bytes, 20).unwrap();
    assert!(parsed.names.is_empty());
}

#[test]
fn unused_records_are_kept_out_of_the_tree() {
    let deleted = [file_name(5, "deleted.txt", WIN32), resident_data(10, "")];
    let mut records: Vec<Option<Vec<u8>>> = vec![None; 17];
    records[4] = dir(5, ".", 0);
    records[16] = Some(record(0, 0, &deleted));
    assert_eq!(tree_from(records).children(NodeId::ROOT).count(), 0);
}
