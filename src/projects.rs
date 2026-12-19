use crate::probe::Probe;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::Read;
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
    ubuntu_running(&Probe::default())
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

const PREVIEW: usize = 100;
const LINE_LIMIT: usize = 16 * 1024;
#[derive(Default)]
struct Status {
    branch: String,
    count: usize,
    changes: Vec<String>,
}

// Porcelain v1 quotes embedded newlines. Never call lines()/read_until() on
// untrusted output: a single unterminated record may be larger than the repo.
fn parse_status(mut stream: impl Read, detail: bool) -> CatalogResult<Status> {
    let mut result = Status::default();
    let mut header = true;
    let mut record = Vec::new();
    let mut clipped = false;
    let mut terminated = false;
    let mut chunk = [0; 16 * 1024];
    loop {
        let n = stream.read(&mut chunk).map_err(|_| "git")?;
        if n == 0 {
            break;
        }
        for part in chunk[..n].split_inclusive(|b| *b == b'\n') {
            let end = part.ends_with(b"\n");
            let bytes = &part[..part.len() - usize::from(end)];
            let keep = header || (detail && result.count < PREVIEW);
            if keep {
                let take = (LINE_LIMIT - record.len()).min(bytes.len());
                record.extend_from_slice(&bytes[..take]);
                clipped |= take < bytes.len();
            }
            terminated = end;
            if !end {
                continue;
            }
            if keep {
                let mut text =
                    String::from_utf8_lossy(record.strip_suffix(b"\r").unwrap_or(&record))
                        .into_owned();
                if clipped {
                    text.push('…');
                }
                if header {
                    let branch = text.strip_prefix("## ").ok_or("git")?;
                    result.branch = branch
                        .strip_prefix("No commits yet on ")
                        .or_else(|| branch.strip_prefix("Initial commit on "))
                        .unwrap_or(branch)
                        .to_owned();
                } else {
                    result.changes.push(text);
                }
                record.clear();
                clipped = false;
            }
            if !header {
                result.count += 1;
            }
            header = false;
        }
    }
    if header || !terminated {
        return Err("git");
    }
    Ok(result)
}

fn ubuntu_if_running(active: CatalogResult<Vec<String>>) -> CatalogResult<Command> {
    let names = active.map_err(|error| match error {
        "timeout" => "wslTimeout",
        "denied" => "wslDenied",
        "cancelled" => "cancelled",
        _ => "wslUnavailable",
    })?;
    if !names.iter().any(|name| name == "Ubuntu") {
        return Err("stopped");
    }
    #[cfg(windows)]
    let mut command = crate::system("wsl.exe");
    #[cfg(not(windows))]
    let mut command = cmd("wsl.exe");
    command.args(["-d", "Ubuntu"]);
    Ok(command)
}

pub fn ubuntu_command(probe: &Probe) -> CatalogResult<Command> {
    probe.check()?;
    #[cfg(windows)]
    let active = crate::wsl_names(probe, true);
    #[cfg(not(windows))]
    let active = Err("platform");
    ubuntu_if_running(active)
}

pub fn ubuntu_running(probe: &Probe) -> bool {
    ubuntu_command(probe).is_ok()
}

