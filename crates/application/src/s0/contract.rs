use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const S0_CONTRACT_VERSION: u16 = 1;
/// Maximum request ID length in Unicode scalar values for the disposable S0 contract.
pub const MAX_REQUEST_ID_CHARS: usize = 64;
/// Maximum echo text length in Unicode scalar values for the disposable S0 contract.
pub const MAX_ECHO_TEXT_CHARS: usize = 4096;
/// Maximum serialized request size accepted by the S0 JSON/value entry points.
pub const MAX_RAW_REQUEST_JSON_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "S0Request.ts")]
pub struct S0Request {
    pub contract_version: u16,
    #[schemars(length(min = 1, max = 64))]
    pub request_id: String,
    pub payload: S0Payload,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export_to = "S0Payload.ts")]
pub enum S0Payload {
    Echo {
        #[schemars(length(max = 4096))]
        text: String,
        #[schemars(range(min = -2147483648, max = 2147483647))]
        safe_integer: i32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "S0Response.ts")]
pub struct S0Response {
    pub contract_version: u16,
    pub request_id: String,
    pub payload: S0Payload,
    pub committed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export_to = "S0Error.ts")]
pub struct S0Error {
    pub contract_version: u16,
    pub request_id: Option<String>,
    pub code: S0ErrorCode,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export_to = "S0ErrorCode.ts")]
pub enum S0ErrorCode {
    MalformedRequest,
    RequestTooLarge,
    UnsupportedContractVersion,
    InvalidRequestId,
    PayloadTooLarge,
    CommitFailed,
    RequestNotFound,
    ReadFailed,
}

impl S0Error {
    pub(crate) fn new(code: S0ErrorCode, request_id: Option<String>) -> Self {
        let message = match code {
            S0ErrorCode::MalformedRequest => "The request is not a valid S0 v1 request.",
            S0ErrorCode::RequestTooLarge => {
                "The serialized S0 request must not exceed 65536 bytes."
            }
            S0ErrorCode::UnsupportedContractVersion => {
                "The requested S0 contract version is not supported."
            }
            S0ErrorCode::InvalidRequestId => "requestId must contain 1 to 64 Unicode characters.",
            S0ErrorCode::PayloadTooLarge => {
                "payload.text must contain at most 4096 Unicode characters."
            }
            S0ErrorCode::CommitFailed => "The repository could not commit the request.",
            S0ErrorCode::RequestNotFound => "The requested S0 request was not found.",
            S0ErrorCode::ReadFailed => "The repository could not read the request.",
        };

        Self {
            contract_version: S0_CONTRACT_VERSION,
            request_id,
            code,
            message: message.to_owned(),
        }
    }
}

impl S0Request {
    pub(crate) fn has_valid_request_id(&self) -> bool {
        request_id_is_valid(&self.request_id)
    }

    pub(crate) fn has_valid_payload(&self) -> bool {
        match &self.payload {
            S0Payload::Echo { text, .. } => text.chars().count() <= MAX_ECHO_TEXT_CHARS,
        }
    }

    pub(crate) fn is_valid_for_current_contract(&self) -> bool {
        self.contract_version == S0_CONTRACT_VERSION
            && self.has_valid_request_id()
            && self.has_valid_payload()
    }
}

pub(crate) fn request_id_is_valid(request_id: &str) -> bool {
    let length = request_id.chars().count();
    (1..=MAX_REQUEST_ID_CHARS).contains(&length)
}
