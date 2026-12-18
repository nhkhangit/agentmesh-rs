//! Feature #24: Markdown/Section Document Chunker & Citation Indexer.

use serde::{Deserialize, Serialize};

use crate::adapters::rag::{HybridRagAdapter, KnowledgeDoc};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentChunk {
    pub chunk_id: String,
    pub heading: String,
    pub body: String,
}

pub fn chunk_markdown(doc_prefix: &str, markdown: &str, max_chars: usize) -> Vec<DocumentChunk> {
    let mut chunks = Vec::new();
    let mut heading = "Overview".to_string();
    let mut buf = String::new();
    let cap = max_chars.max(120);

    for line in markdown.lines() {
        if let Some(h) = line.strip_prefix("# ") {
            if !buf.trim().is_empty() {
                push_chunk(&mut chunks, doc_prefix, &heading, &buf);
                buf.clear();
            }
            heading = h.trim().to_string();
        } else if let Some(h) = line.strip_prefix("## ") {
            if !buf.trim().is_empty() {
                push_chunk(&mut chunks, doc_prefix, &heading, &buf);
                buf.clear();
            }
            heading = h.trim().to_string();
        } else {
            if buf.len() + line.len() + 1 > cap && !buf.trim().is_empty() {
                push_chunk(&mut chunks, doc_prefix, &heading, &buf);
                buf.clear();
            }
            buf.push_str(line);
            buf.push('\n');
        }
    }
    if !buf.trim().is_empty() {
        push_chunk(&mut chunks, doc_prefix, &heading, &buf);
    }
    chunks
}

pub fn index_markdown_into_rag(
    rag: &HybridRagAdapter,
    doc_prefix: &str,
    tenant_id: &str,
    allowed_roles: Vec<String>,
    source_uri: &str,
    markdown: &str,
) -> usize {
    let chunks = chunk_markdown(doc_prefix, markdown, 420);
    let count = chunks.len();
    for ch in chunks {
        rag.ingest(KnowledgeDoc {
            doc_id: ch.chunk_id,
            title: ch.heading,
            tenant_id: tenant_id.to_string(),
            allowed_roles: allowed_roles.clone(),
            source_uri: source_uri.to_string(),
            content: ch.body,
            image_url: String::new(),
        });
    }
    count
}

fn push_chunk(out: &mut Vec<DocumentChunk>, prefix: &str, heading: &str, body: &str) {
    let idx = out.len() + 1;
    out.push(DocumentChunk {
        chunk_id: format!("{prefix}-CH-{idx:02}"),
        heading: heading.to_string(),
        body: body.trim().to_string(),
    });
}
