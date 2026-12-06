//! Task 1.3.6: the recorded hashes in templates/hashes.json match the files,
//! and an edited copy is detected.

mod common;

use std::fs;
use std::path::Path;

use common::templates_dir;
use trayse_templates::manifest;

#[test]
fn recorded_hashes_match_files() {
    let problems = manifest::check(&templates_dir()).unwrap();
    assert!(problems.is_empty(), "{problems:#?}");
    let m = manifest::read(&templates_dir()).unwrap();
    for id in [
        "crypto.price_at_time.gte@1",
        "crypto.price_at_time.lt@1",
        "football.match_result.ft@1",
        "football.total_goals.ou@1",
        "football.btts@1",
    ] {
        assert!(m.templates.contains_key(id), "{id} not recorded");
    }
    assert_eq!(m.templates.len(), 5);
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let name = e.file_name();
        if name == "node_modules" {
            continue;
        }
        if e.file_type().unwrap().is_dir() {
            copy_tree(&e.path(), &to.join(&name));
        } else {
            fs::copy(e.path(), to.join(&name)).unwrap();
        }
    }
}

#[test]
fn edited_copy_is_detected() {
    let tmp =
        std::env::temp_dir().join(format!("trayse-templates-hash-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    copy_tree(&templates_dir(), &tmp);
    assert!(manifest::check(&tmp).unwrap().is_empty());

    // Reformatting alone is not a change.
    let f = tmp.join("football.btts/1.json");
    let text = fs::read_to_string(&f).unwrap();
    let canonical = trayse_commit::canonicalize(text.as_bytes()).unwrap();
    fs::write(&f, canonical).unwrap();
    assert!(manifest::check(&tmp).unwrap().is_empty());

    // Changing one word of a rule is.
    fs::write(
        &f,
        text.replacen("at least one goal", "at least two goals", 1),
    )
    .unwrap();
    let problems = manifest::check(&tmp).unwrap();
    assert_eq!(problems.len(), 1, "{problems:#?}");
    assert!(
        problems[0].contains("football.btts@1: MISMATCH"),
        "{}",
        problems[0]
    );

    // A file without a recorded hash, and a recorded hash without a file.
    fs::create_dir_all(tmp.join("football.btts.copy")).unwrap();
    let copy = text.replace(
        "\"template_id\": \"football.btts\"",
        "\"template_id\": \"football.btts.copy\"",
    );
    fs::write(tmp.join("football.btts.copy/1.json"), copy).unwrap();
    fs::remove_file(tmp.join("crypto.price_at_time.lt/1.json")).unwrap();
    let problems = manifest::check(&tmp).unwrap().join("\n");
    assert!(
        problems.contains("football.btts.copy@1: not recorded"),
        "{problems}"
    );
    assert!(
        problems.contains("crypto.price_at_time.lt@1: recorded but no file"),
        "{problems}"
    );

    // A file whose id does not match its path is an error.
    fs::write(tmp.join("football.btts.copy/1.json"), &text).unwrap();
    assert!(manifest::check(&tmp).is_err());

    fs::remove_dir_all(&tmp).unwrap();
}
