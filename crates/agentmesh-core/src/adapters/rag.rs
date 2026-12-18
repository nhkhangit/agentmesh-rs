//! Feature #23: Hybrid Knowledge RAG Engine (Lexical + Trigram Cosine + RRF + Scalar ACL).

use std::collections::{HashMap, HashSet};

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::adapters::sdk::{BoxFuture, EnterpriseAdapter};
use crate::kernel::tenant::TenantContext;
use crate::{MeshError, MeshResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeDoc {
    pub doc_id: String,
    pub title: String,
    pub tenant_id: String,
    pub allowed_roles: Vec<String>,
    pub source_uri: String,
    pub content: String,
    #[serde(default)]
    pub image_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RagHit {
    pub doc_id: String,
    pub title: String,
    pub source_uri: String,
    pub snippet: String,
    pub rrf_score: f64,
    #[serde(default)]
    pub image_url: String,
}

#[derive(Debug)]
pub struct HybridRagAdapter {
    docs: RwLock<Vec<KnowledgeDoc>>,
}

impl Default for HybridRagAdapter {
    fn default() -> Self {
        Self::new_seeded()
    }
}

impl HybridRagAdapter {
    pub fn new_seeded() -> Self {
        let docs = vec![
            KnowledgeDoc {
                doc_id: "DOC-SLA-01".into(),
                title: "Enterprise SLA & Delay Credit Policy".into(),
                tenant_id: "acme-enterprise".into(),
                allowed_roles: vec!["support_agent".into(), "sales_advisor".into(), "cto_operator".into(), "admin".into()],
                source_uri: "kb://policies/enterprise-sla-v2.md".into(),
                content: "Enterprise accounts receive proactive 10% service credit when order delivery breaches 12h SLA due to customs or carrier delay. Escalate tickets P1 for accounts above $150k ARR.".into(),
                image_url: String::new(),
            },
            KnowledgeDoc {
                doc_id: "DOC-UPSELL-02".into(),
                title: "Enterprise AI Fabric Upgrade & Pricing Guide".into(),
                tenant_id: "acme-enterprise".into(),
                allowed_roles: vec!["sales_advisor".into(), "cto_operator".into(), "admin".into(), "research_analyst".into()],
                source_uri: "kb://playbooks/enterprise-upgrade.md".into(),
                content: "Nova Retail Group and expansion-ready Tier-1 logos qualify for 25-seat MCP + Full-Duplex Voice AI bundle at $4,500/month with 99.95% SLA and dedicated Calico Zero-Trust isolation.".into(),
                image_url: String::new(),
            },
            KnowledgeDoc {
                doc_id: "DOC-SEC-03".into(),
                title: "Confidential Board Governance Mandate".into(),
                tenant_id: "restricted-vault".into(),
                allowed_roles: vec!["cto_operator".into()],
                source_uri: "kb://internal/board-vault.md".into(),
                content: "Strictly confidential cross-tenant board governance mandate with zero-trust key rotation schedule.".into(),
                image_url: String::new(),
            },
        ];
        Self {
            docs: RwLock::new(docs),
        }
    }

    pub fn ingest(&self, doc: KnowledgeDoc) {
        self.docs.write().push(doc);
    }

    pub fn list_docs(&self, tenant_id: &str) -> Vec<KnowledgeDoc> {
        self.docs
            .read()
            .iter()
            .filter(|d| d.tenant_id == tenant_id)
            .cloned()
            .collect()
    }

    pub fn replace_tenant_docs(&self, tenant_id: &str, new_docs: Vec<KnowledgeDoc>) {
        let mut guard = self.docs.write();
        guard.retain(|d| d.tenant_id != tenant_id);
        guard.extend(new_docs);
    }

    pub fn delete_doc(&self, tenant_id: &str, doc_id: &str) -> bool {
        let mut guard = self.docs.write();
        let before = guard.len();
        guard.retain(|d| !(d.tenant_id == tenant_id && d.doc_id == doc_id));
        guard.len() < before
    }

    pub fn query(&self, tenant_id: &str, role: &str, query: &str, top_k: usize) -> Vec<RagHit> {
        let guard = self.docs.read();
        let accessible: Vec<&KnowledgeDoc> = guard
            .iter()
            .filter(|d| {
                d.tenant_id == tenant_id
                    && (role == "cto_operator"
                        || role == "admin"
                        || d.allowed_roles.iter().any(|r| r == role))
            })
            .collect();
        if accessible.is_empty() {
            return Vec::new();
        }

        let q_terms: HashSet<String> = tokenize(query);
        let q_trigrams = trigrams(&fold_vietnamese(query));

        let mut lexical: Vec<(usize, f64)> = accessible
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let d_terms = tokenize(&format!("{} {}", d.title, d.content));
                let overlap = q_terms.intersection(&d_terms).count() as f64;
                (i, overlap / (d_terms.len() as f64).sqrt().max(1.0))
            })
            .collect();
        lexical.sort_by(|a, b| b.1.total_cmp(&a.1));

        let mut dense: Vec<(usize, f64)> = accessible
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let d_tri = trigrams(&fold_vietnamese(&format!("{} {}", d.title, d.content)));
                (i, cosine_map(&q_trigrams, &d_tri))
            })
            .collect();
        dense.sort_by(|a, b| b.1.total_cmp(&a.1));

        let mut rrf: HashMap<usize, f64> = HashMap::new();
        let k_rrf = 60.0_f64;
        for (rank, (idx, _)) in lexical.iter().enumerate() {
            *rrf.entry(*idx).or_default() += 1.0 / (k_rrf + (rank + 1) as f64);
        }
        for (rank, (idx, _)) in dense.iter().enumerate() {
            *rrf.entry(*idx).or_default() += 1.0 / (k_rrf + (rank + 1) as f64);
        }

        let mut ranked: Vec<(usize, f64)> = rrf.into_iter().collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
        ranked
            .into_iter()
            .take(top_k.max(1))
            .map(|(idx, score)| {
                let doc = accessible[idx];
                RagHit {
                    doc_id: doc.doc_id.clone(),
                    title: doc.title.clone(),
                    source_uri: doc.source_uri.clone(),
                    snippet: doc.content.chars().take(180).collect(),
                    rrf_score: (score * 1000.0).round() / 1000.0,
                    image_url: doc.image_url.clone(),
                }
            })
            .collect()
    }
}

