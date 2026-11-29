use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use encounter_forge_application::s0::{
    MAX_ECHO_TEXT_CHARS, MAX_RAW_REQUEST_JSON_BYTES, S0_CONTRACT_VERSION, S0Error, S0ErrorCode,
    S0Payload, S0ReadRepository, S0Repository, S0Request, S0Response, S0Service,
};
use serde_json::{Value, json};

const REQUEST_FIXTURE: &str =
    include_str!("../../../packages/contracts/s0/v1/fixtures/request.json");
const RESPONSE_FIXTURE: &str =
    include_str!("../../../packages/contracts/s0/v1/fixtures/response.json");
const ERROR_FIXTURE: &str = include_str!("../../../packages/contracts/s0/v1/fixtures/error.json");

#[derive(Default)]
struct RecordingRepository {
    attempts: usize,
    committed: Vec<S0Request>,
    failure: Option<&'static str>,
}

impl S0Repository for RecordingRepository {
    type Error = &'static str;

    fn commit(&mut self, request: &S0Request) -> Result<(), Self::Error> {
        self.attempts += 1;
        if let Some(error) = self.failure {
            return Err(error);
        }
        self.committed.push(request.clone());
        Ok(())
    }
}

fn fixture_request() -> S0Request {
    serde_json::from_str(REQUEST_FIXTURE).expect("the checked v1 request fixture must deserialize")
}

fn expect_error(result: Result<S0Response, S0Error>, code: S0ErrorCode) -> S0Error {
    match result {
        Err(error) => {
            assert_eq!(error.code, code);
            error
        }
        Ok(_) => panic!("request unexpectedly succeeded"),
    }
}

fn expect_read_error(result: Result<S0Request, S0Error>, code: S0ErrorCode) -> S0Error {
    match result {
        Err(error) => {
            assert_eq!(error.code, code);
            error
        }
        Ok(_) => panic!("request read unexpectedly succeeded"),
    }
}

#[derive(Default)]
struct RecordingReader {
    attempts: usize,
    stored: Option<S0Request>,
    failure: Option<&'static str>,
}

impl S0ReadRepository for RecordingReader {
    type Error = &'static str;

    fn load(&mut self, _request_id: &str) -> Result<Option<S0Request>, Self::Error> {
        self.attempts += 1;
        if let Some(error) = self.failure {
            return Err(error);
        }
        Ok(self.stored.clone())
    }
}

#[test]
fn checked_v1_fixtures_match_the_real_service() {
    let request = fixture_request();
    let expected_response: S0Response =
        serde_json::from_str(RESPONSE_FIXTURE).expect("response fixture must deserialize");
    let expected_error: S0Error =
        serde_json::from_str(ERROR_FIXTURE).expect("error fixture must deserialize");

    let mut service = S0Service::new(RecordingRepository::default());
    let response = service
        .handle(request.clone())
        .expect("the valid fixture must commit");
    assert_eq!(response, expected_response);
    assert_eq!(response.contract_version, request.contract_version);
    assert_eq!(response.request_id, request.request_id);
    assert_eq!(response.payload, request.payload);
    assert!(response.committed);
    assert_eq!(service.into_inner().committed, vec![request.clone()]);

    let mut service = S0Service::new(RecordingRepository::default());
    let error = expect_error(
        service.handle(S0Request {
            contract_version: S0_CONTRACT_VERSION + 1,
            request_id: "fixture-unsupported-version".to_owned(),
            ..request
        }),
        S0ErrorCode::UnsupportedContractVersion,
    );
    assert_eq!(error, expected_error);
    assert_eq!(service.into_inner().attempts, 0);
}

#[test]
fn unicode_tagged_payload_and_json_safe_integer_roundtrip() {
    let request = fixture_request();
    let S0Payload::Echo { text, safe_integer } = &request.payload;
    assert_eq!(text, "Пламя 🔥 / 日本語");
    assert_eq!(*safe_integer, 2_000_000_000);

    let raw: Value = serde_json::from_str(REQUEST_FIXTURE).expect("request JSON must parse");
    assert_eq!(raw["payload"]["kind"], "echo");
    assert_eq!(raw["payload"]["safeInteger"], 2_000_000_000);

    let encoded = serde_json::to_string(&request).expect("request must serialize");
    let decoded: S0Request = serde_json::from_str(&encoded).expect("request must roundtrip");
    assert_eq!(decoded, request);
}

#[test]
fn commit_failure_is_structured_and_hides_adapter_details() {
    let repository = RecordingRepository {
        failure: Some("SQL syntax error at C:\\private\\adapter.sqlite"),
        ..RecordingRepository::default()
    };
    let mut service = S0Service::new(repository);
    let request = fixture_request();
    let error = expect_error(service.handle(request.clone()), S0ErrorCode::CommitFailed);

    assert_eq!(error.contract_version, S0_CONTRACT_VERSION);
    assert_eq!(
        error.request_id.as_deref(),
        Some(request.request_id.as_str())
    );
    assert_eq!(
        error.message,
        "The repository could not commit the request."
    );
    let serialized = serde_json::to_string(&error).expect("error must serialize");
    assert!(!serialized.contains("SQL"));
    assert!(!serialized.contains("private"));
    assert!(!serialized.contains("sqlite"));
    let repository = service.into_inner();
    assert_eq!(repository.attempts, 1);
    assert!(repository.committed.is_empty());
}

