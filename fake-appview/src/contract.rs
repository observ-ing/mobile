//! Checks JSON against the appview's OpenAPI spec, vendored as
//! `openapi.json` (refresh it with `make openapi`), so the fake neither
//! serves what the real server wouldn't nor accepts what it would reject.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use serde_json::{Value, json};

pub struct Contract {
    spec: Value,
    validators: Mutex<HashMap<String, Arc<jsonschema::Validator>>>,
}

impl Contract {
    /// The spec vendored with this crate.
    pub fn bundled() -> Self {
        let spec = serde_json::from_str(include_str!("../openapi.json"))
            .expect("openapi.json is valid JSON");
        Self {
            spec,
            validators: Mutex::new(HashMap::new()),
        }
    }

    /// Check a JSON request body sent to `method` `path`, where `path` is the
    /// spec's template, such as `/api/occurrences`.
    pub fn check_request(&self, method: &str, path: &str, body: &Value) -> Result<(), String> {
        let schema =
            &self.operation(method, path)?["requestBody"]["content"]["application/json"]["schema"];
        self.check(schema, body)
    }

    /// Check a 200 response from `method` `path`.
    pub fn check_response(&self, method: &str, path: &str, body: &Value) -> Result<(), String> {
        let operation = self.operation(method, path)?;
        self.check(
            &operation["responses"]["200"]["content"]["application/json"]["schema"],
            body,
        )
    }

    fn operation(&self, method: &str, path: &str) -> Result<&Value, String> {
        let operation = &self.spec["paths"][path][method];
        if operation.is_null() {
            return Err(format!("the spec has no {method} {path}"));
        }
        Ok(operation)
    }

    fn check(&self, schema: &Value, value: &Value) -> Result<(), String> {
        let Some(reference) = schema["$ref"].as_str() else {
            return Err(format!("expected a $ref schema, found {schema}"));
        };
        let validator = self.validator(reference)?;
        let errors: Vec<String> = validator
            .iter_errors(value)
            .map(|e| format!("{} at {}", e, e.instance_path()))
            .collect();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(format!("does not match {reference}: {}", errors.join("; ")))
        }
    }

    /// A validator for the component `reference` points to. The whole spec is
    /// the schema document, so `$ref`s between components resolve.
    fn validator(&self, reference: &str) -> Result<Arc<jsonschema::Validator>, String> {
        let mut validators = self.validators.lock().unwrap();
        if let Some(validator) = validators.get(reference) {
            return Ok(validator.clone());
        }
        let mut document = self.spec.clone();
        document["$ref"] = json!(reference);
        let validator = Arc::new(
            jsonschema::draft202012::new(&document)
                .map_err(|e| format!("can't build a validator for {reference}: {e}"))?,
        );
        validators.insert(reference.to_string(), validator.clone());
        Ok(validator)
    }
}
