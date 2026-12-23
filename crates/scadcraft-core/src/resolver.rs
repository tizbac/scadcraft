//! File resolution for `include` / `use` and `import`.
//!
//! The evaluator never touches the filesystem itself: hosts provide a
//! [`FileResolver`]. SCADCraft ships a map-backed resolver (browser, tests) and
//! a disk-backed resolver (native CLI) that also records dependencies.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use openrscad_eval::{FileResolver, LoadedFile};

/// An in-memory resolver used by the web build, embedders and tests.
#[derive(Debug, Clone, Default)]
pub struct MapResolver {
    files: HashMap<String, String>,
    bins: HashMap<String, Vec<u8>>,
}

impl MapResolver {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_file(&mut self, name: impl Into<String>, source: impl Into<String>) {
        self.files.insert(name.into(), source.into());
    }

    pub fn insert_bytes(&mut self, name: impl Into<String>, bytes: impl Into<Vec<u8>>) {
        self.bins.insert(name.into(), bytes.into());
    }

    pub fn with_files<I, N, S>(files: I) -> Self
    where
        I: IntoIterator<Item = (N, S)>,
        N: Into<String>,
        S: Into<String>,
    {
        let mut r = Self::new();
        for (n, s) in files {
            r.insert_file(n, s);
        }
        r
    }

    pub fn with_bytes<I, N>(bins: I) -> Self
    where
        I: IntoIterator<Item = (N, Vec<u8>)>,
        N: Into<String>,
    {
        let mut r = Self::new();
        for (n, b) in bins {
            r.insert_bytes(n, b);
        }
        r
    }

    fn resolve_key<'a, T>(
        map: &'a HashMap<String, T>,
        path: &str,
        from_dir: &str,
    ) -> Option<String> {
        if map.contains_key(path) {
            return Some(path.to_string());
        }
        let joined = if from_dir.is_empty() || from_dir == "." {
            path.to_string()
        } else {
            format!("{from_dir}/{path}")
        };
        let cleaned = normalize_relative(&joined);
        let candidates = [joined, cleaned, path.trim_start_matches("./").to_string()];
        candidates.into_iter().find(|k| map.contains_key(k))
    }
}

impl FileResolver for MapResolver {
    fn load(&self, path: &str, from_dir: &str) -> Option<LoadedFile> {
        let key = Self::resolve_key(&self.files, path, from_dir)?;
        let source = self.files.get(&key)?.clone();
        let dir = key
            .rsplit_once('/')
            .map(|(d, _)| d.to_string())
            .unwrap_or_default();
        Some(LoadedFile { key, source, dir })
    }

    fn load_bytes(&self, path: &str, from_dir: &str) -> Option<Vec<u8>> {
        if let Some(key) = Self::resolve_key(&self.bins, path, from_dir) {
            return self.bins.get(&key).cloned();
        }
        let key = Self::resolve_key(&self.files, path, from_dir)?;
        self.files.get(&key).map(|s| s.as_bytes().to_vec())
    }
}

/// Collapse `.` and `..` segments without touching the filesystem. Keeps a
/// leading `/` for absolute paths.
fn normalize_relative(path: &str) -> String {
    let absolute = path.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|p| *p != "..") {
                    parts.pop();
                } else if !absolute {
                    parts.push("..");
                }
            }
            s => parts.push(s),
        }
    }
    let joined = parts.join("/");
    if absolute {
        format!("/{joined}")
    } else {
        joined
    }
}

/// Disk-backed resolver for native builds. Searches the including file's
/// directory first, then every supplied library directory (normally the
/// colon-separated `OPENSCADPATH`). Every successful read is recorded so the
/// CLI can write Make dependency rules.
#[derive(Debug, Default)]
pub struct DiskResolver {
    libs: Vec<PathBuf>,
    deps: RefCell<Vec<PathBuf>>,
}

impl DiskResolver {
    pub fn new(libs: Vec<PathBuf>) -> Self {
        Self {
            libs,
            deps: RefCell::new(Vec::new()),
        }
    }

    /// Build from `OPENSCADPATH`, falling back to OpenSCAD's user library path
    /// when the variable is unset.
    pub fn from_env() -> Self {
        let mut libs = Vec::new();
        if let Ok(paths) = std::env::var("OPENSCADPATH") {
            for p in paths.split(':').filter(|s| !s.is_empty()) {
                libs.push(PathBuf::from(p));
            }
        } else if let Some(home) = std::env::var_os("HOME") {
            let user = PathBuf::from(home).join(".local/share/OpenSCAD/libraries");
            if user.is_dir() {
                libs.push(user);
            }
            let shared = PathBuf::from("/usr/share/openscad/libraries");
            if shared.is_dir() {
                libs.push(shared);
            }
        }
        Self::new(libs)
    }

    pub fn dependencies(&self) -> Vec<PathBuf> {
        self.deps.borrow().clone()
    }

    fn candidates(&self, path: &str, from_dir: &str) -> Vec<PathBuf> {
        let p = Path::new(path);
        if p.is_absolute() {
            return vec![p.to_path_buf()];
        }
        std::iter::once(Path::new(from_dir).join(path))
            .chain(self.libs.iter().map(|l| l.join(path)))
            .collect()
    }

    fn record(&self, path: &Path) {
        let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let mut deps = self.deps.borrow_mut();
        if !deps.contains(&canon) {
            deps.push(canon);
        }
    }
}

impl FileResolver for DiskResolver {
    fn load(&self, path: &str, from_dir: &str) -> Option<LoadedFile> {
        for c in self.candidates(path, from_dir) {
            if let Ok(source) = std::fs::read_to_string(&c) {
                self.record(&c);
                let key = std::fs::canonicalize(&c)
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_else(|_| c.to_string_lossy().into_owned());
                let dir = c
                    .parent()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                return Some(LoadedFile { key, source, dir });
            }
        }
        None
    }

    fn load_bytes(&self, path: &str, from_dir: &str) -> Option<Vec<u8>> {
        for c in self.candidates(path, from_dir) {
            if let Ok(bytes) = std::fs::read(&c) {
                self.record(&c);
                return Some(bytes);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_resolver_resolves_relative_paths() {
        let r = MapResolver::with_files([("lib/util.scad", "x = 1;")]);
        let f = FileResolver::load(&r, "util.scad", "lib").expect("found");
        assert_eq!(f.source, "x = 1;");
        assert_eq!(f.dir, "lib");
        assert!(FileResolver::load(&r, "missing.scad", "lib").is_none());
    }

    #[test]
    fn normalizes_dot_segments() {
        assert_eq!(normalize_relative("a/./b/../c.scad"), "a/c.scad");
        assert_eq!(normalize_relative("/a/../b"), "/b");
    }
}
