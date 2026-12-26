use std::path::PathBuf;
use std::sync::Arc;

use crate::domain::entities::ApiCallRecord;
use crate::domain::repository::{ConversationRepository, DomainError};
use crate::infrastructure::claude_repository::ClaudeJsonlRepository;
use crate::infrastructure::codex_repository::CodexJsonlRepository;
use crate::infrastructure::grok_repository::GrokJsonlRepository;
use crate::infrastructure::sqlite_repository::SqliteConversationRepository;

/// Composite repository aggregating local telemetry across Antigravity, Claude, Grok, and Codex.
///
/// Missing provider directories are skipped gracefully so users only need whichever tools
/// they actually have installed locally.
pub struct CompositeConversationRepository {
    repositories: Vec<Arc<dyn ConversationRepository>>,
    watch_dirs: Vec<PathBuf>,
}

impl CompositeConversationRepository {
    pub fn new(
        repositories: Vec<Arc<dyn ConversationRepository>>,
        watch_dirs: Vec<PathBuf>,
    ) -> Self {
        Self {
            repositories,
            watch_dirs,
        }
    }

    pub fn default_local() -> Self {
        let mut repos: Vec<Arc<dyn ConversationRepository>> = Vec::new();
        let mut watch_dirs: Vec<PathBuf> = Vec::new();

        if let Ok(r) = SqliteConversationRepository::default_local() {
            watch_dirs.push(r.conversations_dir().to_path_buf());
            repos.push(Arc::new(r));
        }
        if let Ok(r) = ClaudeJsonlRepository::default_local() {
            watch_dirs.push(r.projects_dir().to_path_buf());
            repos.push(Arc::new(r));
        }
        if let Ok(r) = GrokJsonlRepository::default_local() {
            watch_dirs.push(r.grok_home().to_path_buf());
            repos.push(Arc::new(r));
        }
        if let Ok(r) = CodexJsonlRepository::default_local() {
            watch_dirs.push(r.sessions_dir().to_path_buf());
            repos.push(Arc::new(r));
        }

        Self {
            repositories: repos,
            watch_dirs,
        }
    }

    pub fn watch_dirs(&self) -> &[PathBuf] {
        &self.watch_dirs
    }
}

impl ConversationRepository for CompositeConversationRepository {
    fn load_all_calls(&self) -> Result<Vec<ApiCallRecord>, DomainError> {
        let mut all = Vec::new();
        let mut storage_error: Option<DomainError> = None;
        let mut any_succeeded = false;

        for repo in &self.repositories {
            match repo.load_all_calls() {
                Ok(records) => {
                    any_succeeded = true;
                    all.extend(records);
                }
                Err(DomainError::DirectoryNotFound(_)) => {
                    // Provider not installed or no sessions yet — skip quietly.
                }
                Err(err) => {
                    if storage_error.is_none() {
                        storage_error = Some(err);
                    }
                }
            }
        }

        if !any_succeeded {
            if let Some(err) = storage_error {
                return Err(err);
            }
        }

        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::value_objects::{ModelId, MonthKey, Provider, RequestId, TokenCount};

    struct StubRepo(Result<Vec<ApiCallRecord>, DomainError>);

    impl ConversationRepository for StubRepo {
        fn load_all_calls(&self) -> Result<Vec<ApiCallRecord>, DomainError> {
            match &self.0 {
                Ok(v) => Ok(v.clone()),
                Err(DomainError::DirectoryNotFound(s)) => {
                    Err(DomainError::DirectoryNotFound(s.clone()))
                }
                Err(DomainError::Storage(s)) => Err(DomainError::Storage(s.clone())),
            }
        }
    }

    #[test]
    fn skips_missing_provider_directories_and_combines_available_ones() {
        let rec = ApiCallRecord {
            provider: Provider::Codex,
            request_id: RequestId::new("c-1"),
            session_id: None,
            project: None,
            model_id: ModelId::new("gpt-5.4"),
            month: MonthKey::new(2026, 11).unwrap(),
            input_uncached: TokenCount::new(100),
            input_cached: TokenCount::new(50),
            output_total: TokenCount::new(25),
            reasoning_tokens: TokenCount::ZERO,
        };
        let composite = CompositeConversationRepository::new(
            vec![
                Arc::new(StubRepo(Err(DomainError::DirectoryNotFound(
                    "/missing".to_string(),
                )))),
                Arc::new(StubRepo(Ok(vec![rec]))),
            ],
            Vec::new(),
        );

        let all = composite.load_all_calls().unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].provider, Provider::Codex);
    }
}
