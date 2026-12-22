#![allow(dead_code)]
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A throw-away Git repository driven through the real binary.
pub struct Sandbox {
    pub dir: tempfile::TempDir,
}

impl Sandbox {
    pub fn new(files: &[(&str, &str)]) -> Sandbox {
        let s = Sandbox { dir: tempfile::tempdir().unwrap() };
        s.git(&["init", "-q", "-b", "main"]);
        for (p, c) in files {
            s.write(p, c);
        }
        s.commit("init");
        s
    }

    pub fn path(&self) -> PathBuf {
        self.dir.path().to_path_buf()
    }

    pub fn write(&self, path: &str, content: &str) {
        let p = self.dir.path().join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, content).unwrap();
    }

    pub fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.dir.path().join(path)).unwrap()
    }

    pub fn git(&self, args: &[&str]) -> String {
        let o = Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.autocrlf=false",
            ])
            .args(args)
            .current_dir(self.dir.path())
            // Fixed dates give fixed commit hashes, which golden files rely on.
            .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
            .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
            .output()
            .unwrap();
        assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8(o.stdout).unwrap().trim().to_string()
    }

    pub fn commit(&self, msg: &str) -> String {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", msg]);
        self.git(&["rev-parse", "HEAD"])
    }

    pub fn ctx_raw(&self, args: &[&str], stdin: &str) -> Output {
        use std::io::Write;
        let mut c = Command::new(env!("CARGO_BIN_EXE_ctx"))
            .args(args)
            .current_dir(self.dir.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // The process may exit before reading everything; that is its right.
        let _ = c.stdin.take().unwrap().write_all(stdin.as_bytes());
        c.wait_with_output().unwrap()
    }

    /// Runs ctx, expects the given exit code and returns stdout.
    pub fn ctx(&self, code: i32, args: &[&str]) -> String {
        let o = self.ctx_raw(args, "");
        let (out, err) = (String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        assert_eq!(o.status.code(), Some(code), "ctx {args:?}\nstdout: {out}\nstderr: {err}");
        out.into_owned()
    }

    pub fn json(&self, code: i32, args: &[&str]) -> serde_json::Value {
        let out = self.ctx(code, args);
        serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"))
    }
}

pub fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

/// The fixture project `shop` as a fresh repository.
pub fn shop() -> Sandbox {
    fn copy(from: &Path, rel: &str, files: &mut Vec<(String, String)>) {
        for e in std::fs::read_dir(from).unwrap() {
            let e = e.unwrap();
            let name = format!("{rel}{}", e.file_name().to_string_lossy());
            if e.path().is_dir() {
                copy(&e.path(), &format!("{name}/"), files);
            } else {
                files.push((name, std::fs::read_to_string(e.path()).unwrap().replace("\r\n", "\n")));
            }
        }
    }
    let mut files = Vec::new();
    copy(&fixture("shop"), "", &mut files);
    let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    Sandbox::new(&refs)
}
