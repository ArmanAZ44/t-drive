use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::error::{CoreError, CoreResult};
use crate::index::MetadataIndex;
use crate::model::{AccountId, TransferKind, TransferRecord, TransferStatus};

/// Real-time transfer event emitted to UI and CLI subscribers.
#[derive(Debug, Clone)]
pub struct TransferEvent {
    pub record: TransferRecord,
}

struct SpeedSample {
    last_bytes: u64,
    last_time: Instant,
    ema_bps: f64,
}

/// Persistent transfer queue manager with speed estimation, pause/resume/retry, and error log.
#[derive(Clone)]
pub struct TransferManager {
    account_id: AccountId,
    index: MetadataIndex,
    speeds: Arc<Mutex<HashMap<String, SpeedSample>>>,
    events: broadcast::Sender<TransferEvent>,
}

impl TransferManager {
    pub fn new(account_id: AccountId, index: MetadataIndex) -> Self {
        let (events, _) = broadcast::channel(256);
        // Crash recovery: any transfers left `running` become `paused` so user or worker can resume.
        let _ = index.recover_interrupted_transfers();
        Self {
            account_id,
            index,
            speeds: Arc::new(Mutex::new(HashMap::new())),
            events,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<TransferEvent> {
        self.events.subscribe()
    }

    pub fn enqueue(
        &self,
        kind: TransferKind,
        virtual_path: impl Into<String>,
        bytes_total: u64,
        node_id: Option<String>,
        spool_path: Option<String>,
        target_parent_id: Option<String>,
        target_name: Option<String>,
    ) -> CoreResult<TransferRecord> {
        let now = chrono::Utc::now().timestamp();
        let record = TransferRecord {
            id: Uuid::new_v4().to_string(),
            account_id: self.account_id.clone(),
            node_id,
            virtual_path: virtual_path.into(),
            kind,
            status: TransferStatus::Pending,
            bytes_done: 0,
            bytes_total,
            speed_bps: 0,
            attempts: 0,
            max_attempts: 5,
            spool_path,
            target_parent_id,
            target_name,
            retry_at: None,
            last_error: None,
            created_at: now,
            updated_at: now,
        };
        self.index.upsert_transfer(&record)?;
        self.emit(&record);
        Ok(record)
    }

    pub fn mark_running(&self, id: &str) -> CoreResult<TransferRecord> {
        self.update(id, |r| {
            r.status = TransferStatus::Running;
            r.attempts = r.attempts.saturating_add(1);
            r.retry_at = None;
            r.last_error = None;
        })
    }

    pub fn update_progress(&self, id: &str, bytes_done: u64, bytes_total: u64) -> CoreResult<()> {
        let now_inst = Instant::now();
        let speed_bps = {
            let mut map = self.speeds.lock();
            let sample = map.entry(id.to_string()).or_insert(SpeedSample {
                last_bytes: bytes_done,
                last_time: now_inst,
                ema_bps: 0.0,
            });
            let elapsed = now_inst.duration_since(sample.last_time).as_secs_f64();
            if elapsed >= 0.1 {
                let delta = bytes_done.saturating_sub(sample.last_bytes) as f64;
                let instant = delta / elapsed;
                sample.ema_bps = if sample.ema_bps == 0.0 {
                    instant
                } else {
                    sample.ema_bps * 0.7 + instant * 0.3
                };
                sample.last_bytes = bytes_done;
                sample.last_time = now_inst;
            }
            sample.ema_bps.max(0.0) as u64
        };
        let _ = self.update(id, |r| {
            r.bytes_done = bytes_done;
            r.bytes_total = bytes_total;
            r.speed_bps = speed_bps;
        })?;
        Ok(())
    }

    pub fn mark_completed(&self, id: &str, node_id: Option<String>) -> CoreResult<TransferRecord> {
        self.speeds.lock().remove(id);
        self.update(id, |r| {
            r.status = TransferStatus::Completed;
            r.bytes_done = r.bytes_total;
            r.speed_bps = 0;
            r.retry_at = None;
            if node_id.is_some() {
                r.node_id = node_id;
            }
        })
    }

    pub fn mark_flood_wait(&self, id: &str, wait_secs: u64) -> CoreResult<TransferRecord> {
        let retry_at = chrono::Utc::now().timestamp() + wait_secs as i64;
        self.index.record_error(
            &self.account_id,
            "transfer",
            None,
            "FLOOD_WAIT",
            &format!("Rate-limited by Telegram; retrying in {wait_secs}s"),
        )?;
        self.update(id, |r| {
            r.status = TransferStatus::WaitingFlood { retry_at };
            r.retry_at = Some(retry_at);
            r.speed_bps = 0;
            r.last_error = Some(format!("FLOOD_WAIT_{wait_secs}"));
        })
    }

    pub fn mark_failed(&self, id: &str, code: &str, message: &str) -> CoreResult<TransferRecord> {
        self.speeds.lock().remove(id);
        let rec = self.update(id, |r| {
            r.status = TransferStatus::Failed;
            r.speed_bps = 0;
            r.last_error = Some(message.to_string());
        })?;
        self.index.record_error(
            &self.account_id,
            &format!("{:?}", rec.kind),
            Some(&rec.virtual_path),
            code,
            message,
        )?;
        Ok(rec)
    }

    pub fn pause(&self, id: &str) -> CoreResult<TransferRecord> {
        self.speeds.lock().remove(id);
        self.update(id, |r| {
            if r.status.is_unfinished() {
                r.status = TransferStatus::Paused;
                r.speed_bps = 0;
            }
        })
    }

    pub fn resume(&self, id: &str) -> CoreResult<TransferRecord> {
        self.update(id, |r| {
            if matches!(
                r.status,
                TransferStatus::Paused | TransferStatus::WaitingFlood { .. }
            ) {
                r.status = TransferStatus::Pending;
                r.retry_at = None;
            }
        })
    }

    pub fn retry(&self, id: &str) -> CoreResult<TransferRecord> {
        self.update(id, |r| {
            if matches!(
                r.status,
                TransferStatus::Failed | TransferStatus::Cancelled | TransferStatus::Paused
            ) {
                r.status = TransferStatus::Pending;
                r.attempts = 0;
                r.last_error = None;
                r.retry_at = None;
            }
        })
    }

    pub fn cancel(&self, id: &str) -> CoreResult<TransferRecord> {
        self.speeds.lock().remove(id);
        self.update(id, |r| {
            r.status = TransferStatus::Cancelled;
            r.speed_bps = 0;
        })
    }

    pub fn list(&self) -> CoreResult<Vec<TransferRecord>> {
        self.index.list_transfers()
    }

    pub fn unfinished_uploads(&self) -> CoreResult<u64> {
        self.index.count_unfinished_uploads()
    }

    fn update<F>(&self, id: &str, f: F) -> CoreResult<TransferRecord>
    where
        F: FnOnce(&mut TransferRecord),
    {
        let mut list = self.index.list_transfers()?;
        let mut rec = list
            .drain(..)
            .find(|r| r.id == id)
            .ok_or_else(|| CoreError::NotFound(format!("transfer {id}")))?;
        f(&mut rec);
        rec.updated_at = chrono::Utc::now().timestamp();
        self.index.upsert_transfer(&rec)?;
        self.emit(&rec);
        Ok(rec)
    }

    fn emit(&self, record: &TransferRecord) {
        let _ = self.events.send(TransferEvent {
            record: record.clone(),
        });
    }
}

/// Sanitize error messages so sensitive tokens (hashes, phone codes, passwords) are never logged.
pub fn sanitize_error_message(msg: &str) -> String {
    let mut out = msg.to_string();
    for needle in ["api_hash=", "phone_code=", "password="] {
        if let Some(pos) = out.to_ascii_lowercase().find(needle) {
            let start = pos + needle.len();
            let end = out[start..]
                .find(|c: char| c.is_whitespace() || c == '&' || c == ',' || c == ';')
                .map_or(out.len(), |rel| start + rel);
            out.replace_range(start..end, "[REDACTED]");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfer_lifecycle_and_recovery() {
        let idx = MetadataIndex::open_in_memory().unwrap();
        let mgr = TransferManager::new("acc-1".into(), idx.clone());
        let tr = mgr
            .enqueue(
                TransferKind::Upload,
                "/Docs/file.zip",
                1000,
                None,
                None,
                None,
                None,
            )
            .unwrap();
        mgr.mark_running(&tr.id).unwrap();
        assert_eq!(mgr.unfinished_uploads().unwrap(), 1);

        // Simulate crash recovery on restart
        let mgr2 = TransferManager::new("acc-1".into(), idx);
        let list = mgr2.list().unwrap();
        assert_eq!(list[0].status, TransferStatus::Paused);

        mgr2.resume(&tr.id).unwrap();
        mgr2.mark_completed(&tr.id, Some("n1".into())).unwrap();
        assert_eq!(mgr2.unfinished_uploads().unwrap(), 0);
    }

    #[test]
    fn sanitize_redacts_secrets() {
        let s = sanitize_error_message("failed api_hash=abcdef123456 password=hunter2 ok");
        assert!(!s.contains("abcdef123456"));
        assert!(!s.contains("hunter2"));
    }
}
