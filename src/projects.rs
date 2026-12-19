use crate::probe::Probe;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read};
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

// Never prune the requested folder itself, even when it is named target.
// 只跳过下层的 target 目录，保留用户明确选择的起点。
pub fn import_search_args(root: &str) -> [&str; 16] {
    [
        "-H",
        root,
        "-mindepth",
        "1",
        "-maxdepth",
        "5",
        "-name",
        "target",
        "-type",
        "d",
        "-prune",
        "-o",
        "-name",
        ".git",
        "-prune",
        "-print0",
    ]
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
        let Some(relative) = path.strip_prefix(root) else {
            continue;
        };
        if (!relative.is_empty() && !relative.starts_with('/'))
            || relative.split('/').any(|part| part == "target")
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

#[derive(Serialize)]
struct Change {
    code: String,
    path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    from: Option<String>,
}

#[derive(Default)]
struct Status {
    branch: String,
    count: usize,
    changes: Vec<Change>,
}

// Porcelain v1 -z keeps literal paths. Consume the entire field, but retain only a
// bounded prefix. Even summary reads need XY to count a rename as one change.
// NUL 分隔保留原始路径。摘要只取状态前缀，重命名的两个路径只算一条。
fn field(input: &mut impl BufRead, buf: &mut Vec<u8>, limit: usize) -> CatalogResult<Option<bool>> {
    buf.clear();
    let mut clipped = false;
    loop {
        let chunk = input.fill_buf().map_err(|_| "git")?;
        if chunk.is_empty() {
            return if buf.is_empty() && !clipped {
                Ok(None)
            } else {
                Err("git")
            };
        }
        let end = chunk.iter().position(|&b| b == 0);
        let n = end.unwrap_or(chunk.len());
        let take = n.min(limit - buf.len());
        buf.extend_from_slice(&chunk[..take]);
        clipped |= take < n;
        input.consume(n + usize::from(end.is_some()));
        if end.is_some() {
            return Ok(Some(clipped));
        }
    }
}

fn preview(bytes: &[u8], clipped: bool) -> String {
    // Leave a partial UTF-8 character outside a clipped preview.
    // 预览截断时不留下半个中文字符。
    let bytes = if clipped {
        match std::str::from_utf8(bytes) {
            Err(e) if e.error_len().is_none() => &bytes[..e.valid_up_to()],
            _ => bytes,
        }
    } else {
        bytes
    };
    let mut value = String::from_utf8_lossy(bytes).into_owned();
    if clipped {
        value.push('…');
    }
    value
}

fn parse_status(stream: impl Read, detail: bool) -> CatalogResult<Status> {
    let mut input = BufReader::with_capacity(LINE_LIMIT, stream);
    let mut raw = Vec::new();
    let clipped = field(&mut input, &mut raw, LINE_LIMIT)?.ok_or("git")?;
    let header = preview(&raw, clipped);
    let branch = header
        .strip_prefix("## ")
        .filter(|s| !s.is_empty())
        .ok_or("git")?;
    let mut result = Status {
        branch: branch
            .strip_prefix("No commits yet on ")
            .or_else(|| branch.strip_prefix("Initial commit on "))
            .unwrap_or(branch)
            .to_owned(),
        ..Status::default()
    };
    loop {
        let keep = detail && result.count < PREVIEW;
        let limit = if keep { LINE_LIMIT } else { 4 };
        let Some(clipped) = field(&mut input, &mut raw, limit)? else {
            break;
        };
        if raw.len() < 4 || raw[2] != b' ' || !raw[..2].iter().all(|ch| matches!(ch, b' '..=b'~')) {
            return Err("git");
        }
        let paired = raw[..2].iter().any(|b| matches!(b, b'R' | b'C'));
        let remaining = LINE_LIMIT - raw.len();
        let mut change = keep.then(|| Change {
            code: String::from_utf8_lossy(&raw[..2]).into_owned(),
            path: preview(&raw[3..], clipped),
            from: None,
        });
        // In -z output the destination comes first, then the source.
        // 重命名和复制先给出新路径，再给出旧路径，不能用箭头拆分。
        if paired {
            let cut =
                field(&mut input, &mut raw, if keep { remaining } else { 1 })?.ok_or("git")?;
            if raw.is_empty() && !cut {
                return Err("git");
            }
            if let Some(entry) = &mut change {
                entry.from = Some(preview(&raw, cut));
            }
        }
        if let Some(entry) = change {
            result.changes.push(entry);
        }
        result.count += 1;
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
                    "-z",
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
        assert_eq!(
            initial["changes"][0],
            json!({"code":"??","path":"sample.txt"})
        );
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
        assert_eq!(
            changed["changes"][0],
            json!({"code":" M","path":"sample.txt"})
        );
        assert_eq!(changed["count"], 1);
    }
    #[test]
    fn bounded_status_preserves_total_and_git_spacing() {
        let mut raw = b"## main...origin/main [ahead 1]\0 M test file  \0".to_vec();
        raw.extend_from_slice("?? 中文目录/新文件\0?? ".as_bytes());
        raw.extend(std::iter::repeat_n(b'x', LINE_LIMIT * 10));
        raw.push(0);
        for _ in 3..50_000 {
            raw.extend_from_slice(b"?? dir/\0");
        }
        let summary = parse_status(raw.as_slice(), false).unwrap();
        let status = parse_status(raw.as_slice(), true).unwrap();
        assert_eq!(status.branch, "main...origin/main [ahead 1]");
        assert_eq!(status.count, 50_000);
        assert_eq!(summary.count, 50_000);
        assert!(summary.changes.is_empty());
        assert_eq!(status.changes.len(), 100);
        assert_eq!(status.changes[0].code, " M");
        assert_eq!(status.changes[0].path, "test file  ");
        assert_eq!(status.changes[1].path, "中文目录/新文件");
        assert_eq!(status.changes[2].path.len(), LINE_LIMIT - 3 + "…".len());
        assert!(parse_status(&b"bad header\0"[..], true).is_err());
        assert!(parse_status(&b"## main\0?? partial"[..], true).is_err());
    }

    #[test]
    fn literal_names_renames_copies_and_unmerged_records() {
        let raw="## main\0 M  空 格.md  \0R  新 -> 文件.rs\0旧 -> 文件.rs\0C  copy\n2\0old\r\nname\0RM target.txt\0source.txt\0 R work\0base\0UU conflict\0?? crates/\0";
        let status = parse_status(raw.as_bytes(), true).unwrap();
        assert_eq!(status.count, 7);
        assert_eq!(status.changes[0].path, " 空 格.md  ");
        assert_eq!(status.changes[1].path, "新 -> 文件.rs");
        assert_eq!(status.changes[1].from.as_deref(), Some("旧 -> 文件.rs"));
        assert_eq!(status.changes[2].path, "copy\n2");
        assert_eq!(status.changes[2].from.as_deref(), Some("old\r\nname"));
        assert_eq!(status.changes[3].code, "RM");
        assert_eq!(status.changes[4].from.as_deref(), Some("base"));
        assert_eq!(status.changes[5].code, "UU");
        assert_eq!(status.changes[6].path, "crates/");
        let summary = parse_status(raw.as_bytes(), false).unwrap();
        assert_eq!(summary.count, status.count);
        assert!(summary.changes.is_empty());
        for invalid in [
            "## main\0R  new\0",
            "## main\0C  new\0old",
            "## main\0 R new\0\0",
            "## main\0?? \0",
            "## main\0x\0",
        ] {
            for detail in [false, true] {
                assert!(parse_status(invalid.as_bytes(), detail).is_err());
            }
        }
    }

    #[test]
    fn paired_entries_remain_bounded_across_preview_and_chunk_boundaries() {
        let mut raw = "## main\0".to_owned();
        raw.push_str(&" M sample\0".repeat(PREVIEW - 1));
        raw.push_str("R  new\0");
        raw.push_str(&"旧".repeat(LINE_LIMIT));
        raw.push_str("\0C  next\0");
        raw.push_str(&"a".repeat(2 * LINE_LIMIT));
        raw.push_str("\0?? last\0");
        let status = parse_status(raw.as_bytes(), true).unwrap();
        assert_eq!(status.count, PREVIEW + 2);
        assert_eq!(status.changes.len(), PREVIEW);
        let last = status.changes.last().unwrap();
        assert_eq!(last.path, "new");
        let old = last.from.as_deref().unwrap();
        assert!(old.ends_with('…') && old.len() <= LINE_LIMIT);
        assert!(!old.contains(char::REPLACEMENT_CHARACTER));
        let oversized = format!("## main\0?? {}\0", "测".repeat(LINE_LIMIT));
        let path = &parse_status(oversized.as_bytes(), true).unwrap().changes[0].path;
        assert!(path.ends_with('…') && !path.contains(char::REPLACEMENT_CHARACTER));
        assert_eq!(
            parse_status(raw.as_bytes(), false).unwrap().count,
            status.count
        );
    }

    #[test]
    fn explicit_import_root_and_known_targets_are_preserved() {
        let known = Project {
            path: "/home/a/target/reapply".into(),
            wsl: true,
        };
        let mut items = vec![known.clone()];
        let all=b"/home/a/.git\0/home/a/target/reapply/.git\0/home/a/code/target/scratch/.git\0/home/a/target-extra/.git\0/home/a/reapply/.git\0";
        assert_eq!(merge_wsl(&mut items, "/home/a", all), 3);
        assert!(items[0] == known);
        assert_eq!(items.len(), 4);
        assert_eq!(merge_wsl(&mut items, "/home/a/target/reapply", all), 1);
        assert_eq!(items.len(), 4);
        let mut fresh = Vec::new();
        assert_eq!(merge_wsl(&mut fresh, "/home/a/target", all), 1);
        assert_eq!(fresh[0].path, known.path);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn find_skips_nested_target_but_accepts_it_as_the_root() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("代码 [example]");
        for folder in [
            ".git",
            "project/.git",
            "project/target/reapply/.git",
            "target/.git",
            "target/test/.git",
            "target-extra/.git",
        ] {
            fs::create_dir_all(p.join(folder)).unwrap();
        }
        for (path, n) in [
            (&p, 3),
            (&p.join("target"), 2),
            (&p.join("project/target/reapply"), 1),
        ] {
            let root = path.to_str().unwrap();
            let scan = cmd("/usr/bin/find")
                .args(import_search_args(root))
                .output()
                .unwrap();
            assert!(scan.status.success());
            assert_eq!(scan.stdout.iter().filter(|&&b| b == 0).count(), n);
            assert_eq!(merge_wsl(&mut Vec::new(), root, &scan.stdout), n);
        }
    }

    #[test]
    fn actual_git_tracks_renames_staging_and_conflicts_without_changing_the_index() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let p = Project {
            path: root.to_string_lossy().into_owned(),
            wsl: false,
        };
        let git = |args: &[&str]| {
            let mut c = p
                .git_command(
                    &Probe::default(),
                    &[
                        "-c",
                        "user.name=Fixture",
                        "-c",
                        "user.email=fixture@example.invalid",
                        "-c",
                        "commit.gpgSign=false",
                        "-c",
                        "core.autocrlf=false",
                    ],
                )
                .unwrap();
            c.args(args).output().unwrap().status.success()
        };
        assert!(git(&["init", "-b", "main", "-q"]));
        fs::write(root.join("旧 文件.txt"), "first\nsecond\nthird\n").unwrap();
        fs::write(root.join("shared.txt"), "original\n").unwrap();
        assert!(git(&["add", "-f", "旧 文件.txt", "shared.txt"]));
        assert!(git(&["commit", "-qm", "initial"]));
        assert!(git(&["mv", "旧 文件.txt", "新 文件.txt"]));
        fs::write(root.join("新 文件.txt"), "working\n").unwrap();
        let index = root.join(".git/index");
        let baseline = fs::read(&index).unwrap();
        let change = p.inspect(0, false);
        assert_eq!(change["count"], 1);
        assert_eq!(
            change["changes"][0],
            json!({"code":"RM","path":"新 文件.txt","from":"旧 文件.txt"})
        );
        assert_eq!(fs::read(&index).unwrap(), baseline);
        assert!(git(&["add", "新 文件.txt"]));
        assert!(git(&["commit", "-qm", "move"]));
        assert!(git(&["checkout", "-qb", "other"]));
        fs::write(root.join("shared.txt"), "other\n").unwrap();
        assert!(git(&["commit", "-qam", "other"]));
        assert!(git(&["checkout", "-q", "main"]));
        fs::write(root.join("shared.txt"), "main\n").unwrap();
        assert!(git(&["commit", "-qam", "main"]));
        assert!(!git(&["merge", "--no-edit", "other"]));
        let index_before = fs::read(&index).unwrap();
        let conflict = p.inspect(0, false);
        assert_eq!(conflict["count"], 1);
        assert_eq!(
            conflict["changes"][0],
            json!({"code":"UU","path":"shared.txt"})
        );
        assert_eq!(fs::read(index).unwrap(), index_before);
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
