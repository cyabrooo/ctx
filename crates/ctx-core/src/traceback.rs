//! Stack trace parsers. All of them work line by line and never fail: unknown lines are
//! simply not frames. Frames are returned innermost first.

use regex::Regex;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Python,
    Pytest,
    V8,
    Gecko,
    Java,
    Go,
    Rust,
    Ruby,
    Php,
    DotNet,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub format: Format,
    pub path: String,
    pub line: u32,
}

/// Patterns are tried in order; the first match wins. Each has groups `p` and `l`.
static PATTERNS: LazyLock<Vec<(Format, Regex)>> = LazyLock::new(|| {
    let p = |f, re: &str| (f, Regex::new(re).unwrap());
    vec![
        p(Format::Python, r#"^\s*File "(?P<p>[^"]+)", line (?P<l>\d+)"#),
        p(Format::DotNet, r"^\s*at .+ in (?P<p>.+):line (?P<l>\d+)\s*$"),
        p(
            Format::Java,
            r"^\s*at (?:[\w.-]+/)*(?P<c>[\w$.]+)\.[\w$<>]+\((?P<p>\w+\.(?:java|kt|scala|groovy)):(?P<l>\d+)\)",
        ),
        p(Format::Rust, r"^\s+at (?P<p>\S+\.rs):(?P<l>\d+)(?::\d+)?\s*$"),
        p(
            Format::V8,
            r"^\s*(?:at |❯ ).*?\(?(?P<p>(?:file://|webpack://|[A-Za-z]:[\\/])?[^\s():]+):(?P<l>\d+):\d+\)?\s*$",
        ),
        p(Format::Go, r"^\s+(?P<p>\S+\.go):(?P<l>\d+)(?: \+0x[0-9a-f]+)?\s*$"),
        p(Format::Rust, r"panicked at (?:'.*', )?(?P<p>[^\s:]+\.rs):(?P<l>\d+):\d+"),
        p(Format::Ruby, r"^\s*(?:\d+: )?(?:from )?(?P<p>[^\s:]+\.(?:rb|rake|erb)):(?P<l>\d+):in "),
        p(Format::Php, r"^\s*#\d+ (?P<p>[^\s(]+\.(?:php|phtml))\((?P<l>\d+)\)"),
        p(Format::Php, r"\bin (?P<p>[^\s:]+\.(?:php|phtml))(?::| on line )(?P<l>\d+)"),
        p(Format::Gecko, r"^[^\s@]*@(?P<p>\S+?):(?P<l>\d+):\d+\s*$"),
        p(Format::Pytest, r"^(?P<p>[^\s:]+\.pyi?):(?P<l>\d+): "),
    ]
});

pub fn parse(text: &str) -> Vec<Frame> {
    let mut frames: Vec<Frame> = text.lines().filter_map(parse_line).collect();
    // Python prints the innermost frame last, everyone else first.
    if frames.iter().any(|f| matches!(f.format, Format::Python | Format::Pytest)) {
        frames.reverse();
    }
    frames
}

pub fn parse_line(line: &str) -> Option<Frame> {
    if line.len() > 2000 {
        return None;
    }
    PATTERNS.iter().find_map(|(format, re)| {
        let c = re.captures(line)?;
        let mut path = clean(&c["p"]);
        if *format == Format::Java {
            // The file name alone is ambiguous; the class name carries the package.
            let class = c["c"].to_string();
            if let Some((package, _)) = class.rsplit_once('.') {
                path = format!("{}/{path}", package.replace('.', "/"));
            }
        }
        Some(Frame { format: *format, path, line: c["l"].parse().ok()? })
    })
}

fn clean(p: &str) -> String {
    let p = p.replace('\\', "/");
    let p = p.strip_prefix("file://").unwrap_or(&p);
    let p = match p.split_once("://") {
        // http://host/path, webpack://name/./path
        Some((_, rest)) => rest.split_once('/').map_or(rest, |x| x.1),
        None => p,
    };
    let p = p.split(['?', '#']).next().unwrap_or(p);
    p.trim_start_matches("./").to_string()
}

/// Code nobody edits from within the repository.
pub fn is_foreign(path: &str) -> bool {
    ["node_modules/", "site-packages/", "dist-packages/", "/lib/python", "node:", "<", "/rustc/", "/usr/lib/"]
        .iter()
        .any(|m| path.contains(m))
}
