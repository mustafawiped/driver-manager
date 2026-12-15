//! The assistant's commands (D45) and the read-only view of the backend its tools use.
//!
//! The API key goes from the Settings field to the credential store and from there into
//! one request at a time. It is never logged, never kept in `AppState` and never sent back
//! to the webview: the UI only learns whether a key is stored.

use dm_core::ts;
use std::sync::Arc;

use async_trait::async_trait;
use dm_assistant::{ApiKey, PrivateStrings, SearchStatus, World};
use dm_core::{
    assistant::{API_KEY_SECRET, AssistantEvent, AssistantRequest, AssistantStatus},
    candidate::DriverCandidate,
    error::{AppError, ErrorCode},
    history::HistoryEntry,
    ids::{CandidateId, DeviceId},
    ipc::{DeviceDetail, HistoryQuery, InventorySnapshot, LogQuery, LogRecord},
    platform::SecretStore,
};
use tauri::{State, ipc::Channel};

use crate::{commands::join_error, state::AppState};

/// What the assistant's tools read: the stored scan with the latest search results, the
/// device details as the detail panel shows them, the history and the logs.
pub struct AppWorld<'a> {
    pub state: &'a AppState,
}

#[async_trait]
impl World for AppWorld<'_> {
    fn snapshot(&self) -> Option<InventorySnapshot> {
        self.state
            .plan_snapshot()
            .map(|(generation, snapshot)| self.state.with_search_results(generation, snapshot))
    }

    fn search_status(&self) -> SearchStatus {
        SearchStatus {
            last_finished_at: self.state.last_search_at(),
            running: self.state.search.is_running(),
        }
    }

    async fn device_detail(&self, id: &DeviceId) -> Result<DeviceDetail, AppError> {
        let detail = self.state.device_detail(id)?;
        Ok(crate::commands::with_history(self.state, detail).await)
    }

    async fn history(&self, limit: u32) -> Result<Vec<HistoryEntry>, AppError> {
        self.state
            .jobs
            .list_history(HistoryQuery {
                device: None,
                limit: Some(limit),
            })
            .await
    }

    async fn log(&self, limit: u32) -> Result<Vec<LogRecord>, AppError> {
        self.state
            .jobs
            .list_log(LogQuery {
                job: None,
                device: None,
                limit: Some(limit),
            })
            .await
    }

    fn candidate(&self, id: &CandidateId) -> Option<DriverCandidate> {
        let (generation, _) = self.state.plan_snapshot()?;
        self.state
            .search
            .candidate(generation, id)
            .map(|record| record.candidate)
    }

    fn private_strings(&self) -> PrivateStrings {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.trim().is_empty());
        PrivateStrings {
            user_name: var("USERNAME"),
            computer_name: var("COMPUTERNAME"),
            profile_dir: var("USERPROFILE"),
        }
    }
}

/// Overwrites a string that held a key before it is freed.
fn wipe(s: String) {
    let mut bytes = s.into_bytes();
    bytes.fill(0);
    std::hint::black_box(&bytes);
}

fn store_error(e: dm_core::error::PlatformError) -> AppError {
    AppError::new(
        ErrorCode::Platform,
        ts!(tr: "Windows Kimlik Bilgileri Yöneticisi'ne erişilemedi.", en: "Windows Credential Manager could not be reached."),
    )
    .with_detail(e.to_string())
}

/// The stored key, checked. A stored value that is no longer a valid key counts as none.
pub fn stored_key(secrets: &dyn SecretStore) -> Result<Option<ApiKey>, AppError> {
    let Some(raw) = secrets.get(API_KEY_SECRET).map_err(store_error)? else {
        return Ok(None);
    };
    let key = ApiKey::parse(&raw).ok();
    if key.is_none() {
        tracing::warn!("the stored assistant key is not valid; it is ignored");
    }
    wipe(raw);
    Ok(key)
}

