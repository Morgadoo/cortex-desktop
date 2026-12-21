//! The Rust types and the published JSON Schema must agree: on the two examples, on every
//! invalid fixture, and on the list of types. If they drift apart, a manifest one side accepts
//! would be refused by the other (a Hub server, a script, another tool).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use cortex_artifacts::{ArtifactType, Envelope, EnvelopeError, TypeGroup};
use serde_json::Value;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn read_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn schema() -> Value {
    read_json(&repo().join("docs/schemas/artifact-envelope-v1.schema.json"))
}

fn validator() -> jsonschema::Validator {
    let schema = schema();
    assert!(
        jsonschema::draft202012::meta::is_valid(&schema),
        "the schema is not a valid draft 2020-12 schema"
    );
    jsonschema::options()
        .with_draft(jsonschema::Draft::Draft202012)
        // Formats are annotations by default in 2020-12; the Rust side checks dates, so the
        // schema side must too for the two to be compared.
        .should_validate_formats(true)
        .build(&schema)
        .expect("the schema compiles")
}

fn examples() -> Vec<PathBuf> {
    let dir = repo().join("docs/schemas/examples");
    vec![
        dir.join("document.artifact.json"),
        dir.join("hub-source.artifact.json"),
    ]
}

fn invalid_fixtures() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/invalid");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("fixtures folder")
        .map(|e| e.expect("fixture entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    files
}

/// Part of the Rust error each invalid fixture must give, so each is refused for the fault
/// it was written to show and not for an accident of the fixture.
fn expected_rust_error(fixture: &str) -> Option<&'static str> {
    Some(match fixture {
        "capabilities-on-non-app.json" => "capabilities: is only allowed for type app",
        "extension-without-namespace.json" => "\"costCenter\" is not an extension key",
        "group-as-author.json" => "\"group:regulacao\" is not a user:, agent: or model: principal",
        "missing-visibility.json" => "missing field `visibility`",
        "non-utc-time.json" => "\"2026-12-10T10:14:03+01:00\" is not an RFC 3339 time",
        "null-optional-field.json" => "invalid type: null",
        "path-backslash.json" => "is not a relative path under source/",
        "path-climbs-out.json" => {
            "\"source/../../etc/passwd\" is not a relative path under source/"
        }
        "project-without-project-id.json" => "projectId: is required when visibility is project",
        "schema-version-2.json" => "schemaVersion 2 is not supported",
        "short-hash.json" => "\"sha256:4be1\" is not a full SHA-256",
        "three-parents.json" => "versions[3].parents: must have at most 2 entries",
        "unknown-top-level-field.json" => "unknown field `folder`",
        "unknown-type.json" => "unknown variant `spreadsheet`",
        "uuidv4-id.json" => "is not a lower-case UUIDv7",
        _ => return None,
    })
}

#[test]
fn schema_and_rust_agree_on_every_example_and_fixture() {
    let validator = validator();
    let mut disagreements = Vec::new();
    let cases = examples()
        .into_iter()
        .map(|p| (p, true))
        .chain(invalid_fixtures().into_iter().map(|p| (p, false)));
    let mut count = 0;
    for (path, expected) in cases {
        count += 1;
        let value = read_json(&path);
        let by_schema = validator.is_valid(&value);
        let by_rust = Envelope::from_value(value.clone());
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if by_schema != expected {
            let errors: Vec<String> = validator
                .iter_errors(&value)
                .map(|e| e.to_string())
                .collect();
            disagreements.push(format!(
                "{name}: schema says {by_schema}, expected {expected} {errors:?}"
            ));
        }
        if by_rust.is_ok() != by_schema {
            disagreements.push(format!(
                "{name}: schema says {by_schema}, Rust says {by_rust:?}"
            ));
        }
        if let Err(err) = &by_rust {
            let message = err.to_string();
            match expected_rust_error(&name) {
                Some(part) if message.contains(part) => {}
                part => disagreements.push(format!(
                    "{name}: Rust refused it for {message:?}, expected {part:?}"
                )),
            }
        }
    }
    assert!(count >= 16, "fixtures went missing: only {count} files");
    assert!(disagreements.is_empty(), "{}", disagreements.join("\n"));
}

fn routine_output() -> Value {
    let mut document = read_json(&examples()[0]);
    let run = serde_json::json!({
        "agentId":"reviewer", "agentName":"Reviewer", "taskId":"audit", "runId":"run-1",
        "trigger":"manual", "startedAt":"2026-12-16T10:00:00Z", "endedAt":"2026-12-16T10:02:11Z"
    });
    document["provenance"]["origin"] = serde_json::json!({"chatId":"chat-1","agentRun":run});
    document["provenance"]["runOutputs"] = serde_json::json!([{
        "versionId":document["versions"][0]["id"],
        "invocation":{"agentRun":run, "chatId":"chat-1", "model":"local/test", "effort":"think", "place":"machine"}
    }]);
    document
}

