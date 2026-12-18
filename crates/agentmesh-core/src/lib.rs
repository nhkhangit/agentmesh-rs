//! AgentMesh Core — 100% Pure-Rust Enterprise AI Integration Fabric.

pub mod a2a;
pub mod adapters;
pub mod governance;
pub mod kernel;
pub mod mcp;
pub mod runtime;
pub mod voice;
pub mod workspace;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, thiserror::Error)]
pub enum MeshError {
    #[error("unauthorized: {0}")]
    Unauthorized(String),
    #[error("forbidden: {0}")]
    Forbidden(String),
    #[error("validation failed: {0}")]
    Validation(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("rate limited: {0}")]
    RateLimited(String),
    #[error("circuit open for {0}")]
    CircuitOpen(String),
    #[error("budget exceeded: {0}")]
    BudgetExceeded(String),
    #[error("adapter failure: {0}")]
    Adapter(String),
    #[error("internal error: {0}")]
    Internal(String),
}

pub type MeshResult<T> = Result<T, MeshError>;
