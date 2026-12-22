use ctx_core::traceback::{Format, parse};
use std::path::Path;

/// Each fixture ends with `#= path:line …`, the expected frames, innermost first. Paths are
/// compared as suffixes because machine-specific prefixes are stripped later.
#[test]
fn all_ten_formats() {
    use Format::*;
    let cases = [
        ("python", Python),
        ("pytest", Pytest),
        ("v8", V8),
        ("gecko", Gecko),
        ("java", Java),
        ("go", Go),
        ("rust", Rust),
        ("ruby", Ruby),
        ("php", Php),
        ("dotnet", DotNet),
    ];
    for (name, format) in cases {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/traces/{name}.txt"));
        let text = std::fs::read_to_string(file).unwrap();
        let (trace, expected) = text.split_once("#= ").unwrap();
        let frames = parse(trace);
        let expected: Vec<&str> = expected.split_whitespace().collect();
        let got: Vec<String> = frames.iter().map(|f| format!("{}:{}", f.path, f.line)).collect();
        assert_eq!(got.len(), expected.len(), "{name}: {got:?}");
        for (g, e) in got.iter().zip(&expected) {
            assert!(g.ends_with(e), "{name}: {g} does not end with {e}");
        }
        assert!(frames.iter().all(|f| f.format == format), "{name}: {frames:?}");
    }
}

#[test]
fn prose_contains_no_frames() {
    let text = "Meet at 10:30 at the office.\nSee README.md:12 for details\nratio 3:4:5\nfoo@example.com\n";
    assert_eq!(parse(text), []);
}
