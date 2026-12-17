//! AgentMesh Rust SDK.

pub mod client;
pub mod embedded;
pub mod workflows;

pub use client::{AgentMeshClient, ClientConfig, SdkError, SdkResult};
pub use embedded::EmbeddedAgentMesh;
