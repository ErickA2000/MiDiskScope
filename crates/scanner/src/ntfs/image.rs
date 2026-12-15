//! Imágenes NTFS mínimas para los tests: sector de arranque, MFT y nada más.

pub const CLUSTER: usize = 4096;
pub const RECORD: usize = 1024;
/// Cluster donde empieza la MFT.
pub const MFT_CLUSTER: usize = 4;

pub const IN_USE: u16 = 0x01;
pub const DIRECTORY: u16 = 0x02;

/// Un atributo ya codificado.
pub struct Attribute(Vec<u8>);

fn pad8(bytes: &mut Vec<u8>) {
    while !bytes.len().is_multiple_of(8) {
        bytes.push(0);
    }
}

fn resident(kind: u32, value: &[u8], name: &str) -> Attribute {
    let name: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let value_offset = (0x18 + name.len()).next_multiple_of(8);
    let mut bytes = vec![0; value_offset];
    bytes[0..4].copy_from_slice(&kind.to_le_bytes());
    bytes[9] = (name.len() / 2) as u8;
    bytes[0x0A..0x0C].copy_from_slice(&0x18u16.to_le_bytes());
    bytes[0x10..0x14].copy_from_slice(&(value.len() as u32).to_le_bytes());
    bytes[0x14..0x16].copy_from_slice(&(value_offset as u16).to_le_bytes());
    bytes[0x18..0x18 + name.len()].copy_from_slice(&name);
    bytes.extend_from_slice(value);
    pad8(&mut bytes);
    let length = bytes.len() as u32;
    bytes[4..8].copy_from_slice(&length.to_le_bytes());
    Attribute(bytes)
}

/// `$STANDARD_INFORMATION` con la fecha de modificación (segundos Unix) y los atributos.
pub fn standard_information(modified: i64, attributes: u32) -> Attribute {
    let mut value = vec![0; 0x30];
    let filetime = (modified + 11_644_473_600) as u64 * 10_000_000;
    value[0x08..0x10].copy_from_slice(&filetime.to_le_bytes());
    value[0x20..0x24].copy_from_slice(&attributes.to_le_bytes());
    resident(0x10, &value, "")
}

/// `$FILE_NAME` en una carpeta. `namespace` 2 es un nombre DOS 8.3.
pub fn file_name(parent: u64, name: &str, namespace: u8) -> Attribute {
    let units: Vec<u16> = name.encode_utf16().collect();
    let mut value = vec![0; 0x42];
    // El número de secuencia va en los 16 bits altos y hay que ignorarlo.
    value[0..8].copy_from_slice(&(parent | 0x0003 << 48).to_le_bytes());
    value[0x40] = units.len() as u8;
    value[0x41] = namespace;
    value.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
    resident(0x30, &value, "")
}

/// `$DATA` dentro del registro, con `name` vacío para el contenido principal.
pub fn resident_data(size: usize, name: &str) -> Attribute {
    resident(0x80, &vec![7; size], name)
}

/// `$DATA` fuera del registro, desde `first_vcn`, con sus tramos ya codificados.
pub fn data(size: u64, disk: u64, first_vcn: u64, runs: &[u8]) -> Attribute {
    let mut bytes = vec![0; 0x40];
    bytes[0..4].copy_from_slice(&0x80u32.to_le_bytes());
    bytes[8] = 1;
    bytes[0x0A..0x0C].copy_from_slice(&0x40u16.to_le_bytes());
    bytes[0x10..0x18].copy_from_slice(&first_vcn.to_le_bytes());
    bytes[0x20..0x22].copy_from_slice(&0x40u16.to_le_bytes());
    bytes[0x28..0x30].copy_from_slice(&disk.to_le_bytes());
    bytes[0x30..0x38].copy_from_slice(&size.to_le_bytes());
    bytes[0x38..0x40].copy_from_slice(&size.to_le_bytes());
    bytes.extend_from_slice(runs);
    pad8(&mut bytes);
    let length = bytes.len() as u32;
    bytes[4..8].copy_from_slice(&length.to_le_bytes());
    Attribute(bytes)
}

/// `$DATA` comprimido o disperso: igual que [`data`] pero con la cabecera de 0x48 bytes, que
/// añade el tamaño comprimido. `unit` es el tamaño de la unidad de compresión (0: sin ella).
pub fn data_compressed(
    size: u64,
    allocated: u64,
    compressed: u64,
    flags: u16,
    unit: u16,
    runs: &[u8],
) -> Attribute {
    let mut bytes = vec![0; 0x48];
    bytes[0..4].copy_from_slice(&0x80u32.to_le_bytes());
    bytes[8] = 1;
    bytes[0x0A..0x0C].copy_from_slice(&0x48u16.to_le_bytes());
    bytes[0x0C..0x0E].copy_from_slice(&flags.to_le_bytes());
    bytes[0x20..0x22].copy_from_slice(&0x48u16.to_le_bytes());
    bytes[0x22..0x24].copy_from_slice(&unit.to_le_bytes());
    bytes[0x28..0x30].copy_from_slice(&allocated.to_le_bytes());
    bytes[0x30..0x38].copy_from_slice(&size.to_le_bytes());
    bytes[0x38..0x40].copy_from_slice(&size.to_le_bytes());
    bytes[0x40..0x48].copy_from_slice(&compressed.to_le_bytes());
    bytes.extend_from_slice(runs);
    pad8(&mut bytes);
    let length = bytes.len() as u32;
    bytes[4..8].copy_from_slice(&length.to_le_bytes());
    Attribute(bytes)
}

