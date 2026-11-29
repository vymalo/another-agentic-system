//! The generated document's thread operations are the committed contract's
//! (`docs/api/chat-api.yaml`, ANR-1083). The generated side is `orch_api::openapi::document()`,
//! built from the axum handlers' `#[utoipa::path]` and the wire types' `ToSchema`; the committed
//! side is parsed from the YAML. Both are reduced to the same normal form, compared as JSON.
//!
//! # What is normalised, and why
//!
//! * **Path-level parameters are hoisted into each operation.** The YAML declares `ThreadId` once
//!   per path item (`parameters: [{$ref: '#/components/parameters/ThreadId'}]`); utoipa emits the
//!   parameter the handler takes in the operation. They are the same parameter.
//! * **`$ref`s to `#/components/parameters/*` and `#/components/responses/*` are resolved**, and a
//!   parameter's schema is resolved from `#/components/schemas/*` and inlined. The YAML writes a
//!   query enum inline and shares `Problem` as a response; utoipa writes a query enum as a
//!   component and a problem body as a schema reference.
//! * **A `$ref` is compared by its name**, not by the body it points at, for request and response
//!   bodies. The generated `Thread` and `ThreadExport` are the contract's shape, but the
//!   hand-written schemas carry the bounds and prose utoipa derives only from per-field attributes;
//!   slice 4 is the cutover that makes the bodies themselves the compared artifact. To still catch
//!   a changed field, a body schema is reduced to its **property names, required set and
//!   `additionalProperties`**.
//! * **`application/problem+json` bodies are compared by content type only.** The YAML inlines the
//!   RFC 9457 shape in the `Problem` response; the generated document references a `Problem`
//!   schema. The problem shape is not a thread field and is not this slice's drift.
//! * **`description` and `examples` are dropped.** utoipa cannot emit a `$ref` to a component
//!   example, and the YAML's descriptions are prose that slice 4 moves; the tags and summaries,
//!   which the contract does carry per operation, are kept and compared.
//! * **`format` is dropped.** utoipa derives `int64`, `uuid` and `date-time` from the Rust type;
//!   the YAML writes them where the prose needs them. A format is a representation detail, not a
//!   field of the operation.
//! * **`required: false` is dropped** (OpenAPI's default), a nullable type (`["string", "null"]`)
//!   is reduced to its type (the optionality is already said), and the `enum` and `required`
//!   arrays are sorted (they are sets).
//!
//! There is no `UPDATE_*` regeneration: the committed artifact is the hand-written YAML, which
//! this slice does not generate. A drift is fixed on the annotated side (or, when the contract
//! itself changed, in both).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use serde_json::{Map, Value, json};

/// The operations this slice annotates: `(path, method)`. `create` is not here: a thread is
/// created by the AG-UI run (`runAgent`), which is not a thread route of the resource API.
const ANNOTATED: [(&str, &str); 6] = [
    ("/api/threads", "get"),
    ("/api/threads/{threadId}", "get"),
    ("/api/threads/{threadId}", "patch"),
    ("/api/threads/{threadId}", "delete"),
    ("/api/threads/{threadId}/fork", "post"),
    ("/api/threads/{threadId}/export", "get"),
];

const METHODS: [&str; 8] = [
    "get", "put", "post", "delete", "options", "head", "patch", "trace",
];

fn committed() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../docs/api/chat-api.yaml")
}

fn generated() -> Value {
    serde_json::to_value(orch_api::openapi::document()).expect("the document serialises")
}

fn contract() -> Value {
    let text = std::fs::read_to_string(committed()).expect("docs/api/chat-api.yaml is readable");
    serde_norway::from_str(&text).expect("docs/api/chat-api.yaml is YAML")
}

/// The document reduced to the normal form described in the module comment.
fn normalise(document: &Value) -> Value {
    let mut paths = Map::new();
    for (path, item) in document["paths"]
        .as_object()
        .expect("a paths object")
        .iter()
    {
        let hoisted: Vec<Value> = item
            .get("parameters")
            .and_then(Value::as_array)
            .map(|parameters| {
                parameters
                    .iter()
                    .map(|parameter| normalise_parameter(document, parameter))
                    .collect()
            })
            .unwrap_or_default();
        let mut operations = Map::new();
        for method in METHODS {
            let Some(operation) = item.get(method) else {
                continue;
            };
            operations.insert(
                method.to_owned(),
                normalise_operation(document, operation, &hoisted),
            );
        }
        if !operations.is_empty() {
            paths.insert(path.clone(), Value::Object(operations));
        }
    }
    Value::Object(paths)
}

