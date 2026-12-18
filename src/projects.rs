use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fs, io::ErrorKind, path::Path, process::Command};

type CatalogResult<T> = Result<T, &'static str>;

pub fn load(root: &Path) -> CatalogResult<Vec<Project>> {
    let current = root.join("DevPanel/projects.json");
    match fs::read(&current) {
        Ok(data) => return serde_json::from_slice(&data).map_err(|_| "config"),
        Err(e) if e.kind() == ErrorKind::NotFound => (),
        Err(_) => return Err("config"),
    }
    let legacy = root.join("ProjectHub/settings.json");
    let data = match fs::read(legacy) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(_) => return Err("config"),
    };
    let items: Vec<Project> = serde_json::from_slice(&data).map_err(|_| "config")?;
    store(root, &items, false)?;
    Ok(items)
}

pub fn store(root: &Path, items: &[Project], replace: bool) -> CatalogResult<()> {
    let dir = root.join("DevPanel");
    fs::create_dir_all(&dir).map_err(|_| "config")?;
    let mut file = tempfile::NamedTempFile::new_in(&dir).map_err(|_| "config")?;
    serde_json::to_writer(&mut file, items).map_err(|_| "config")?;
    let target = dir.join("projects.json");
    if replace {
        file.persist(target).map_err(|_| "config")?;
    } else {
        file.persist_noclobber(target).map_err(|_| "config")?;
    }
    Ok(())
}

#[derive(Serialize, Deserialize, PartialEq, Clone)]
pub struct Project {
    pub path: String,
    pub wsl: bool,
}
pub fn cmd(prog: &str) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(prog);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    c
}
pub fn wsl_active() -> bool {
    if !cfg!(windows) {
        return false;
    }
    cmd("wsl.exe")
        .args(["--list", "--running", "--quiet"])
        .output()
        .is_ok_and(|o| {
            String::from_utf8_lossy(&o.stdout)
                .replace('\0', "")
                .lines()
                .any(|line| line.trim() == "Ubuntu")
        })
}
pub fn github_url(s: &str) -> Option<String> {
    let path = s
        .trim()
        .strip_prefix("https://github.com/")
        .or_else(|| s.trim().strip_prefix("git@github.com:"))?
        .trim_end_matches('/')
        .trim_end_matches(".git");
    let parts = path.split('/').collect::<Vec<_>>();
    if parts.len() != 2
        || parts.iter().any(|part| {
            part.is_empty()
                || part.starts_with('.')
                || !part
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b".-_".contains(&c))
        })
    {
        return None;
    }
    Some(path.into())
}
// Parse Linux paths lexically, even on a Windows host. Accept Explorer's Ubuntu shares.
pub fn wsl_root(input: &str) -> Option<String> {
    let converted;
    let path = if let Some(share) = input.strip_prefix(r"\\") {
        let mut parts = share.splitn(3, '\\');
        let host = parts.next()?;
        if !(host.eq_ignore_ascii_case("wsl.localhost") || host.eq_ignore_ascii_case("wsl$"))
            || !parts.next()?.eq_ignore_ascii_case("Ubuntu")
        {
            return None;
        }
        converted = format!("/{}", parts.next()?.replace('\\', "/"));
        &converted
    } else {
        input
    };
    if !path.starts_with('/') || path.contains('\\') || path.chars().any(char::is_control) {
        return None;
    }
    let mut root = String::new();
    for part in path.split('/') {
        match part {
            "" | "." => continue,
            ".." => return None,
            _ => {
                root.push('/');
                root.push_str(part);
            }
        }
    }
    (!root.is_empty()).then_some(root)
}

