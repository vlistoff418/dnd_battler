use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

use encounter_forge_application::s0::{
    S0_CONTRACT_VERSION, S0Error, S0ErrorCode, S0Request, S0Response, S0Service,
};
use encounter_forge_persistence_sqlite::S0SqliteRepository;
use tauri::State;

const S0_DATABASE_FILE_NAME: &str = "s0-spike.sqlite";

type DesktopService = S0Service<S0SqliteRepository>;

struct S0StateInner {
    database_path: PathBuf,
    service: Mutex<Option<DesktopService>>,
}

#[derive(Clone)]
pub(crate) struct S0State {
    inner: Arc<S0StateInner>,
}

impl S0State {
    pub(crate) fn new(app_data_dir: PathBuf) -> Self {
        Self {
            inner: Arc::new(S0StateInner {
                database_path: app_data_dir.join(S0_DATABASE_FILE_NAME),
                service: Mutex::new(None),
            }),
        }
    }

    fn with_service<T>(
        &self,
        failure_code: S0ErrorCode,
        operation: impl FnOnce(&mut DesktopService) -> Result<T, S0Error>,
    ) -> Result<T, S0Error> {
        let mut service_guard = self
            .inner
            .service
            .lock()
            .map_err(|_| storage_error(failure_code))?;

        if service_guard.is_none() {
            let parent = self
                .inner
                .database_path
                .parent()
                .ok_or_else(|| storage_error(failure_code))?;
            std::fs::create_dir_all(parent).map_err(|_| storage_error(failure_code))?;
            let repository = S0SqliteRepository::open(&self.inner.database_path)
                .map_err(|_| storage_error(failure_code))?;
            *service_guard = Some(S0Service::new(repository));
        }

        let service = service_guard
            .as_mut()
            .ok_or_else(|| storage_error(failure_code))?;
        operation(service)
    }
}

#[tauri::command]
pub(crate) async fn s0_commit(
    state: State<'_, S0State>,
    request_json: String,
) -> Result<S0Response, S0Error> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        state.with_service(S0ErrorCode::CommitFailed, |service| {
            service.handle_json(&request_json)
        })
    })
    .await
    .map_err(|_| storage_error(S0ErrorCode::CommitFailed))?
}

#[tauri::command]
pub(crate) async fn s0_load(
    state: State<'_, S0State>,
    request_id: String,
) -> Result<S0Request, S0Error> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        state.with_service(S0ErrorCode::ReadFailed, |service| service.load(&request_id))
    })
    .await
    .map_err(|_| storage_error(S0ErrorCode::ReadFailed))?
}

fn storage_error(code: S0ErrorCode) -> S0Error {
    let message = match code {
        S0ErrorCode::CommitFailed => "The repository could not commit the request.",
        _ => "The repository could not read the request.",
    };

    S0Error {
        contract_version: S0_CONTRACT_VERSION,
        request_id: None,
        code,
        message: message.to_owned(),
    }
}