/// Checks and stores a key the user typed. The error never repeats it.
pub fn store_key(secrets: &dyn SecretStore, input: String) -> Result<(), AppError> {
    let parsed = ApiKey::parse(&input);
    wipe(input);
    let key = parsed?;
    secrets
        .set(API_KEY_SECRET, key.expose())
        .map_err(store_error)
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(join_error)?
}

async fn key_configured(state: &AppState) -> Result<bool, AppError> {
    let secrets = Arc::clone(&state.secrets);
    blocking(move || Ok(stored_key(secrets.as_ref())?.is_some())).await
}

async fn status(state: &AppState) -> Result<AssistantStatus, AppError> {
    let configured = key_configured(state).await?;
    Ok(state
        .assistant
        .status(configured, &state.settings().assistant))
}

/// `get_assistant_status`: whether a key is stored, the assistant settings, the model,
/// whether a reply is being written and the turns of the conversation.
#[tauri::command]
pub async fn get_assistant_status(state: State<'_, AppState>) -> Result<AssistantStatus, AppError> {
    status(&state).await
}

/// `set_assistant_key`: trims the key, refuses an empty one, one over 512 characters or
/// one with spaces or control characters inside (`InvalidInput`), and stores it in the
/// Windows credential store. The key is never echoed.
#[tauri::command]
pub async fn set_assistant_key(
    state: State<'_, AppState>,
    key: String,
) -> Result<AssistantStatus, AppError> {
    let secrets = Arc::clone(&state.secrets);
    blocking(move || store_key(secrets.as_ref(), key)).await?;
    tracing::info!("assistant key stored");
    status(&state).await
}

/// `clear_assistant_key`: removes the stored key (nothing to remove is fine).
#[tauri::command]
pub async fn clear_assistant_key(state: State<'_, AppState>) -> Result<AssistantStatus, AppError> {
    let secrets = Arc::clone(&state.secrets);
    blocking(move || secrets.delete(API_KEY_SECRET).map_err(store_error)).await?;
    tracing::info!("assistant key removed");
    status(&state).await
}

/// `assistant_send`: one user message; the reply streams over `on_event` (`Started`
/// first, then exactly one `Finished` or `Failed`). Refused with `InvalidInput` when the
/// assistant is off, no key is stored or the message is empty or too long, and with
/// `Busy` while a reply is being written. Scans, searches and jobs may run meanwhile.
#[tauri::command]
pub async fn assistant_send(
    state: State<'_, AppState>,
    request: AssistantRequest,
    on_event: Channel<AssistantEvent>,
) -> Result<(), AppError> {
    let settings = state.settings().assistant;
    if !settings.enabled {
        return Err(AppError::new(
            ErrorCode::InvalidInput,
            ts!(tr: "Asistan kapalı. Ayarlar'dan açabilirsiniz.", en: "The assistant is off. You can turn it on in Settings."),
        ));
    }
    dm_assistant::Assistant::check_message(&request.message)?;
    if state.assistant.is_busy() {
        return Err(AppError::new(
            ErrorCode::Busy,
            ts!(tr: "Asistan hâlâ yanıt yazıyor. Bitmesini bekleyin ya da durdurun.", en: "The assistant is still writing a reply. Wait for it to finish or stop it."),
        ));
    }
    let secrets = Arc::clone(&state.secrets);
    let key = blocking(move || stored_key(secrets.as_ref()))
        .await?
        .ok_or_else(|| {
            AppError::new(
                ErrorCode::InvalidInput,
                ts!(tr: "Önce Ayarlar'dan bir Anthropic API anahtarı girin.", en: "First enter an Anthropic API key in Settings."),
            )
        })?;
    let world = AppWorld { state: &state };
    let mut emit = |event: AssistantEvent| {
        if let Err(e) = on_event.send(event) {
            tracing::debug!(error = %e, "assistant event not delivered: the window is gone");
        }
    };
    state
        .assistant
        .send(request, &key, settings.web_research, &world, &mut emit)
        .await
}

