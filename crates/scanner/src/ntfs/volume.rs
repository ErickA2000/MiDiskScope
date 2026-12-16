//! Lectura de la MFT entera desde el volumen, de forma secuencial.

use std::io::{Read, Seek, SeekFrom};

use midiskscope_core::CancelToken;

use super::record::{BootSector, FileName, Record};
use super::Failure;

/// Bytes que se leen de una vez.
const CHUNK: u64 = 4 << 20;

/// Lo que se sabe de un archivo al juntar su registro base y los de extensión.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub in_use: bool,
    pub is_dir: bool,
    pub is_reparse_point: bool,
    pub is_hidden: bool,
    pub modified: i64,
    pub names: Vec<FileName>,
    pub size: u64,
    pub disk: u64,
}

/// Todos los registros, por número.
#[derive(Debug)]
pub struct Table {
    pub entries: Vec<Entry>,
    /// Registros que tiene la MFT: un número mayor en un registro dañado se ignora.
    limit: u64,
}

impl Table {
    pub fn new(limit: u64) -> Self {
        Self {
            entries: Vec::new(),
            limit,
        }
    }

    fn entry(&mut self, number: u64) -> Option<&mut Entry> {
        if number >= self.limit {
            return None;
        }
        let index = usize::try_from(number).ok()?;
        if index >= self.entries.len() {
            self.entries.resize_with(index + 1, Entry::default);
        }
        self.entries.get_mut(index)
    }

    /// Añade un registro; uno de extensión completa el de su registro base.
    pub fn add(&mut self, number: u64, record: Record) {
        let target = record.base.unwrap_or(number);
        let Some(entry) = self.entry(target) else {
            return;
        };
        if record.base.is_none() {
            entry.in_use = record.in_use;
            entry.is_dir = record.is_dir;
            entry.is_reparse_point = record.is_reparse_point;
            entry.is_hidden = record.is_hidden;
            entry.modified = record.modified.unwrap_or(0);
        }
        entry.names.extend(record.names);
        if let Some(data) = record.data {
            entry.size = data.size;
            entry.disk = data.disk;
        }
    }

    pub fn get(&self, number: u64) -> Option<&Entry> {
        self.entries.get(usize::try_from(number).ok()?)
    }
}

/// Lee la MFT de un volumen NTFS. `progress` recibe los registros leídos hasta el momento.
pub fn read_mft<R: Read + Seek>(
    volume: &mut R,
    cancel: &CancelToken,
    progress: &mut dyn FnMut(u64),
) -> Result<Table, Failure> {
    let mut sector = [0; 512];
    read_at(volume, 0, &mut sector)?;
    let boot = BootSector::parse(&sector).ok_or(Failure::Unsupported("not NTFS".into()))?;
    if boot.record_size > boot.cluster_size {
        // Un registro podría quedar partido entre dos tramos: no merece la pena.
        return Err(Failure::Unsupported(
            "clusters smaller than a record".into(),
        ));
    }

    let mut first = vec![0; boot.record_size as usize];
    read_at(volume, boot.mft_cluster * boot.cluster_size, &mut first)?;
    let mft = Record::parse(&mut first, 0)
        .and_then(|record| record.data)
        .filter(|data| !data.runs.is_empty())
        .ok_or(Failure::Unsupported("unreadable $MFT record".into()))?;
    let total = mft.size / boot.record_size;

    let mut table = Table::new(total);
    let mut number = 0;
    let records_per_chunk = (CHUNK / boot.record_size).max(1);
    let clusters_per_chunk = (records_per_chunk * boot.record_size / boot.cluster_size).max(1);
    for &(start, clusters) in &mft.runs {
        let records = clusters * boot.cluster_size / boot.record_size;
        let Some(start) = start else {
            number += records; // un hueco: registros sin escribir
            continue;
        };
        let mut done = 0;
        while done < clusters && number < total {
            if cancel.is_cancelled() {
                return Err(Failure::Cancelled);
            }
            let count = clusters_per_chunk.min(clusters - done);
            let mut buffer = vec![0; (count * boot.cluster_size) as usize];
            read_at(volume, (start + done) * boot.cluster_size, &mut buffer)?;
            for bytes in buffer.chunks_exact_mut(boot.record_size as usize) {
                if number >= total {
                    break;
                }
                if let Some(record) = Record::parse(bytes, number) {
                    table.add(number, record);
                }
                number += 1;
            }
            done += count;
            progress(number);
        }
    }
    Ok(table)
}

fn read_at<R: Read + Seek>(volume: &mut R, offset: u64, buffer: &mut [u8]) -> Result<(), Failure> {
    volume
        .seek(SeekFrom::Start(offset))
        .and_then(|_| volume.read_exact(buffer))
        .map_err(|error| Failure::Unsupported(error.to_string()))
}