fn normalise_operation(document: &Value, operation: &Value, hoisted: &[Value]) -> Value {
    let mut out = Map::new();
    if let Some(tags) = operation.get("tags").and_then(Value::as_array) {
        let mut tags = tags.clone();
        tags.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
        out.insert("tags".to_owned(), Value::Array(tags));
    }
    if let Some(summary) = operation.get("summary") {
        out.insert("summary".to_owned(), summary.clone());
    }
    if let Some(id) = operation.get("operationId") {
        out.insert("operationId".to_owned(), id.clone());
    }
    let mut parameters: Vec<Value> = hoisted.to_vec();
    if let Some(list) = operation.get("parameters").and_then(Value::as_array) {
        parameters.extend(list.iter().map(|p| normalise_parameter(document, p)));
    }
    parameters.sort_by(|a, b| {
        (a["in"].as_str(), a["name"].as_str()).cmp(&(b["in"].as_str(), b["name"].as_str()))
    });
    out.insert("parameters".to_owned(), Value::Array(parameters));
    if let Some(body) = operation.get("requestBody") {
        out.insert("requestBody".to_owned(), normalise_body(document, body));
    }
    let mut responses = Map::new();
    for (status, response) in operation["responses"]
        .as_object()
        .expect("a responses object")
    {
        responses.insert(status.clone(), normalise_response(document, response));
    }
    out.insert("responses".to_owned(), Value::Object(responses));
    Value::Object(out)
}

fn normalise_parameter(document: &Value, parameter: &Value) -> Value {
    let parameter = resolve(document, parameter, "parameters");
    let mut out = Map::new();
    out.insert("name".to_owned(), parameter["name"].clone());
    out.insert("in".to_owned(), parameter["in"].clone());
    if parameter.get("required") == Some(&Value::Bool(true)) {
        out.insert("required".to_owned(), Value::Bool(true));
    }
    out.insert(
        "schema".to_owned(),
        normalise_schema(document, &parameter["schema"], true),
    );
    Value::Object(out)
}

fn normalise_body(document: &Value, body: &Value) -> Value {
    let mut out = Map::new();
    out.insert(
        "required".to_owned(),
        body.get("required").cloned().unwrap_or(Value::Bool(false)),
    );
    // A request body may document no content at all (`authorizeUserToolServer` says a body is not
    // read); it still normalises, so that the whole document can be walked.
    let mut content = Map::new();
    if let Some(written) = body.get("content").and_then(Value::as_object) {
        for (content_type, media) in written {
            content.insert(
                content_type.clone(),
                json!({ "schema": body_schema(document, &media["schema"]) }),
            );
        }
    }
    out.insert("content".to_owned(), Value::Object(content));
    Value::Object(out)
}

fn normalise_response(document: &Value, response: &Value) -> Value {
    let response = resolve(document, response, "responses");
    let mut out = Map::new();
    if let Some(headers) = response.get("headers").and_then(Value::as_object) {
        let mut normalised = Map::new();
        for (name, header) in headers {
            normalised.insert(
                name.clone(),
                normalise_schema(document, &header["schema"], false),
            );
        }
        out.insert("headers".to_owned(), Value::Object(normalised));
    }
    if let Some(content) = response.get("content").and_then(Value::as_object) {
        let mut normalised = Map::new();
        for (content_type, media) in content {
            let schema = if content_type == "application/problem+json" {
                Value::String("problem".to_owned())
            } else {
                body_schema(document, &media["schema"])
            };
            normalised.insert(content_type.clone(), json!({ "schema": schema }));
        }
        out.insert("content".to_owned(), Value::Object(normalised));
    }
    Value::Object(out)
}

/// A body schema, reduced to the reference's name and the fields a client sees: the property
/// names, the required set and `additionalProperties`. An array is reduced the same way through
/// its items.
fn body_schema(document: &Value, schema: &Value) -> Value {
    if let Some(name) = schema.get("$ref").and_then(Value::as_str) {
        let target = resolve_schema(document, name);
        let mut out = Map::new();
        out.insert(
            "$ref".to_owned(),
            Value::String(schema_name(name).to_owned()),
        );
        if let Some(properties) = target.get("properties").and_then(Value::as_object) {
            let mut names: Vec<Value> = properties
                .keys()
                .map(|k| Value::String(k.clone()))
                .collect();
            names.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
            out.insert("properties".to_owned(), Value::Array(names));
        }
        if let Some(required) = target.get("required").and_then(Value::as_array) {
            let mut required = required.clone();
            required.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
            out.insert("required".to_owned(), Value::Array(required));
        }
        if let Some(additional) = target.get("additionalProperties") {
            out.insert("additionalProperties".to_owned(), additional.clone());
        }
        return Value::Object(out);
    }
    if schema.get("type").and_then(Value::as_str) == Some("array") {
        return json!({ "type": "array", "items": body_schema(document, &schema["items"]) });
    }
    let mut out = Map::new();
    if let Some(kind) = schema.get("type") {
        out.insert("type".to_owned(), kind.clone());
    }
    Value::Object(out)
}