#[test]
fn routine_output_shape_matches_the_published_schema() {
    let schema = validator();
    let valid = routine_output();
    assert!(schema.is_valid(&valid));
    let envelope = Envelope::from_value(valid.clone()).unwrap();
    assert_eq!(serde_json::to_value(envelope).unwrap(), valid);
    let reject = |value: Value| {
        assert!(!schema.is_valid(&value));
        assert!(Envelope::from_value(value).is_err());
    };
    for (field, bad) in [
        ("", Value::Null),
        ("/0/versionId", "bad".into()),
        ("/0/invocation/effort", "unknown".into()),
        ("/0/invocation/place", "cloud".into()),
        ("/0/invocation/chatId", "".into()),
        ("/0/invocation/model", "".into()),
        ("/0/invocation/model", "é".repeat(513).into()),
        ("/0/invocation/agentRun/agentName", "x".repeat(201).into()),
    ] {
        let mut value = valid.clone();
        *value["provenance"]["runOutputs"]
            .pointer_mut(field)
            .unwrap() = bad;
        reject(value);
    }
    for field in ["", "/invocation", "/invocation/agentRun"] {
        let mut value = valid.clone();
        value["provenance"]["runOutputs"][0]
            .pointer_mut(field)
            .unwrap()["unexpected"] = true.into();
        reject(value);
    }
    let mut missing = valid;
    missing["provenance"]["runOutputs"][0]["invocation"]["agentRun"]
        .as_object_mut()
        .unwrap()
        .remove("taskId");
    reject(missing);
}

#[test]
fn bindings_are_unique_per_run_not_per_version_and_never_rewrite_the_birth_record() {
    let mut value = routine_output();
    let mut second = value["provenance"]["runOutputs"][0].clone();
    second["invocation"]["agentRun"]["runId"] = "run-2".into();
    second["invocation"]["agentRun"]["agentName"] = "Renamed".into();
    value["provenance"]["runOutputs"]
        .as_array_mut()
        .unwrap()
        .push(second);
    let valid = Envelope::from_value(value.clone()).unwrap();
    let outputs = valid.provenance.run_outputs.unwrap();
    assert_eq!(outputs[0].version_id, outputs[1].version_id);
    assert_ne!(outputs[0].version_id, valid.head);
    for (field, bad) in [
        ("/1/versionId", value["id"].clone()),
        ("/1/invocation/agentRun/taskId", "different".into()),
        ("/1/invocation/agentRun/agentId", "other".into()),
        ("/1/invocation/agentRun/runId", "run-1".into()),
        ("/0/versionId", value["head"].clone()),
        ("/0/invocation/chatId", "other-chat".into()),
    ] {
        let mut invalid = value.clone();
        *invalid["provenance"]["runOutputs"]
            .pointer_mut(field)
            .unwrap() = bad;
        assert!(
            matches!(
                Envelope::from_value(invalid),
                Err(EnvelopeError::Invalid { .. })
            ),
            "{field}"
        );
    }
    value["provenance"]
        .as_object_mut()
        .unwrap()
        .remove("origin");
    assert!(Envelope::from_value(value).is_err());
}

#[test]
fn both_examples_pass_the_semantic_checks() {
    for path in examples() {
        let text = std::fs::read_to_string(&path).expect("example");
        let envelope =
            Envelope::from_json(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        envelope.validate().expect("semantic checks");
    }
}

#[test]
fn the_examples_round_trip_through_the_rust_types() {
    for path in examples() {
        let value = read_json(&path);
        let envelope = Envelope::from_value(value.clone()).expect("example reads");
        let written: Value = serde_json::from_str(&envelope.to_json()).expect("written JSON");
        assert_eq!(written, value, "{} changed on a round trip", path.display());
    }
}

#[test]
fn a_newer_schema_version_is_reported_as_such() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/invalid/schema-version-2.json");
    match Envelope::from_value(read_json(&path)) {
        Err(EnvelopeError::UnsupportedVersion { found }) => assert_eq!(found, 2),
        other => panic!("expected an unsupported version, got {other:?}"),
    }
}

/// The three enums of `$defs.artifactType.oneOf`, in order.
fn schema_type_groups(schema: &Value) -> Vec<Vec<String>> {
    schema["$defs"]["artifactType"]["oneOf"]
        .as_array()
        .expect("oneOf")
        .iter()
        .map(|group| {
            group["enum"]
                .as_array()
                .expect("enum")
                .iter()
                .map(|v| v.as_str().expect("string").to_string())
                .collect()
        })
        .collect()
}

/// The Rust types, grouped the same way and in declaration order.
fn rust_type_groups() -> Vec<Vec<String>> {
    let mut groups: BTreeMap<u8, Vec<String>> = BTreeMap::new();
    for t in ArtifactType::ALL {
        let key = match t.group() {
            TypeGroup::User => 0,
            TypeGroup::Internal => 1,
            TypeGroup::Hub => 2,
        };
        // The serde name, which is what manifests contain.
        let name = serde_json::to_value(t)
            .expect("type")
            .as_str()
            .expect("string")
            .to_string();
        assert_eq!(name, t.as_str());
        groups.entry(key).or_default().push(name);
    }
    groups.into_values().collect()
}

