//! Write-ahead log: append and sync each write before applying it to the memtable,
//! then `replay` after a restart. Record: crc32 | key_len u32 | value_len u32 | key | value,
//! where value_len u32::MAX is a delete. An empty header follows every record, so replay
//! stops at the end of the current log and never reads stale records from an older one.
use crate::memtable::{Memtable, MemtableError};
use crate::storage::Storage;
use alloc::vec;

const HEADER: usize = 12;

pub struct Wal<S: Storage> {
    pub storage: S,
    end: u64,
}

impl<S: Storage> Wal<S> {
    pub fn new(storage: S) -> Self {
        Self { storage, end: 0 }
    }

    /// Appends a write (`None` deletes) and syncs it.
    pub fn append(&mut self, key: &[u8], value: Option<&[u8]>) -> Result<(), S::Error> {
        let mut rec = vec![0u8; 4];
        rec.extend_from_slice(&(key.len() as u32).to_le_bytes());
        rec.extend_from_slice(&value.map_or(u32::MAX, |v| v.len() as u32).to_le_bytes());
        rec.extend_from_slice(key);
        rec.extend_from_slice(value.unwrap_or(&[]));
        let crc = crc32fast::hash(&rec[4..]);
        rec[..4].copy_from_slice(&crc.to_le_bytes());
        let len = rec.len() as u64;
        rec.extend_from_slice(&[0; HEADER]);
        self.storage.write_at(self.end, &rec)?;
        self.storage.sync()?;
        self.end += len;
        Ok(())
    }

    /// Applies every intact record to `memtable`, stopping at the first torn one.
    pub fn replay<const K: usize, const V: usize>(&mut self, memtable: &mut Memtable<K, V>) -> Result<usize, MemtableError> {
        let (mut pos, mut count) = (0, 0);
        loop {
            let mut rec = vec![0u8; HEADER];
            if self.storage.read_at(pos, &mut rec).is_err() {
                break;
            }
            let field = |i: usize| u32::from_le_bytes(rec[i..i + 4].try_into().unwrap());
            let (crc, key_len, value_len) = (field(0), field(4) as usize, field(8));
            let body = if value_len == u32::MAX { 0 } else { value_len as usize };
            if key_len != K || body > V {
                break;
            }
            rec.resize(HEADER + K + body, 0);
            if self.storage.read_at(pos + HEADER as u64, &mut rec[HEADER..]).is_err() || crc32fast::hash(&rec[4..]) != crc {
                break;
            }
            let key: [u8; K] = rec[HEADER..HEADER + K].try_into().unwrap();
            match value_len {
                u32::MAX => memtable.delete(&key)?,
                _ => memtable.insert(&key, &rec[HEADER + K..])?,
            }
            pos += rec.len() as u64;
            count += 1;
        }
        self.end = pos;
        Ok(count)
    }

    /// Empties the log; call it once the memtable has been flushed.
    pub fn reset(&mut self) -> Result<(), S::Error> {
        self.storage.write_at(0, &[0; HEADER])?;
        self.end = 0;
        self.storage.sync()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::InMemoryStorage;

    #[test]
    fn test_replay_torn_record_and_reset() {
        let mut wal = Wal::new(InMemoryStorage::new());
        wal.append(&[1; 16], Some(b"one")).unwrap();
        wal.append(&[1; 16], Some(b"uno")).unwrap();
        wal.append(&[2; 16], None).unwrap();
        let mut memtable = Memtable::<16, 64>::new(10);
        assert_eq!(wal.replay(&mut memtable).unwrap(), 3);
        assert_eq!((memtable.get(&[1; 16]), memtable.lookup(&[2; 16])), (Some(&b"uno"[..]), Some(None)));

        wal.storage.write_at(wal.end - 2, b"X").unwrap(); // tear the last record
        assert_eq!(wal.replay(&mut Memtable::<16, 64>::new(10)).unwrap(), 2);

        wal.reset().unwrap();
        wal.append(&[3; 16], Some(b"c")).unwrap();
        assert_eq!(wal.replay(&mut Memtable::<16, 64>::new(10)).unwrap(), 1);
    }
}
