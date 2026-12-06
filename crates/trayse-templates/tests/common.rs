//! Shared helpers for the integration tests and the vector example.
#![allow(dead_code)]

use std::path::PathBuf;

use trayse_commit::jcs::{self, Value};

pub fn templates_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../templates")
}

pub fn read_template(rel: &str) -> Vec<u8> {
    std::fs::read(templates_dir().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

pub struct Vector {
    pub name: String,
    pub template: String,
    pub params_json: String,
    pub derived_json: String,
    pub expect: Option<(String, Vec<String>)>,
    pub expect_error: Option<String>,
}

fn field<'a>(m: &'a [(String, Value)], k: &str) -> Option<&'a Value> {
    m.iter().find(|(n, _)| n == k).map(|(_, v)| v)
}

fn string(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        other => panic!("expected string, got {other:?}"),
    }
}

pub fn vectors() -> Vec<Vector> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/vectors/render.json");
    let Value::Array(items) = jcs::parse(&std::fs::read(path).unwrap()).unwrap() else {
        panic!("vectors: not an array")
    };
    items
        .iter()
        .map(|it| {
            let Value::Object(m) = it else {
                panic!("vector: not an object")
            };
            let expect = field(m, "expect").map(|e| {
                let Value::Object(e) = e else {
                    panic!("expect")
                };
                let Some(Value::Array(outs)) = field(e, "outcomes") else {
                    panic!("outcomes")
                };
                (
                    string(field(e, "question")),
                    outs.iter().map(|o| string(Some(o))).collect(),
                )
            });
            Vector {
                name: string(field(m, "name")),
                template: string(field(m, "template")),
                params_json: string(field(m, "params_json")),
                derived_json: string(field(m, "derived_json")),
                expect,
                expect_error: field(m, "expect_error").map(|v| string(Some(v))),
            }
        })
        .collect()
}
