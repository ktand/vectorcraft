//! Golden jobs: hand-written SVGs (`tests/golden/*.svg`) made into cut jobs, compared with the
//! jobs kept next to them (`*.job.json`). The same file always makes the same job. To accept a
//! change in the jobs, run `cargo test -p vectorcraft-cutting --test golden -- --ignored update_golden`
//! and review the diff.
// Integration tests: unwrapping and panicking on failure is fine here, unlike in shipped code (AGENTS.md › Robustness).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;

use serde_json::Value;
use vectorcraft_cutting::build_job;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("golden")
}

fn job_of(svg: &str) -> Value {
    let d = vectorcraft_svg::import(svg).unwrap();
    let job = build_job(&d).unwrap();
    let mut v = job.to_value();
    v["stats"] = job.stats().to_value();
    // Node ids depend on the importer's numbering, not on the job: leave them out.
    for p in v["paths"].as_array_mut().into_iter().flatten() {
        p["source"]["node"] = Value::Null;
    }
    for w in v["warnings"].as_array_mut().into_iter().flatten() {
        w["source"] = Value::Null;
    }
    round(&mut v);
    v
}

/// Numbers rounded to 1e-6 mm, so that the files don't change with the last bits of a float.
fn round(v: &mut Value) {
    match v {
        Value::Number(n) if !n.is_i64() && !n.is_u64() => {
            if let Some(f) = n.as_f64() {
                *v = serde_json::json!((f * 1e6).round() / 1e6);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(round),
        Value::Object(m) => m.values_mut().for_each(round),
        _ => {}
    }
}

/// The hand-written SVGs, in name order, each with the job it makes now (the same each time).
fn jobs_now() -> Vec<(PathBuf, Value)> {
    let mut inputs: Vec<PathBuf> =
        std::fs::read_dir(dir()).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "svg")).collect();
    inputs.sort();
    assert!(!inputs.is_empty());
    inputs
        .into_iter()
        .map(|svg| {
            let text = std::fs::read_to_string(&svg).unwrap();
            let got = job_of(&text);
            assert_eq!(got, job_of(&text), "{}: the same file makes the same job", svg.display());
            (svg, got)
        })
        .collect()
}

/// How a changed job is accepted.
const UPDATE: &str = "`cargo test -p vectorcraft-cutting --test golden -- --ignored update_golden`";

#[test]
fn golden_jobs() {
    for (svg, got) in jobs_now() {
        let want = svg.with_extension("job.json");
        let want_text = std::fs::read_to_string(&want).unwrap_or_else(|_| panic!("{} is missing: run {UPDATE}", want.display()));
        let want: Value = serde_json::from_str(&want_text).unwrap();
        assert_eq!(got, want, "{}: the job changed ({UPDATE} accepts it)", svg.display());
    }
}

/// Writes the jobs the SVGs make now over the kept ones.
#[test]
#[ignore = "rewrites the golden jobs: run it by name to accept a change, then review the diff"]
fn update_golden() {
    for (svg, got) in jobs_now() {
        let want = svg.with_extension("job.json");
        std::fs::write(&want, serde_json::to_string_pretty(&got).unwrap() + "\n").unwrap();
        println!("wrote {}", want.display());
    }
}
