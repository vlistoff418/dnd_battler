use std::{
    convert::Infallible,
    env, fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use encounter_forge_application::s0::{
    MAX_ECHO_TEXT_CHARS, MAX_RAW_REQUEST_JSON_BYTES, MAX_REQUEST_ID_CHARS, S0_CONTRACT_VERSION,
    S0Error, S0ErrorCode, S0Payload, S0Repository, S0Request, S0Response, S0Service,
};
use schemars::{JsonSchema, schema_for};
use serde::Serialize;
use serde_json::json;
use ts_rs::{Config, TS};

struct Artifact {
    path: &'static str,
    bytes: Vec<u8>,
}

struct FixtureRepository;

impl S0Repository for FixtureRepository {
    type Error = Infallible;

    fn commit(&mut self, _request: &S0Request) -> Result<(), Self::Error> {
        Ok(())
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let check = match (args.next().as_deref(), args.next()) {
        (None, None) => false,
        (Some("--check"), None) => true,
        _ => {
            return Err(
                "usage: cargo run -p encounter-forge-application --bin export-s0-contracts -- [--check]"
                    .to_owned(),
            );
        }
    };

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let artifacts = generated_artifacts()?;
    if check {
        check_artifacts(&root, &artifacts)?;
        println!(
            "S0 contract drift check passed ({} files).",
            artifacts.len()
        );
    } else {
        write_artifacts(&root, &artifacts)?;
        println!("Generated S0 contracts ({} files).", artifacts.len());
    }
    Ok(())
}

fn generated_artifacts() -> Result<Vec<Artifact>, String> {
    let mut artifacts = vec![
        typescript::<S0Request>("apps/desktop/src/generated/s0/S0Request.ts")?,
        typescript::<S0Payload>("apps/desktop/src/generated/s0/S0Payload.ts")?,
        typescript::<S0Response>("apps/desktop/src/generated/s0/S0Response.ts")?,
        typescript::<S0Error>("apps/desktop/src/generated/s0/S0Error.ts")?,
        typescript::<S0ErrorCode>("apps/desktop/src/generated/s0/S0ErrorCode.ts")?,
        schema::<S0Request>("packages/contracts/s0/v1/S0Request.schema.json")?,
        schema::<S0Response>("packages/contracts/s0/v1/S0Response.schema.json")?,
        schema::<S0Error>("packages/contracts/s0/v1/S0Error.schema.json")?,
    ];
    artifacts.extend(fixture_artifacts()?);
    artifacts.push(json_artifact(
        "packages/contracts/s0/v1/manifest.json",
        &json!({
            "contract": "s0",
            "contractVersion": S0_CONTRACT_VERSION,
            "generators": {
                "typescript": "ts-rs",
                "jsonSchema": "schemars"
            },
            "policies": {
                "unknownFields": "reject",
                "safeInteger": "signed 32-bit JSON number",
                "maxRequestIdUnicodeChars": MAX_REQUEST_ID_CHARS,
                "maxEchoTextUnicodeChars": MAX_ECHO_TEXT_CHARS,
                "maxRawRequestJsonBytes": MAX_RAW_REQUEST_JSON_BYTES,
                "valueInputSizeBasis": "compact serde_json serialization"
            },
            "artifacts": {
                "typescript": [
                    "apps/desktop/src/generated/s0/S0Request.ts",
                    "apps/desktop/src/generated/s0/S0Payload.ts",
                    "apps/desktop/src/generated/s0/S0Response.ts",
                    "apps/desktop/src/generated/s0/S0Error.ts",
                    "apps/desktop/src/generated/s0/S0ErrorCode.ts"
                ],
                "jsonSchemas": [
                    "packages/contracts/s0/v1/S0Request.schema.json",
                    "packages/contracts/s0/v1/S0Response.schema.json",
                    "packages/contracts/s0/v1/S0Error.schema.json"
                ],
                "fixtures": [
                    "packages/contracts/s0/v1/fixtures/request.json",
                    "packages/contracts/s0/v1/fixtures/response.json",
                    "packages/contracts/s0/v1/fixtures/error.json"
                ]
            }
        }),
    )?);
    Ok(artifacts)
}

fn typescript<T: TS + 'static>(path: &'static str) -> Result<Artifact, String> {
    let mut output = T::export_to_string(&Config::new())
        .map_err(|_| format!("could not generate TypeScript artifact: {path}"))?;
    if !output.ends_with('\n') {
        output.push('\n');
    }
    Ok(Artifact {
        path,
        bytes: output.into_bytes(),
    })
}

fn schema<T: JsonSchema>(path: &'static str) -> Result<Artifact, String> {
    json_artifact(path, &schema_for!(T))
}

fn fixture_artifacts() -> Result<Vec<Artifact>, String> {
    let request = S0Request {
        contract_version: S0_CONTRACT_VERSION,
        request_id: "fixture-request-001".to_owned(),
        payload: S0Payload::Echo {
            text: "Пламя 🔥 / 日本語".to_owned(),
            safe_integer: 2_000_000_000,
        },
    };

    let mut service = S0Service::new(FixtureRepository);
    let response = service
        .handle(request.clone())
        .map_err(|_| "could not generate the success fixture".to_owned())?;
    let error = match service.handle(S0Request {
        contract_version: S0_CONTRACT_VERSION + 1,
        request_id: "fixture-unsupported-version".to_owned(),
        payload: request.payload.clone(),
    }) {
        Err(error) => error,
        Ok(_) => return Err("could not generate the error fixture".to_owned()),
    };

    Ok(vec![
        json_artifact("packages/contracts/s0/v1/fixtures/request.json", &request)?,
        json_artifact("packages/contracts/s0/v1/fixtures/response.json", &response)?,
        json_artifact("packages/contracts/s0/v1/fixtures/error.json", &error)?,
    ])
}

fn json_artifact<T: Serialize>(path: &'static str, value: &T) -> Result<Artifact, String> {
    let mut output = serde_json::to_string_pretty(value)
        .map_err(|_| format!("could not serialize JSON artifact: {path}"))?;
    output.push('\n');
    Ok(Artifact {
        path,
        bytes: output.into_bytes(),
    })
}

fn write_artifacts(root: &Path, artifacts: &[Artifact]) -> Result<(), String> {
    for artifact in artifacts {
        let path = root.join(artifact.path);
        let parent = path
            .parent()
            .ok_or_else(|| format!("invalid generated artifact path: {}", artifact.path))?;
        fs::create_dir_all(parent)
            .map_err(|_| format!("could not create parent for: {}", artifact.path))?;
        fs::write(&path, &artifact.bytes)
            .map_err(|_| format!("could not write generated artifact: {}", artifact.path))?;
    }
    Ok(())
}

fn check_artifacts(root: &Path, artifacts: &[Artifact]) -> Result<(), String> {
    for artifact in artifacts {
        let actual = fs::read(root.join(artifact.path)).map_err(|_| {
            format!(
                "missing or unreadable generated artifact: {}",
                artifact.path
            )
        })?;
        compare_bytes(artifact.path, &artifact.bytes, &actual)?;
    }
    Ok(())
}

fn compare_bytes(path: &str, expected: &[u8], actual: &[u8]) -> Result<(), String> {
    if expected == actual {
        Ok(())
    } else {
        Err(format!(
            "generated artifact drift: {path}; regenerate S0 contracts"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::compare_bytes;

    #[test]
    fn drift_comparison_detects_changed_bytes() {
        assert!(compare_bytes("artifact", b"same", b"same").is_ok());
        assert!(compare_bytes("artifact", b"expected", b"actual").is_err());
    }
}
