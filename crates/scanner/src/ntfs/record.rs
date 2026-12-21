//! Lectura de los registros FILE de la MFT y del sector de arranque, sin tocar el disco.
//!
//! Formato: <https://flatcap.github.io/linux-ntfs/ntfs/> (registros, atributos y data runs).

/// Atributos que interesan.
const STANDARD_INFORMATION: u32 = 0x10;
const FILE_NAME: u32 = 0x30;
const DATA: u32 = 0x80;
const END: u32 = 0xFFFF_FFFF;

const IN_USE: u16 = 0x01;
const DIRECTORY: u16 = 0x02;
/// `FILE_ATTRIBUTE_REPARSE_POINT`: enlaces simbólicos, uniones y puntos de montaje.
const REPARSE_POINT: u32 = 0x400;
/// `FILE_ATTRIBUTE_HIDDEN`.
const HIDDEN: u32 = 0x2;
/// Nombre 8.3 que solo existe por compatibilidad: el archivo ya tiene otro.
const DOS_NAMESPACE: u8 = 2;

const ATTRIBUTE_COMPRESSED: u16 = 0x0001;
const ATTRIBUTE_SPARSE: u16 = 0x8000;

/// Segundos entre 1601 (FILETIME) y 1970.
const FILETIME_TO_UNIX: i64 = 11_644_473_600;

/// Lo que hace falta del sector de arranque de un volumen NTFS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BootSector {
    pub bytes_per_sector: u64,
    pub cluster_size: u64,
    /// Primer cluster de la MFT.
    pub mft_cluster: u64,
    pub record_size: u64,
}

impl BootSector {
    /// `None` si no es NTFS o los valores no tienen sentido.
    pub fn parse(sector: &[u8]) -> Option<Self> {
        if sector.get(3..11)? != b"NTFS    " {
            return None;
        }
        let bytes_per_sector = u64::from(u16_at(sector, 0x0B)?);
        let sectors = *sector.get(0x0D)?;
        // A partir de 0x80 es una potencia de dos negativa: 2^(256 - x) sectores.
        let sectors_per_cluster = if sectors > 0x80 {
            1u64.checked_shl(256 - u32::from(sectors))?
        } else {
            u64::from(sectors)
        };
        let cluster_size = bytes_per_sector * sectors_per_cluster;
        let per_record = *sector.get(0x40)? as i8;
        let record_size = if per_record < 0 {
            1u64.checked_shl(u32::from(per_record.unsigned_abs()))?
        } else {
            cluster_size * per_record as u64
        };
        let valid = |n: u64| n.is_power_of_two() && (256..=1 << 21).contains(&n);
        (valid(bytes_per_sector) && valid(cluster_size) && valid(record_size)).then_some(Self {
            bytes_per_sector,
            cluster_size,
            mft_cluster: u64_at(sector, 0x30)?,
            record_size,
        })
    }
}

/// Un nombre del archivo dentro de una carpeta (un archivo con enlaces duros tiene varios).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileName {
    /// Número de registro de la carpeta.
    pub parent: u64,
    pub name: String,
}

/// Contenido del atributo `$DATA` sin nombre: el contenido principal del archivo.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Data {
    pub size: u64,
    /// Espacio en disco. 0 si está dentro del propio registro.
    pub disk: u64,
    /// `(cluster, número de clusters)`; `None` en un hueco de un archivo disperso.
    pub runs: Vec<(Option<u64>, u64)>,
}

/// Un registro FILE ya leído.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    pub in_use: bool,
    pub is_dir: bool,
    /// Registro base si es un registro de extensión (los atributos que no cabían en él).
    pub base: Option<u64>,
    /// Del atributo `$STANDARD_INFORMATION`.
    pub modified: Option<i64>,
    pub is_reparse_point: bool,
    pub is_hidden: bool,
    pub names: Vec<FileName>,
    /// Solo el primer tramo del `$DATA` sin nombre lleva el tamaño (VCN 0).
    pub data: Option<Data>,
}

impl Record {
    /// Lee el registro `number`. `None` si no es un registro FILE válido.
    ///
    /// Aplica las correcciones de la secuencia de actualización sobre `bytes`.
    pub fn parse(bytes: &mut [u8], number: u64) -> Option<Self> {
        if bytes.get(0..4)? != b"FILE" {
            return None;
        }
        apply_fixups(bytes)?;
        let flags = u16_at(bytes, 0x16)?;
        let base = u64_at(bytes, 0x20)? & 0xFFFF_FFFF_FFFF;
        let mut record = Self {
            in_use: flags & IN_USE != 0,
            is_dir: flags & DIRECTORY != 0,
            base: (base != 0 && base != number).then_some(base),
            ..Self::default()
        };
        let used = (u32_at(bytes, 0x18)? as usize).min(bytes.len());
        let mut offset = usize::from(u16_at(bytes, 0x14)?);
        while offset + 8 <= used {
            let kind = u32_at(bytes, offset)?;
            let length = u32_at(bytes, offset + 4)? as usize;
            if kind == END || length < 16 || offset + length > used {
                break;
            }
            record.attribute(&bytes[offset..offset + length], kind);
            offset += length;
        }
        Some(record)
    }