// A legacy Windows entry can name a WSL UNC share even when wsl=false.
// Do not stat or canonicalize it: that would wake the distribution.
pub fn wsl_share(path: &str) -> bool {
    let path = path.replace('/', "\\").to_ascii_lowercase();
    let unc = path
        .strip_prefix(r"\\?\unc\")
        .or_else(|| path.strip_prefix(r"\\.\unc\"))
        .or_else(|| path.strip_prefix(r"\\"));
    unc.is_some_and(|s| matches!(s.split('\\').next(), Some("wsl.localhost" | "wsl$")))
}

impl Project {
    pub fn valid(&self) -> bool {
        if self.wsl {
            cfg!(windows) && wsl_root(&self.path).as_deref() == Some(self.path.as_str())
        } else {
            let p = std::path::Path::new(&self.path);
            !(cfg!(windows) && wsl_share(&self.path)) && p.is_absolute() && p.join(".git").exists()
        }
    }
    fn git_command(&self, probe: &Probe, args: &[&str]) -> CatalogResult<Command> {
        probe.check()?;
        let mut c = if self.wsl {
            let mut c = ubuntu_command(probe)?;
            c.args(["--cd", &self.path, "--exec", "git"]);
            c
        } else {
            let mut c = cmd("git");
            c.current_dir(&self.path);
            c
        };
        c.args([
            "--no-optional-locks",
            "--no-pager",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.quotePath=false",
        ])
        .args(args);
        Ok(c)
    }
    fn text(&self, probe: &Probe, args: &[&str]) -> Option<String> {
        let cmd = self.git_command(probe, args).ok()?;
        let out = probe.output(cmd, "", 12).ok()?;
        Some(String::from_utf8_lossy(&out).trim_end().to_owned())
    }
    pub fn slug(&self, probe: &Probe) -> Option<String> {
        self.text(probe, &["config", "--get", "remote.origin.url"])
            .and_then(|s| github_url(&s))
    }

    pub fn entry(&self, id: usize) -> Value {
        let name = self.path.rsplit(['\\', '/']).next().unwrap_or_default();
        json!({"id":id,"name":name,"path":self.path,"wsl":self.wsl})
    }

    pub fn inspect(&self, id: usize, running: bool) -> Value {
        if self.wsl && !running {
            let mut result = self.entry(id);
            result["error"] = json!("stopped");
            return result;
        }
        self.snapshot(id, &Probe::default(), true)
    }

    pub fn snapshot(&self, id: usize, probe: &Probe, detail: bool) -> Value {
        let mut result = self.entry(id);
        if !self.valid() {
            result["error"] = json!("missing");
            return result;
        }
        let status = self
            .git_command(
                probe,
                &[
                    "status",
                    "--porcelain=v1",
                    "--branch",
                    "--untracked-files=normal",
                ],
            )
            .and_then(|cmd| probe.read(cmd, "", 30, move |out| parse_status(out, detail)));
        let status = match status {
            Ok(status) => status,
            Err(error) => {
                result["error"] = json!(match error {
                    "stopped" | "cancelled" | "timeout" | "wslTimeout" | "wslDenied"
                    | "wslUnavailable" => error,
                    _ => "git",
                });
                return result;
            }
        };
        result["branch"] = json!(status.branch);
        result["count"] = json!(status.count);
        if detail {
            result["changes"] = json!(status.changes);
            result["log"] = json!(self
                .text(
                    probe,
                    &["log", "-7", "--no-show-signature", "--format=%h  %cs  %s"]
                )
                .unwrap_or_default()
                .lines()
                .collect::<Vec<_>>());
            result["slug"] = json!(self.slug(probe));
            let files = self
                .text(
                    probe,
                    &[
                        "ls-files",
                        "--",
                        "Cargo.toml",
                        "go.mod",
                        "package.json",
                        "pom.xml",
                        "pyproject.toml",
                        "build.gradle",
                        "tauri.conf.json",
                    ],
                )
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
        assert!(p.text(&Probe::default(), &["add", "sample.txt"]).is_some());
        assert!(p
            .text(
                &Probe::default(),
                &[
                    "-c",
                    "user.name=Fixture",
                    "-c",
                    "user.email=fixture@example.invalid",
                    "commit",
                    "--no-gpg-sign",
                    "-m",
                    "Initial"
                ]
            )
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
    fn bounded_status_preserves_total_and_git_spacing() {
        let mut raw = b"## main...origin/main [ahead 1]\r\n M test file  \r\n".to_vec();
        raw.extend_from_slice("?? 中文目录/新文件\n".as_bytes());
        raw.extend(std::iter::repeat_n(b'x', LINE_LIMIT * 10));
        raw.push(b'\n');
        for _ in 3..50_000 {
            raw.extend_from_slice(b"?? dir/\n");
        }
        let summary = parse_status(raw.as_slice(), false).unwrap();
        let status = parse_status(raw.as_slice(), true).unwrap();
        assert_eq!(status.branch, "main...origin/main [ahead 1]");
        assert_eq!(status.count, 50_000);
        assert_eq!(summary.count, 50_000);
        assert!(summary.changes.is_empty());
        assert_eq!(status.changes.len(), 100);
        assert_eq!(status.changes[0], " M test file  ");
        assert_eq!(status.changes[1], "?? 中文目录/新文件");
        assert_eq!(status.changes[2].len(), LINE_LIMIT + "…".len());
        assert!(parse_status(&b"bad header\n"[..], true).is_err());
        assert!(parse_status(&b"## main\n?? partial"[..], true).is_err());
    }

    #[test]
    fn legacy_unc_shares_are_detected_before_stat() {
        for path in [
            r"\\WSL.LocalHost\Ubuntu\work",
            r"\\?\UNC\wsl$\Ubuntu\code",
            "//wsl$/Ubuntu/repo",
        ] {
            assert!(wsl_share(path));
        }
        assert!(!wsl_share(r"C:\WSL\code"));
    }

    #[test]
    fn stopped_or_unavailable_never_builds_a_launch_command() {
        for active in [Ok(vec![]), Ok(vec!["Ubuntu-24.04".into()])] {
            assert_eq!(ubuntu_if_running(active).unwrap_err(), "stopped");
        }
        for (error, expected) in [
            ("timeout", "wslTimeout"),
            ("denied", "wslDenied"),
            ("missing", "wslUnavailable"),
            ("unavailable", "wslUnavailable"),
            ("cancelled", "cancelled"),
        ] {
            assert_eq!(ubuntu_if_running(Err(error)).unwrap_err(), expected);
        }
        let command = ubuntu_if_running(Ok(vec!["Ubuntu".into()])).unwrap();
        assert_eq!(command.get_args().collect::<Vec<_>>(), ["-d", "Ubuntu"]);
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