/// `assistant_cancel`: stops the reply being written; it ends with `Finished` and the stop
/// `Cancelled`. Nothing running is fine.
#[tauri::command]
pub async fn assistant_cancel(state: State<'_, AppState>) -> Result<(), AppError> {
    state.assistant.cancel();
    Ok(())
}

/// `assistant_reset`: starts a new conversation. `Busy` while a reply is being written.
#[tauri::command]
pub async fn assistant_reset(state: State<'_, AppState>) -> Result<AssistantStatus, AppError> {
    state.assistant.reset()?;
    status(&state).await
}

#[cfg(test)]
pub(crate) mod tests {
    use std::{collections::HashMap, sync::Mutex};

    use dm_core::error::PlatformError;

    use super::*;

    /// An in-memory credential store.
    #[derive(Default)]
    pub struct MemorySecrets {
        values: Mutex<HashMap<String, String>>,
        pub fail: bool,
    }

    impl SecretStore for MemorySecrets {
        fn get(&self, name: &str) -> Result<Option<String>, PlatformError> {
            if self.fail {
                return Err(PlatformError {
                    api: "CredReadW",
                    code: 5,
                    message: "access denied".into(),
                });
            }
            Ok(self.values.lock().unwrap().get(name).cloned())
        }
        fn set(&self, name: &str, value: &str) -> Result<(), PlatformError> {
            self.values
                .lock()
                .unwrap()
                .insert(name.to_owned(), value.to_owned());
            Ok(())
        }
        fn delete(&self, name: &str) -> Result<(), PlatformError> {
            self.values.lock().unwrap().remove(name);
            Ok(())
        }
    }

    #[test]
    fn keys_are_checked_trimmed_and_stored_under_the_documented_name() {
        let secrets = MemorySecrets::default();
        assert!(stored_key(&secrets).unwrap().is_none());
        for bad in ["", "  ", "sk-ant a", "sk\u{1}x", &"k".repeat(513)] {
            let err = store_key(&secrets, bad.to_owned()).unwrap_err();
            assert_eq!(err.code, ErrorCode::InvalidInput);
        }
        assert!(stored_key(&secrets).unwrap().is_none());
        store_key(&secrets, "  sk-ant-api03-abc_DEF-123\n".to_owned()).unwrap();
        assert_eq!(
            secrets.get(API_KEY_SECRET).unwrap().as_deref(),
            Some("sk-ant-api03-abc_DEF-123")
        );
        assert_eq!(
            stored_key(&secrets).unwrap().unwrap().expose(),
            "sk-ant-api03-abc_DEF-123"
        );
        secrets.delete(API_KEY_SECRET).unwrap();
        assert!(stored_key(&secrets).unwrap().is_none());
    }

    #[test]
    fn an_invalid_stored_value_counts_as_no_key_and_store_errors_say_so() {
        let secrets = MemorySecrets::default();
        secrets.set(API_KEY_SECRET, "has space").unwrap();
        assert!(stored_key(&secrets).unwrap().is_none());
        let failing = MemorySecrets {
            fail: true,
            ..MemorySecrets::default()
        };
        let err = stored_key(&failing).unwrap_err();
        assert_eq!(err.code, ErrorCode::Platform);
    }

    #[test]
    fn the_tools_never_see_the_profile_path_unscrubbed() {
        // The names come from the environment; they are only used to scrub.
        let state = crate::state::tests::state();
        let world = AppWorld { state: &state };
        let private = world.private_strings();
        assert_eq!(
            private.profile_dir,
            std::env::var("USERPROFILE")
                .ok()
                .filter(|v| !v.trim().is_empty())
        );
        assert!(world.snapshot().is_none());
        assert!(!world.search_status().running);
        state.search_finished();
        assert!(world.search_status().last_finished_at.is_some());
        assert!(world.candidate(&CandidateId::from("x")).is_none());
    }
}