    fn attribute(&mut self, attribute: &[u8], kind: u32) {
        let is_resident = attribute[8] == 0;
        let is_named = attribute[9] != 0;
        match kind {
            STANDARD_INFORMATION if is_resident => {
                let Some(value) = resident_value(attribute) else {
                    return;
                };
                self.modified = u64_at(value, 0x08).map(filetime_to_unix);
                let attributes = u32_at(value, 0x20).unwrap_or(0);
                self.is_reparse_point = attributes & REPARSE_POINT != 0;
                self.is_hidden = attributes & HIDDEN != 0;
            }
            FILE_NAME if is_resident => {
                let name = resident_value(attribute).and_then(file_name);
                self.names.extend(name);
            }
            DATA if !is_named => {
                if let Some(data) = data(attribute, is_resident) {
                    self.data = Some(data);
                }
            }
            _ => {}
        }
    }
}

/// Deshace la secuencia de actualización: el final de cada sector guarda un contador que hay
/// que cambiar por los bytes originales. `None` si no coincide (registro roto a medio escribir).
fn apply_fixups(bytes: &mut [u8]) -> Option<()> {
    let offset = usize::from(u16_at(bytes, 0x04)?);
    let count = usize::from(u16_at(bytes, 0x06)?);
    if count < 2 {
        return None;
    }
    let stride = bytes.len() / (count - 1);
    if stride < 2 || offset + count * 2 > bytes.len() {
        return None;
    }
    let usn = [bytes[offset], bytes[offset + 1]];
    for i in 1..count {
        let end = i * stride;
        let original = [bytes[offset + i * 2], bytes[offset + i * 2 + 1]];
        let tail = bytes.get_mut(end - 2..end)?;
        if tail != usn {
            return None;
        }
        tail.copy_from_slice(&original);
    }
    Some(())
}

fn resident_value(attribute: &[u8]) -> Option<&[u8]> {
    let length = u32_at(attribute, 0x10)? as usize;
    let offset = usize::from(u16_at(attribute, 0x14)?);
    attribute.get(offset..offset.checked_add(length)?)
}

fn file_name(value: &[u8]) -> Option<FileName> {
    let parent = u64_at(value, 0x00)? & 0xFFFF_FFFF_FFFF;
    let length = usize::from(*value.get(0x40)?);
    if *value.get(0x41)? == DOS_NAMESPACE {
        return None;
    }
    let (pairs, _) = value.get(0x42..0x42 + length * 2)?.as_chunks::<2>();
    let units: Vec<u16> = pairs.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    Some(FileName {
        parent,
        name: String::from_utf16_lossy(&units),
    })
}

fn data(attribute: &[u8], is_resident: bool) -> Option<Data> {
    if is_resident {
        let size = u32_at(attribute, 0x10)?;
        return Some(Data {
            size: u64::from(size),
            ..Data::default()
        });
    }
    // Los tramos siguientes de un archivo muy fragmentado no traen el tamaño.
    if u64_at(attribute, 0x10)? != 0 {
        return None;
    }
    let flags = u16_at(attribute, 0x0C)?;
    let has_compressed_size = u16_at(attribute, 0x22)? != 0;
    let disk = if flags & (ATTRIBUTE_COMPRESSED | ATTRIBUTE_SPARSE) != 0 && has_compressed_size {
        u64_at(attribute, 0x40)?
    } else {
        u64_at(attribute, 0x28)?
    };
    let runs_offset = usize::from(u16_at(attribute, 0x20)?);
    Some(Data {
        size: u64_at(attribute, 0x30)?,
        disk,
        runs: data_runs(attribute.get(runs_offset..)?)?,
    })
}

/// Lista de tramos: cada uno, un byte de cabecera (tamaño de la longitud y del desplazamiento),
/// la longitud y el desplazamiento con signo respecto al tramo anterior. Sin desplazamiento,
/// es un hueco.
pub fn data_runs(mut bytes: &[u8]) -> Option<Vec<(Option<u64>, u64)>> {
    let mut runs = Vec::new();
    let mut cluster: i64 = 0;
    while let Some((&header, rest)) = bytes.split_first() {
        if header == 0 {
            return Some(runs);
        }
        let (length_size, offset_size) = (usize::from(header & 0x0F), usize::from(header >> 4));
        if length_size == 0 || length_size > 8 || offset_size > 8 {
            return None;
        }
        let length = le_unsigned(rest.get(..length_size)?);
        let field = rest.get(length_size..length_size + offset_size)?;
        let start = if offset_size == 0 {
            None
        } else {
            cluster = cluster.checked_add(le_signed(field))?;
            Some(u64::try_from(cluster).ok()?)
        };
        runs.push((start, length));
        bytes = &rest[length_size + offset_size..];
    }
    None
}

fn le_unsigned(bytes: &[u8]) -> u64 {
    bytes.iter().rev().fold(0, |n, &b| (n << 8) | u64::from(b))
}

fn le_signed(bytes: &[u8]) -> i64 {
    let value = le_unsigned(bytes);
    let bits = bytes.len() * 8;
    if bits == 0 || bits == 64 {
        return value as i64;
    }
    let shift = 64 - bits;
    ((value << shift) as i64) >> shift
}

fn filetime_to_unix(filetime: u64) -> i64 {
    (filetime / 10_000_000) as i64 - FILETIME_TO_UNIX
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn u64_at(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?))
}
