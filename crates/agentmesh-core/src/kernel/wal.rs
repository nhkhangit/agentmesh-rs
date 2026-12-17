//! Feature #2: Append-Only JSONL Write-Ahead Log & Atomic Snapshot Persistence.

use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::Utc;
use parking_lot::Mutex;
use serde::{de::DeserializeOwned, Deserialize, Serialize};

use crate::{MeshError, MeshResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WalRecord {
    pub seq: u64,
    pub stream: String,
    pub timestamp: String,
    pub payload: serde_json::Value,
}

#[derive(Debug)]
pub struct WalStore {
    wal_path: Option<PathBuf>,
    snapshot_dir: Option<PathBuf>,
    seq: AtomicU64,
    records: Mutex<Vec<WalRecord>>,
    write_lock: Mutex<()>,
}

impl WalStore {
    pub fn in_memory() -> Self {
        Self {
            wal_path: None,
            snapshot_dir: None,
            seq: AtomicU64::new(0),
            records: Mutex::new(Vec::new()),
            write_lock: Mutex::new(()),
        }
    }

    pub fn open(data_dir: impl AsRef<Path>) -> MeshResult<Self> {
        let dir = data_dir.as_ref();
        fs::create_dir_all(dir)
            .map_err(|e| MeshError::Internal(format!("failed creating WAL dir: {e}")))?;
        let wal_path = dir.join("events.wal.jsonl");
        let snapshot_dir = dir.join("snapshots");
        fs::create_dir_all(&snapshot_dir)
            .map_err(|e| MeshError::Internal(format!("failed creating snapshot dir: {e}")))?;

        let mut loaded = Vec::new();
        let mut max_seq = 0_u64;
        if wal_path.exists() {
            let file = File::open(&wal_path)
                .map_err(|e| MeshError::Internal(format!("failed opening WAL file: {e}")))?;
            let reader = BufReader::new(file);
            for line in reader.lines() {
                let line = line
                    .map_err(|e| MeshError::Internal(format!("failed reading WAL line: {e}")))?;
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let rec: WalRecord = serde_json::from_str(trimmed)
                    .map_err(|e| MeshError::Internal(format!("corrupt WAL entry: {e}")))?;
                max_seq = max_seq.max(rec.seq);
                loaded.push(rec);
            }
        }

        Ok(Self {
            wal_path: Some(wal_path),
            snapshot_dir: Some(snapshot_dir),
            seq: AtomicU64::new(max_seq),
            records: Mutex::new(loaded),
            write_lock: Mutex::new(()),
        })
    }

    pub fn append(&self, stream: &str, payload: serde_json::Value) -> MeshResult<WalRecord> {
        let _guard = self.write_lock.lock();
        let seq = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
        let record = WalRecord {
            seq,
            stream: stream.to_string(),
            timestamp: Utc::now().to_rfc3339(),
            payload,
        };

        if let Some(ref path) = self.wal_path {
            let mut file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .map_err(|e| MeshError::Internal(format!("WAL append open error: {e}")))?;
            let serialized = serde_json::to_string(&record)
                .map_err(|e| MeshError::Internal(format!("WAL serialize error: {e}")))?;
            writeln!(file, "{serialized}")
                .map_err(|e| MeshError::Internal(format!("WAL write error: {e}")))?;
            file.flush()
                .map_err(|e| MeshError::Internal(format!("WAL flush error: {e}")))?;
        }

        self.records.lock().push(record.clone());
        Ok(record)
    }

    pub fn read_stream(&self, stream: &str) -> Vec<WalRecord> {
        self.records
            .lock()
            .iter()
            .filter(|r| r.stream == stream)
            .cloned()
            .collect()
    }

    pub fn total_records(&self) -> usize {
        self.records.lock().len()
    }

    pub fn write_snapshot<T: Serialize>(&self, name: &str, value: &T) -> MeshResult<()> {
        let Some(ref dir) = self.snapshot_dir else {
            return Ok(());
        };
        let _guard = self.write_lock.lock();
        let tmp_path = dir.join(format!("{name}.snap.tmp"));
        let final_path = dir.join(format!("{name}.snap.json"));
        let data = serde_json::to_vec_pretty(value)
            .map_err(|e| MeshError::Internal(format!("snapshot encode error: {e}")))?;
        fs::write(&tmp_path, data)
            .map_err(|e| MeshError::Internal(format!("snapshot write error: {e}")))?;
        fs::rename(&tmp_path, &final_path)
            .map_err(|e| MeshError::Internal(format!("snapshot atomic rename error: {e}")))?;
        Ok(())
    }

    pub fn load_snapshot<T: DeserializeOwned>(&self, name: &str) -> MeshResult<Option<T>> {
        let Some(ref dir) = self.snapshot_dir else {
            return Ok(None);
        };
        let path = dir.join(format!("{name}.snap.json"));
        if !path.exists() {
            return Ok(None);
        }
        let raw = fs::read_to_string(&path)
            .map_err(|e| MeshError::Internal(format!("snapshot read error: {e}")))?;
        let parsed = serde_json::from_str(&raw)
            .map_err(|e| MeshError::Internal(format!("snapshot decode error: {e}")))?;
        Ok(Some(parsed))
    }
}