#[test]
fn unsupported_version_is_rejected_before_storage() {
    let mut service = S0Service::new(RecordingRepository::default());
    let error = expect_error(
        service.handle(S0Request {
            contract_version: S0_CONTRACT_VERSION + 1,
            ..fixture_request()
        }),
        S0ErrorCode::UnsupportedContractVersion,
    );
    assert_eq!(error.request_id.as_deref(), Some("fixture-request-001"));
    assert_eq!(service.into_inner().attempts, 0);
}

#[test]
fn malformed_inputs_are_rejected_before_storage() {
    let cases = [
        "{".to_owned(),
        "null".to_owned(),
        REQUEST_FIXTURE.replace("2000000000", "2147483648"),
        REQUEST_FIXTURE.replace("\"payload\"", "\"missingPayload\""),
    ];
    let mut service = S0Service::new(RecordingRepository::default());
    for input in cases {
        let error = expect_error(service.handle_json(&input), S0ErrorCode::MalformedRequest);
        assert_eq!(error.request_id, None);
        assert_eq!(
            serde_json::to_value(error).expect("error must serialize")["requestId"],
            Value::Null
        );
    }
    assert_eq!(service.into_inner().attempts, 0);
}

#[test]
fn request_id_bounds_are_checked_before_storage() {
    let mut service = S0Service::new(RecordingRepository::default());
    for request_id in [String::new(), "x".repeat(65), "🦀".repeat(65)] {
        expect_error(
            service.handle(S0Request {
                request_id,
                ..fixture_request()
            }),
            S0ErrorCode::InvalidRequestId,
        );
    }
    assert_eq!(service.into_inner().attempts, 0);

    let mut service = S0Service::new(RecordingRepository::default());
    service
        .handle(S0Request {
            request_id: "🦀".repeat(64),
            ..fixture_request()
        })
        .expect("64 Unicode characters must be accepted");
    assert_eq!(service.into_inner().attempts, 1);
}

#[test]
fn payload_bounds_are_checked_for_every_entry_point_before_storage() {
    let request = S0Request {
        payload: S0Payload::Echo {
            text: "🦀".repeat(MAX_ECHO_TEXT_CHARS + 1),
            safe_integer: 0,
        },
        ..fixture_request()
    };
    let raw = serde_json::to_string(&request).expect("request must serialize");
    assert!(raw.len() <= MAX_RAW_REQUEST_JSON_BYTES);
    let value = serde_json::to_value(&request).expect("request must convert to a value");

    let mut service = S0Service::new(RecordingRepository::default());
    expect_error(
        service.handle(request.clone()),
        S0ErrorCode::PayloadTooLarge,
    );
    expect_error(service.handle_json(&raw), S0ErrorCode::PayloadTooLarge);
    expect_error(service.handle_value(value), S0ErrorCode::PayloadTooLarge);
    assert_eq!(service.into_inner().attempts, 0);

    let mut service = S0Service::new(RecordingRepository::default());
    service
        .handle(S0Request {
            payload: S0Payload::Echo {
                text: "🦀".repeat(MAX_ECHO_TEXT_CHARS),
                safe_integer: 0,
            },
            ..fixture_request()
        })
        .expect("4096 Unicode characters must be accepted");
    assert_eq!(service.into_inner().attempts, 1);
}

#[test]
fn raw_json_and_value_bounds_are_checked_before_storage() {
    let mut exact_limit = REQUEST_FIXTURE.trim().to_owned();
    exact_limit.push_str(&" ".repeat(MAX_RAW_REQUEST_JSON_BYTES - exact_limit.len()));
    assert_eq!(exact_limit.len(), MAX_RAW_REQUEST_JSON_BYTES);
    let mut service = S0Service::new(RecordingRepository::default());
    service
        .handle_json(&exact_limit)
        .expect("a request at the raw byte limit must be accepted");
    assert_eq!(service.into_inner().attempts, 1);

    let mut oversized = REQUEST_FIXTURE.trim().to_owned();
    oversized.push_str(&" ".repeat(MAX_RAW_REQUEST_JSON_BYTES + 1 - oversized.len()));
    let mut oversized_value =
        serde_json::to_value(fixture_request()).expect("value must serialize");
    oversized_value["payload"]["text"] = Value::String("x".repeat(MAX_RAW_REQUEST_JSON_BYTES));

    let mut service = S0Service::new(RecordingRepository::default());
    expect_error(
        service.handle_json(&oversized),
        S0ErrorCode::RequestTooLarge,
    );
    expect_error(
        service.handle_value(oversized_value),
        S0ErrorCode::RequestTooLarge,
    );
    assert_eq!(service.into_inner().attempts, 0);
}