#[test]
fn rust_types_equal_the_schema_types_in_order() {
    let schema_groups = schema_type_groups(&schema());
    assert_eq!(rust_type_groups(), schema_groups);
    assert_eq!(
        schema_groups.iter().map(Vec::len).collect::<Vec<_>>(),
        [15, 12, 4]
    );
}

#[test]
fn the_type_comparison_fails_when_one_side_gains_a_type() {
    let mut schema = schema();
    schema["$defs"]["artifactType"]["oneOf"][0]["enum"]
        .as_array_mut()
        .expect("enum")
        .push("spreadsheet".into());
    assert_ne!(rust_type_groups(), schema_type_groups(&schema));
}

#[test]
fn extensions_survive_a_rewrite() {
    let path = repo().join("docs/schemas/examples/document.artifact.json");
    let original = read_json(&path);
    let mut envelope = Envelope::from_value(original.clone()).expect("example");
    let mut with_unknown = original.clone();
    with_unknown["extensions"]["org:somethingNew"] =
        serde_json::json!({"nested": [1, "two", null]});
    let mut envelope_unknown =
        Envelope::from_value(with_unknown.clone()).expect("unknown org: key reads");

    envelope.title = "Conformidade com o Regulamento da IA (revisto)".into();
    envelope_unknown.title = envelope.title.clone();
    let written: Value = serde_json::from_str(
        &Envelope::from_json(&envelope.to_json())
            .expect("rewrite")
            .to_json(),
    )
    .expect("json");
    let written_unknown: Value = serde_json::from_str(&envelope_unknown.to_json()).expect("json");

    assert_eq!(
        written["title"],
        "Conformidade com o Regulamento da IA (revisto)"
    );
    assert_eq!(written["extensions"], original["extensions"]);
    assert_eq!(written["extensions"]["org:costCenter"], "CC-104");
    assert_eq!(written_unknown["extensions"], with_unknown["extensions"]);
}

#[test]
fn an_extension_key_without_a_namespace_is_rejected() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/invalid/extension-without-namespace.json");
    let err = Envelope::from_value(read_json(&path)).expect_err("rejected");
    assert!(err.to_string().contains("costCenter"), "{err}");
}

/// A code task's artifact names the task and its repository (R3.11): both sides accept
/// `origin.repoId`, keep it on a round trip, and still refuse an origin field neither defines.
#[test]
fn a_code_task_origin_with_its_repository_is_valid_on_both_sides() {
    let validator = validator();
    let mut value = read_json(&examples()[0]);
    value["provenance"]["origin"] = serde_json::json!({
        "chatId": "c-71f0a2",
        "codeTaskId": "0b9e5c1d-6a1f-4c55-9f0e-2d4b8a7c6e10",
        "repoId": "4f2a9c3e-1b7d-4e8a-a6c5-9d0f3b2e1a77"
    });
    assert!(validator.is_valid(&value), "the schema refuses repoId");
    let envelope = Envelope::from_value(value.clone()).expect("Rust reads repoId");
    envelope.validate().expect("semantic checks");
    let written: Value = serde_json::from_str(&envelope.to_json()).expect("written JSON");
    assert_eq!(written, value);

    value["provenance"]["origin"]["repository"] = Value::from("shop-api");
    assert!(!validator.is_valid(&value));
    assert!(Envelope::from_value(value).is_err());
}

/// An agent run's origin (R6.8): both sides accept `origin.agentRun` with its fields, keep it on
/// a round trip, and refuse an unknown trigger, an unknown field and a missing agent name.
#[test]
fn an_agent_run_origin_is_valid_on_both_sides() {
    let validator = validator();
    let mut value = read_json(&examples()[0]);
    value["provenance"]["origin"] = serde_json::json!({
        "chatId": "c-71f0a2",
        "agentRun": {
            "agentId": "noticias",
            "agentName": "Notícias",
            "runId": "0b9e5c1d-6a1f-4c55-9f0e-2d4b8a7c6e10",
            "taskId": "t1",
            "trigger": "manual",
            "startedAt": "2026-12-17T09:00:00Z",
            "endedAt": "2026-12-17T09:00:41Z"
        }
    });
    assert!(validator.is_valid(&value), "the schema refuses agentRun");
    let envelope = Envelope::from_value(value.clone()).expect("Rust reads agentRun");
    envelope.validate().expect("semantic checks");
    let written: Value = serde_json::from_str(&envelope.to_json()).expect("written JSON");
    assert_eq!(written, value);

    let refused = |change: &dyn Fn(&mut Value)| {
        let mut bad = value.clone();
        change(&mut bad["provenance"]["origin"]["agentRun"]);
        assert!(!validator.is_valid(&bad), "the schema accepts {bad}");
        assert!(
            Envelope::from_value(bad.clone())
                .and_then(|e| e.validate())
                .is_err(),
            "Rust accepts {bad}"
        );
    };
    refused(&|run| run["trigger"] = Value::from("cron"));
    refused(&|run| run["agent"] = Value::from("x"));
    refused(&|run| run["agentName"] = Value::from(""));
    refused(&|run| {
        run.as_object_mut().unwrap().remove("endedAt");
    });
}