impl EnterpriseAdapter for HybridRagAdapter {
    fn id(&self) -> &str {
        "knowledge_rag"
    }

    fn description(&self) -> &str {
        "ACL-isolated Hybrid Knowledge RAG (BM25 + dense trigram RRF)"
    }

    fn actions(&self) -> Vec<String> {
        vec!["query".into(), "ingest".into()]
    }

    fn invoke<'a>(
        &'a self,
        tenant: &'a TenantContext,
        action: &'a str,
        params: Value,
    ) -> BoxFuture<'a, MeshResult<Value>> {
        Box::pin(async move {
            match action {
                "query" => {
                    let q = params["query"].as_str().unwrap_or("");
                    let role = params["role"].as_str().unwrap_or("support_agent");
                    let top_k = params["top_k"].as_u64().unwrap_or(3) as usize;
                    let hits = self.query(&tenant.tenant_id, role, q, top_k);
                    Ok(json!({ "hits": hits, "count": hits.len() }))
                }
                "ingest" => {
                    let doc: KnowledgeDoc = serde_json::from_value(params)
                        .map_err(|e| MeshError::Validation(format!("invalid RAG doc: {e}")))?;
                    let id = doc.doc_id.clone();
                    self.ingest(doc);
                    Ok(json!({ "ingested": true, "doc_id": id }))
                }
                _ => Err(MeshError::Validation(format!(
                    "unsupported RAG action '{action}'"
                ))),
            }
        })
    }
}

pub fn fold_vietnamese(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars().flat_map(char::to_lowercase) {
        let mapped = match ch {
            'á' | 'à' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ắ' | 'ằ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ấ' | 'ầ'
            | 'ẩ' | 'ẫ' | 'ậ' => 'a',
            'é' | 'è' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ế' | 'ề' | 'ể' | 'ễ' | 'ệ' => {
                'e'
            }
            'í' | 'ì' | 'ỉ' | 'ĩ' | 'ị' => 'i',
            'ó' | 'ò' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ố' | 'ồ' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ớ' | 'ờ'
            | 'ở' | 'ỡ' | 'ợ' => 'o',
            'ú' | 'ù' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ứ' | 'ừ' | 'ử' | 'ữ' | 'ự' => {
                'u'
            }
            'ý' | 'ỳ' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
            'đ' => 'd',
            other => other,
        };
        out.push(mapped);
    }
    out
}

fn tokenize(text: &str) -> HashSet<String> {
    fold_vietnamese(text)
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| s.len() >= 2)
        .map(ToString::to_string)
        .collect()
}

fn trigrams(s: &str) -> HashMap<String, f64> {
    let chars: Vec<char> = s.chars().collect();
    let mut map = HashMap::new();
    if chars.len() < 3 {
        return map;
    }
    for w in chars.windows(3) {
        let key: String = w.iter().collect();
        *map.entry(key).or_insert(0.0) += 1.0;
    }
    map
}

fn cosine_map(a: &HashMap<String, f64>, b: &HashMap<String, f64>) -> f64 {
    let dot: f64 = a
        .iter()
        .filter_map(|(k, v)| b.get(k).map(|bv| v * bv))
        .sum();
    let na: f64 = a.values().map(|v| v * v).sum::<f64>().sqrt();
    let nb: f64 = b.values().map(|v| v * v).sum::<f64>().sqrt();
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        dot / (na * nb)
    }
}