#[test]
fn typed_read_path_returns_requests_and_safe_errors() {
    let request = fixture_request();
    let mut service = S0Service::new(RecordingReader {
        stored: Some(request.clone()),
        ..RecordingReader::default()
    });
    assert_eq!(
        service.load(&request.request_id).expect("stored request"),
        request
    );

    let mut service = S0Service::new(RecordingReader::default());
    let error = expect_read_error(
        service.load(&request.request_id),
        S0ErrorCode::RequestNotFound,
    );
    assert_eq!(
        error.request_id.as_deref(),
        Some(request.request_id.as_str())
    );

    let mut service = S0Service::new(RecordingReader {
        failure: Some("SQL error at C:\\private\\read.sqlite"),
        ..RecordingReader::default()
    });
    let error = expect_read_error(service.load(&request.request_id), S0ErrorCode::ReadFailed);
    assert_eq!(error.message, "The repository could not read the request.");
    let serialized = serde_json::to_string(&error).expect("error must serialize");
    assert!(!serialized.contains("SQL"));
    assert!(!serialized.contains("private"));
    assert!(!serialized.contains("sqlite"));

    let mut service = S0Service::new(RecordingReader::default());
    expect_read_error(service.load(""), S0ErrorCode::InvalidRequestId);
    assert_eq!(service.into_inner().attempts, 0);
}

#[test]
fn unknown_fields_are_rejected_before_storage() {
    let request = serde_json::to_value(fixture_request()).expect("request must serialize");
    let mut top_level = request.clone();
    top_level
        .as_object_mut()
        .expect("request must be an object")
        .insert("futureField".to_owned(), json!(true));
    let mut nested = request;
    nested["payload"]
        .as_object_mut()
        .expect("payload must be an object")
        .insert("futureField".to_owned(), json!(true));

    let mut service = S0Service::new(RecordingRepository::default());
    for input in [top_level, nested] {
        expect_error(service.handle_value(input), S0ErrorCode::MalformedRequest);
    }
    assert_eq!(service.into_inner().attempts, 0);
}

#[test]
fn identical_explicit_input_produces_identical_output() {
    let mut first = S0Service::new(RecordingRepository::default());
    let mut second = S0Service::new(RecordingRepository::default());
    let first_response = first
        .handle_json(REQUEST_FIXTURE)
        .expect("first request must succeed");
    let second_response = second
        .handle_json(REQUEST_FIXTURE)
        .expect("second request must succeed");
    assert_eq!(
        serde_json::to_vec(&first_response).expect("first response must serialize"),
        serde_json::to_vec(&second_response).expect("second response must serialize")
    );
    assert_eq!(first.into_inner().attempts, 1);
    assert_eq!(second.into_inner().attempts, 1);
}

#[test]
fn generated_types_and_schema_keep_the_safe_integer_policy() {
    let root = workspace_root();
    let typescript = fs::read_to_string(root.join("apps/desktop/src/generated/s0/S0Payload.ts"))
        .expect("generated payload TypeScript must be readable");
    assert!(typescript.contains("safeInteger: number"));

    let schema: Value = serde_json::from_str(
        &fs::read_to_string(root.join("packages/contracts/s0/v1/S0Request.schema.json"))
            .expect("generated request schema must be readable"),
    )
    .expect("generated request schema must parse");
    let integer_schema =
        find_property_schema(&schema, "safeInteger").expect("schema must contain safeInteger");
    assert_eq!(integer_schema["type"], "integer");
    assert_eq!(integer_schema["format"], "int32");
    assert_eq!(integer_schema["minimum"], -2_147_483_648_i64);
    assert_eq!(integer_schema["maximum"], 2_147_483_647_i64);
    let text_schema = find_property_schema(&schema, "text").expect("schema must contain text");
    assert_eq!(text_schema["maxLength"], MAX_ECHO_TEXT_CHARS);
}

#[test]
fn drift_gate_executes_without_modifying_generated_files() {
    let root = workspace_root();
    let before = generated_files(&root);
    assert!(!before.is_empty());

    let output = Command::new(env!("CARGO_BIN_EXE_export-s0-contracts"))
        .arg("--check")
        .current_dir(&root)
        .output()
        .expect("drift gate must execute");
    assert!(
        output.status.success(),
        "drift gate failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(generated_files(&root), before);
}

fn find_property_schema<'a>(value: &'a Value, property: &str) -> Option<&'a Value> {
    match value {
        Value::Object(object) => {
            if let Some(found) = object.get(property) {
                return Some(found);
            }
            object
                .values()
                .find_map(|child| find_property_schema(child, property))
        }
        Value::Array(array) => array
            .iter()
            .find_map(|child| find_property_schema(child, property)),
        _ => None,
    }
}

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn generated_files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    for directory in ["apps/desktop/src/generated/s0", "packages/contracts/s0/v1"] {
        collect_files(&root.join(directory), &mut files);
    }
    files
}

fn collect_files(directory: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>) {
    let mut entries: Vec<_> = fs::read_dir(directory)
        .expect("generated directory must be readable")
        .map(|entry| {
            entry
                .expect("generated directory entry must be readable")
                .path()
        })
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_files(&path, files);
        } else {
            files.insert(
                path.clone(),
                fs::read(&path).expect("generated artifact must be readable"),
            );
        }
    }
}