/// Un tramo: `clusters` desde `offset` (relativo al tramo anterior); sin `offset`, un hueco.
pub fn run(clusters: u64, offset: Option<i64>) -> Vec<u8> {
    let length: Vec<u8> = minimal(clusters as i64, false);
    let offset: Vec<u8> = offset.map_or_else(Vec::new, |o| minimal(o, true));
    let mut bytes = vec![(offset.len() as u8) << 4 | length.len() as u8];
    bytes.extend(length);
    bytes.extend(offset);
    bytes
}

/// Los bytes justos, en little endian, para que el valor se lea igual (con signo o sin él).
fn minimal(value: i64, signed: bool) -> Vec<u8> {
    let fits = |n: u32| {
        if signed {
            let half = 1i128 << (8 * n - 1);
            (-half..half).contains(&i128::from(value))
        } else {
            i128::from(value) < 1i128 << (8 * n)
        }
    };
    let n = (1..=8).find(|&n| fits(n)).unwrap();
    value.to_le_bytes()[..n as usize].to_vec()
}

/// Un registro FILE de 1024 bytes, con la secuencia de actualización aplicada.
pub fn record(flags: u16, base: u64, attributes: &[Attribute]) -> Vec<u8> {
    let mut bytes = vec![0; RECORD];
    bytes[0..4].copy_from_slice(b"FILE");
    bytes[0x04..0x06].copy_from_slice(&0x30u16.to_le_bytes());
    bytes[0x06..0x08].copy_from_slice(&3u16.to_le_bytes());
    bytes[0x14..0x16].copy_from_slice(&0x38u16.to_le_bytes());
    bytes[0x16..0x18].copy_from_slice(&flags.to_le_bytes());
    bytes[0x1C..0x20].copy_from_slice(&(RECORD as u32).to_le_bytes());
    bytes[0x20..0x28].copy_from_slice(&base.to_le_bytes());
    let mut offset = 0x38;
    for Attribute(attribute) in attributes {
        bytes[offset..offset + attribute.len()].copy_from_slice(attribute);
        offset += attribute.len();
    }
    bytes[offset..offset + 4].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
    bytes[0x18..0x1C].copy_from_slice(&((offset + 8) as u32).to_le_bytes());
    // Secuencia de actualización: el final de cada sector pasa a la tabla.
    let usn = [0x2A, 0x00];
    bytes[0x30..0x32].copy_from_slice(&usn);
    for i in 1..=2 {
        let end = i * 512;
        let original = [bytes[end - 2], bytes[end - 1]];
        bytes[0x30 + i * 2..0x32 + i * 2].copy_from_slice(&original);
        bytes[end - 2..end].copy_from_slice(&usn);
    }
    bytes
}

/// Un volumen con la MFT en el cluster [`MFT_CLUSTER`] y `records` a partir del registro 1
/// (`None`: un registro vacío). El registro 0 es el de la propia MFT.
pub fn volume(records: Vec<Option<Vec<u8>>>) -> Vec<u8> {
    let count = records.len() + 1;
    let clusters = (count * RECORD).div_ceil(CLUSTER);
    let mft = record(
        IN_USE,
        0,
        &[data(
            (count * RECORD) as u64,
            (clusters * CLUSTER) as u64,
            0,
            &[run(clusters as u64, Some(MFT_CLUSTER as i64)), vec![0]].concat(),
        )],
    );
    let mut image = vec![0; (MFT_CLUSTER + clusters) * CLUSTER];
    image[3..11].copy_from_slice(b"NTFS    ");
    image[0x0B..0x0D].copy_from_slice(&512u16.to_le_bytes());
    image[0x0D] = (CLUSTER / 512) as u8;
    image[0x30..0x38].copy_from_slice(&(MFT_CLUSTER as u64).to_le_bytes());
    image[0x40] = (-10i8) as u8; // 2^10 = 1024 bytes por registro
    let start = MFT_CLUSTER * CLUSTER;
    image[start..start + RECORD].copy_from_slice(&mft);
    for (i, record) in records.into_iter().enumerate() {
        if let Some(record) = record {
            let at = start + (i + 1) * RECORD;
            image[at..at + RECORD].copy_from_slice(&record);
        }
    }
    image
}
