use serde_json::Value;

use super::contract::{
    MAX_RAW_REQUEST_JSON_BYTES, S0_CONTRACT_VERSION, S0Error, S0ErrorCode, S0Request, S0Response,
    request_id_is_valid,
};

pub trait S0Repository {
    type Error;

    fn commit(&mut self, request: &S0Request) -> Result<(), Self::Error>;
}

/// Separate spike-only read port so commit-only adapters and fixtures remain small.
pub trait S0ReadRepository {
    type Error;

    fn load(&mut self, request_id: &str) -> Result<Option<S0Request>, Self::Error>;
}

pub struct S0Service<R> {
    repository: R,
}

impl<R> S0Service<R> {
    pub fn new(repository: R) -> Self {
        Self { repository }
    }

    pub fn into_inner(self) -> R {
        self.repository
    }
}

impl<R: S0Repository> S0Service<R> {
    pub fn handle_json(&mut self, input: &str) -> Result<S0Response, S0Error> {
        if input.len() > MAX_RAW_REQUEST_JSON_BYTES {
            return Err(S0Error::new(S0ErrorCode::RequestTooLarge, None));
        }
        let request = serde_json::from_str(input)
            .map_err(|_| S0Error::new(S0ErrorCode::MalformedRequest, None))?;
        self.handle(request)
    }

    pub fn handle_value(&mut self, input: Value) -> Result<S0Response, S0Error> {
        let serialized = serde_json::to_vec(&input)
            .map_err(|_| S0Error::new(S0ErrorCode::MalformedRequest, None))?;
        if serialized.len() > MAX_RAW_REQUEST_JSON_BYTES {
            return Err(S0Error::new(S0ErrorCode::RequestTooLarge, None));
        }
        let request = serde_json::from_value(input)
            .map_err(|_| S0Error::new(S0ErrorCode::MalformedRequest, None))?;
        self.handle(request)
    }

    pub fn handle(&mut self, request: S0Request) -> Result<S0Response, S0Error> {
        if !request.has_valid_request_id() {
            return Err(S0Error::new(S0ErrorCode::InvalidRequestId, None));
        }
        if request.contract_version != S0_CONTRACT_VERSION {
            return Err(S0Error::new(
                S0ErrorCode::UnsupportedContractVersion,
                Some(request.request_id),
            ));
        }
        if !request.has_valid_payload() {
            return Err(S0Error::new(
                S0ErrorCode::PayloadTooLarge,
                Some(request.request_id),
            ));
        }

        self.repository.commit(&request).map_err(|_| {
            S0Error::new(S0ErrorCode::CommitFailed, Some(request.request_id.clone()))
        })?;

        Ok(S0Response {
            contract_version: S0_CONTRACT_VERSION,
            request_id: request.request_id,
            payload: request.payload,
            committed: true,
        })
    }
}

impl<R: S0ReadRepository> S0Service<R> {
    pub fn load(&mut self, request_id: &str) -> Result<S0Request, S0Error> {
        if !request_id_is_valid(request_id) {
            return Err(S0Error::new(S0ErrorCode::InvalidRequestId, None));
        }

        let request = self
            .repository
            .load(request_id)
            .map_err(|_| S0Error::new(S0ErrorCode::ReadFailed, Some(request_id.to_owned())))?
            .ok_or_else(|| {
                S0Error::new(S0ErrorCode::RequestNotFound, Some(request_id.to_owned()))
            })?;

        if request.request_id != request_id || !request.is_valid_for_current_contract() {
            return Err(S0Error::new(
                S0ErrorCode::ReadFailed,
                Some(request_id.to_owned()),
            ));
        }
        Ok(request)
    }
}