// find prints NUL-separated absolute .git markers, including the chosen folder itself.
pub fn merge_wsl(items: &mut Vec<Project>, root: &str, output: &[u8]) -> usize {
    let mut matched = 0;
    for marker in output.split(|&b| b == 0) {
        let Ok(marker) = std::str::from_utf8(marker) else {
            continue;
        };
        let Some(path) = marker.strip_suffix("/.git") else {
            continue;
        };
        if !(path == root || path.strip_prefix(root).is_some_and(|s| s.starts_with('/')))
            || wsl_root(path).as_deref() != Some(path)
        {
            continue;
        }
        matched += 1;
        let project = Project {
            path: path.to_owned(),
            wsl: true,
        };
        if !items.contains(&project) {
            items.push(project);
        }
    }
    matched
}

impl Project {
    pub fn valid(&self) -> bool {
        if self.wsl {
            cfg!(windows) && wsl_root(&self.path).as_deref() == Some(self.path.as_str())
        } else {
            let p = std::path::Path::new(&self.path);
            p.is_absolute() && p.join(".git").exists()
        }
    }
    fn git(&self, args: &[&str]) -> Option<String> {
        let mut c = if self.wsl {
            let mut c = cmd("wsl.exe");
            c.args(["-d", "Ubuntu", "--cd", &self.path, "--exec", "git"]);
            c
        } else {
            let mut c = cmd("git");
            c.current_dir(&self.path);
            c
        };
        let out = c
            .args([
                "--no-optional-locks",
                "--no-pager",
                "-c",
                "core.fsmonitor=false",
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "core.quotePath=false",
            ])
            .args(args)
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim_end().to_owned())
    }
    pub fn inspect(&self, id: usize, running: bool) -> Value {
        let name = self.path.rsplit(['\\', '/']).next().unwrap_or_default();
        let mut result = json!({"id":id,"name":name,"path":self.path,"wsl":self.wsl});
        if self.wsl && !running {
            result["error"] = json!("stopped");
            return result;
        }
        if !self.valid() {
            result["error"] = json!("missing");
            return result;
        }
        if let Some(status) = self.git(&[
            "status",
            "--porcelain=v1",
            "--branch",
            "--untracked-files=normal",
        ]) {
            // Keep branch and changes in one snapshot. Git prefixes an unborn
            // branch with a status message, which isn't part of the ref name.
            let mut lines = status.lines();
            let header = lines.next().unwrap_or("").trim_start_matches("## ");
            let branch = header
                .strip_prefix("No commits yet on ")
                .or_else(|| header.strip_prefix("Initial commit on "))
                .unwrap_or(header);
            result["branch"] = json!(branch);
            result["changes"] = json!(lines.clone().take(100).collect::<Vec<_>>());
            result["count"] = json!(lines.count());
            result["log"] = json!(self
                .git(&["log", "-7", "--no-show-signature", "--format=%h  %cs  %s"])
                .unwrap_or_default()
                .lines()
                .collect::<Vec<_>>());
            result["slug"] = json!(self
                .git(&["config", "--get", "remote.origin.url"])
                .and_then(|s| github_url(&s)));
            let files = self
                .git(&[
                    "ls-files",
                    "--",
                    "Cargo.toml",
                    "go.mod",
                    "package.json",
                    "pom.xml",
                    "pyproject.toml",
                    "build.gradle",
                    "tauri.conf.json",
                ])
                .unwrap_or_default();
            result["stack"] = json!(files
                .lines()
                .map(|f| match f {
                    "Cargo.toml" => "Rust",
                    "go.mod" => "Go",
                    "package.json" => "Node.js",
                    "pyproject.toml" => "Python",
                    "tauri.conf.json" => "Tauri",
                    _ => "Java",
                })
                .collect::<Vec<_>>()
                .join(" · "));
        } else {
            result["error"] = json!("git")
        }
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_wsl_roots() {
        for (raw, expected) in [
            ("/home/alex/项目 目录//./", "/home/alex/项目 目录"),
            ("/mnt/d/my..repo", "/mnt/d/my..repo"),
            (r"\\wsl.localhost\Ubuntu\root\workspace\", "/root/workspace"),
            (r"\\wsl$\ubuntu\home\alex", "/home/alex"),
        ] {
            assert_eq!(wsl_root(raw).as_deref(), Some(expected));
        }
        for raw in [
            "",
            "/",
            "//",
            "~/work",
            "projects",
            "/home/../etc",
            "/a\nb",
            "/a\0b",
            r"C:\temp",
            r"\\wsl$\Debian\work",
            r"\\server\Ubuntu\work",
        ] {
            assert_eq!(wsl_root(raw), None, "{raw}");
        }
    }
    #[test]
    fn import_includes_root_and_nested_repositories_only_once() {
        let mut items = vec![Project {
            path: "/root/workspace/previous".into(),
            wsl: true,
        }];
        let data=b"/opt/work/.git\0/opt/work/sub dir/.git\0/opt/work2/.git\0/opt/work/../escape/.git\0/opt/work/\xff/.git\0";
        for _ in 0..2 {
            assert_eq!(merge_wsl(&mut items, "/opt/work", data), 2);
            assert_eq!(items.len(), 3);
            assert_eq!(items[1].path, "/opt/work");
            assert_eq!(items[2].path, "/opt/work/sub dir");
        }
        assert_eq!(merge_wsl(&mut items, "/empty", b""), 0);
        assert_eq!(items.len(), 3);
    }

    #[test]
    fn import_only_once_and_preserve_legacy() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        assert!(load(root).unwrap().is_empty());
        fs::create_dir(root.join("ProjectHub")).unwrap();
        let original = root.join("ProjectHub/settings.json");
        fs::write(&original, "not json").unwrap();
        assert!(matches!(load(root), Err("config")));
        assert!(!root.join("DevPanel/projects.json").exists());
        let data =
            r#"[{"path":"/root/workspace/demo","wsl":true},{"path":"/临时 目录","wsl":false}]"#;
        fs::write(&original, data).unwrap();
        let items = load(root).unwrap();
        assert_eq!(items.len(), 2);
        assert!(items[0].wsl && !items[1].wsl);
        assert_eq!(items[1].path, "/临时 目录");
        assert!(store(root, &[], false).is_err());
        store(root, &[], true).unwrap();
        assert!(load(root).unwrap().is_empty());
        assert_eq!(fs::read_to_string(&original).unwrap(), data);
    }

    #[test]
    fn allow_public_links() {
        assert_eq!(github_url("git@github.com:org/app.git").unwrap(), "org/app");
        assert_eq!(
            github_url("https://github.com/org/app"),
            Some("org/app".into())
        );
        for v in [
            "https://github.com/x/..",
            "https://localhost/org/app",
            "https://github.com/x/a?b",
            "https://github.com/a/b/c",
        ] {
            assert!(github_url(v).is_none())
        }
    }
    #[test]
    fn status() {
        let d = tempfile::tempdir().unwrap();
        let p = Project {
            path: d.path().display().to_string(),
            wsl: false,
        };
        assert!(!p.valid());
        assert!(cmd("git")
            .args(["init", "-b", "feature/first"])
            .arg(&p.path)
            .output()
            .unwrap()
            .status
            .success());
        std::fs::write(d.path().join("sample.txt"), "test").unwrap();
        let initial = p.inspect(0, false);
        assert_eq!(initial["branch"], "feature/first");
        assert_eq!(initial["count"], 1);
        assert_eq!(initial["changes"][0], "?? sample.txt");
        assert!(p.git(&["add", "sample.txt"]).is_some());
        assert!(p
            .git(&[
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "commit",
                "--no-gpg-sign",
                "-m",
                "Initial"
            ])
            .is_some());
        let clean = p.inspect(0, false);
        assert_eq!(clean["branch"], "feature/first");
        assert_eq!(clean["count"], 0);
        std::fs::write(d.path().join("sample.txt"), "changed").unwrap();
        let changed = p.inspect(0, false);
        assert_eq!(changed["changes"][0], " M sample.txt");
        assert_eq!(changed["count"], 1);
    }
    #[test]
    fn stopped() {
        assert_eq!(
            Project {
                path: "/root/workspace/sample".into(),
                wsl: true
            }
            .inspect(0, false)["error"],
            "stopped"
        )
    }
}