/// A parameter or header schema, with its reference resolved and the representation details
/// dropped.
fn normalise_schema(document: &Value, schema: &Value, resolve_reference: bool) -> Value {
    if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
        if resolve_reference && reference.starts_with("#/components/schemas/") {
            // A referenced schema, with the sibling keys the writer put beside the reference
            // (`default` on a query enum, for instance): the same schema, written twice.
            let mut merged = resolve_schema(document, reference);
            if let (Some(target), Some(written)) = (merged.as_object_mut(), schema.as_object()) {
                for (key, value) in written {
                    if key != "$ref" {
                        target.insert(key.clone(), value.clone());
                    }
                }
            }
            return normalise_schema(document, &merged, true);
        }
        return json!({ "$ref": schema_name(reference) });
    }
    let mut out = Map::new();
    for key in [
        "minimum",
        "maximum",
        "exclusiveMinimum",
        "exclusiveMaximum",
        "minLength",
        "maxLength",
        "pattern",
        "default",
        "const",
        "additionalProperties",
    ] {
        if let Some(value) = schema.get(key) {
            out.insert(key.to_owned(), value.clone());
        }
    }
    // A nullable type is the same type: `required: false` (or an absent member) already says the
    // value may be missing, and utoipa writes `["string", "null"]` for an `Option<String>` where
    // the YAML writes `string`.
    if let Some(kind) = schema.get("type") {
        let mut kinds: Vec<&str> = match kind {
            Value::Array(values) => values
                .iter()
                .filter_map(Value::as_str)
                .filter(|kind| *kind != "null")
                .collect(),
            Value::String(kind) => vec![kind.as_str()],
            _ => Vec::new(),
        };
        kinds.sort_unstable();
        let value = match kinds.as_slice() {
            [] => None,
            [one] => Some(Value::String((*one).to_owned())),
            many => Some(Value::Array(
                many.iter()
                    .map(|kind| Value::String((*kind).to_owned()))
                    .collect(),
            )),
        };
        if let Some(value) = value {
            out.insert("type".to_owned(), value);
        }
    }
    if let Some(values) = schema.get("enum").and_then(Value::as_array) {
        let mut values = values.clone();
        values.sort_by_key(|v| v.to_string());
        out.insert("enum".to_owned(), Value::Array(values));
    }
    if let Some(items) = schema.get("items") {
        out.insert(
            "items".to_owned(),
            normalise_schema(document, items, resolve_reference),
        );
    }
    if let Some(required) = schema.get("required").and_then(Value::as_array) {
        let mut required = required.clone();
        required.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
        out.insert("required".to_owned(), Value::Array(required));
    }
    if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
        let mut normalised = Map::new();
        for (name, property) in properties {
            normalised.insert(
                name.clone(),
                normalise_schema(document, property, resolve_reference),
            );
        }
        out.insert("properties".to_owned(), Value::Object(normalised));
    }
    for key in ["oneOf", "anyOf", "allOf"] {
        if let Some(variants) = schema.get(key).and_then(Value::as_array) {
            let variants: Vec<Value> = variants
                .iter()
                .map(|variant| normalise_schema(document, variant, resolve_reference))
                .collect();
            out.insert(key.to_owned(), Value::Array(variants));
        }
    }
    Value::Object(out)
}

fn resolve(document: &Value, value: &Value, section: &str) -> Value {
    let Some(reference) = value.get("$ref").and_then(Value::as_str) else {
        return value.clone();
    };
    let name = schema_name(reference);
    document["components"][section]
        .get(name)
        .cloned()
        .unwrap_or_else(|| panic!("{reference} is in the document"))
}

fn resolve_schema(document: &Value, reference: &str) -> Value {
    let name = schema_name(reference);
    document["components"]["schemas"]
        .get(name)
        .cloned()
        .unwrap_or_else(|| panic!("{reference} is in the document"))
}

fn schema_name(reference: &str) -> &str {
    reference.rsplit('/').next().unwrap_or(reference)
}

/// The generated paths, each restricted to the operations the generated document has, looked up
/// in the committed contract.
fn contract_subset(contract: &Value, generated: &Value) -> Value {
    let mut out = Map::new();
    for (path, operations) in generated.as_object().expect("a paths object") {
        let mut selected = Map::new();
        for method in operations.as_object().expect("an operations object").keys() {
            assert!(
                contract.get(path).is_some(),
                "docs/api/chat-api.yaml has no path {path}"
            );
            let operation = &contract[path][method];
            assert!(
                !operation.is_null(),
                "docs/api/chat-api.yaml has no {method} {path}"
            );
            selected.insert(method.clone(), operation.clone());
        }
        out.insert(path.clone(), Value::Object(selected));
    }
    Value::Object(out)
}

/// The generated document annotates exactly the six operations of this slice, and no other route.
#[test]
fn the_generated_document_has_exactly_the_annotated_operations() {
    let generated = generated();
    let mut operations = Vec::new();
    for (path, item) in generated["paths"].as_object().expect("a paths object") {
        for method in item.as_object().expect("a path item").keys() {
            operations.push(format!("{method} {path}"));
        }
    }
    operations.sort();
    let mut expected: Vec<String> = ANNOTATED
        .iter()
        .map(|(path, method)| format!("{method} {path}"))
        .collect();
    expected.sort();
    expected.dedup();
    assert_eq!(operations, expected);
}

/// The generated thread operations equal the committed contract's, in the normal form above.
#[test]
fn the_thread_operations_are_the_committed_contracts() {
    let generated = normalise(&generated());
    let contract = normalise(&contract());
    let expected = contract_subset(&contract, &generated);
    assert_eq!(
        generated, expected,
        "the generated thread operations drifted from docs/api/chat-api.yaml"
    );
}
