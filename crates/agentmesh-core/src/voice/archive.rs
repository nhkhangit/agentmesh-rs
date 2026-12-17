//! Call Transcript Archive, Sentiment Classification & Warm-Transfer Handoff.

use std::sync::Arc;

use chrono::Utc;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::adapters::helpdesk::{HelpdeskAdapter, HelpdeskTicket};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CallTranscriptRecord {
    pub session_id: String,
    pub transcript: String,
    pub reply: String,
    pub sentiment: String,
    pub warm_transfer_ticket: Option<HelpdeskTicket>,
    pub recorded_at: String,
}

#[derive(Debug)]
pub struct CallArchive {
    helpdesk: Arc<HelpdeskAdapter>,
    records: Mutex<Vec<CallTranscriptRecord>>,
}

impl CallArchive {
    pub fn new(helpdesk: Arc<HelpdeskAdapter>) -> Self {
        Self {
            helpdesk,
            records: Mutex::new(Vec::new()),
        }
    }

    pub fn record_turn(
        &self,
        session_id: &str,
        account_id: &str,
        transcript: &str,
        reply: &str,
    ) -> CallTranscriptRecord {
        let lower = transcript.to_ascii_lowercase();
        let urgent = lower.contains("angry")
            || lower.contains("cancel")
            || lower.contains("escalate")
            || lower.contains("breach");
        let sentiment = if urgent {
            "urgent_negative"
        } else {
            "constructive"
        };
        let ticket = if urgent {
            Some(self.helpdesk.create(
                account_id,
                &format!("Voice warm-transfer: {transcript}"),
                "P0",
            ))
        } else {
            None
        };
        let rec = CallTranscriptRecord {
            session_id: session_id.into(),
            transcript: transcript.into(),
            reply: reply.into(),
            sentiment: sentiment.into(),
            warm_transfer_ticket: ticket,
            recorded_at: Utc::now().to_rfc3339(),
        };
        self.records.lock().push(rec.clone());
        rec
    }

    pub fn list(&self, limit: usize) -> Vec<CallTranscriptRecord> {
        self.records
            .lock()
            .iter()
            .rev()
            .take(limit)
            .cloned()
            .collect()
    }
}
