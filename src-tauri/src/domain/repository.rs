use thiserror::Error;

use crate::domain::entities::ApiCallRecord;

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("conversations directory not found: {0}")]
    DirectoryNotFound(String),

    #[error("storage read error: {0}")]
    Storage(String),
}

/// Repository port (hexagonal/DDD boundary) for reading recorded LLM API calls.
pub trait ConversationRepository: Send + Sync {
    fn load_all_calls(&self) -> Result<Vec<ApiCallRecord>, DomainError>;
}
