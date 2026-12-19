use serde_json::{json, Value};

use devpanel::probe::Probe;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
type R<T> = Result<T, &'static str>;
fn id(v: &Value) -> R<usize> {
    v["id"].as_u64().map(|i| i as usize).ok_or("missing")
}
fn open_path(path: &str) -> R<Value> {
    #[cfg(windows)]
    let mut c = cmd("explorer.exe");
    #[cfg(target_os = "linux")]
    let mut c = cmd("xdg-open");
    #[cfg(target_os = "macos")]
    let mut c = cmd("open");
    c.arg(path).spawn().map_err(|_| "openError")?;
    Ok(Value::Null)
}
#[tauri::command]
pub async fn project_action(op: String, data: Value, ticket: Option<u64>) -> R<Value> {
    tauri::async_runtime::spawn_blocking(move || {
        if op == "validateRoot" {
            return data["root"]
                .as_str()
                .and_then(projects::wsl_root)
                .map(Value::String)
                .ok_or("wslInvalid");
        }
        let probe = match op.as_str() {
            "detail" | "summary" | "cloud" | "wsl" => {
                crate::lane(&op).begin(ticket.ok_or("cancelled")?)
            }
            _ => Probe::default(),
        };
        probe.check()?;
        // Serialise catalog writers, never hold the lock while inspecting Git.
        static WRITER: Mutex<()> = Mutex::new(());
        let _lock = if matches!(op.as_str(), "list" | "add" | "forget" | "wsl") {
            Some(WRITER.lock().map_err(|_| "busy")?)
        } else {
            None
        };
        let result = dispatch(&op, &data, &probe);
        probe.check()?;
        result
    })
    .await
    .map_err(|_| "failed")?
}
use devpanel::projects::{self, cmd, Project};
fn cloud(path: &str, probe: &Probe) -> R<Value> {
    let url = format!("https://api.github.com/repos/{path}");
    let mut command = cmd("curl");
    command.args([
        "-q",
        "-fsS",
        "--max-time",
        "12",
        "--proto",
        "=https",
        "--max-filesize",
        "1500000",
        &url,
    ]);
    let output = probe.output(command, "", 13).map_err(|_| "network")?;
    serde_json::from_slice(&output).map_err(|_| "network")
}
fn dispatch(op: &str, data: &Value, probe: &Probe) -> R<Value> {
    let root = dirs::data_local_dir().ok_or("config")?;
    let mut items = projects::load(&root)?;
    let save = |items: &[Project]| projects::store(&root, items, true);
    let mut imported = None;
    match op {
        "add" => {
            let Some(path) = rfd::FileDialog::new().pick_folder() else {
                return Ok(Value::Null);
            };
            if cfg!(windows) && projects::wsl_share(&path.to_string_lossy()) {
                return Err("useImport");
            }
            let p = Project {
                path: dunce::canonicalize(path)
                    .map_err(|_| "missing")?
                    .display()
                    .to_string(),
                wsl: false,
            };
            if !p.valid() {
                return Err("git");
            }
            if !items.contains(&p) {
                items.push(p);
                save(&items)?
            }
        }
        "wsl" => {
            if !cfg!(windows) {
                return Err("platform");
            }
            let folder = data["root"]
                .as_str()
                .and_then(projects::wsl_root)
                .ok_or("wslInvalid")?;
            // No shell or fallback working directory. Depth 5 counts the .git marker itself.
            let mut find = projects::ubuntu_command(probe)?;
            find.args([
                "--exec",
                "/usr/bin/find",
                "-H",
                &folder,
                "-maxdepth",
                "5",
                "-name",
                ".git",
                "-prune",
                "-print0",
            ]);
            let output = probe.output(find, "", 60).map_err(|_| "wslScan")?;
            probe.check()?;
            let before = items.len();
            let matched = projects::merge_wsl(&mut items, &folder, &output);
            probe.check()?;
            let added = items.len() - before;
            if added > 0 {
                save(&items)?;
            }
            imported = Some((folder, matched, added));
        }
        "list" => (),
        other => {
            let i = id(data)?;
            let p = items.get(i).ok_or("missing")?;
            if data["path"].as_str() != Some(p.path.as_str())
                || data["wsl"].as_bool() != Some(p.wsl)
            {
                return Err("missing");
            }
            if other == "forget" {
                items.remove(i);
                save(&items)?;
                return Ok(Value::Null);
            }
            if matches!(other, "detail" | "summary") {
                return Ok(p.snapshot(i, probe, other == "detail"));
            }
            if !p.valid() {
                return Err("missing");
            }
            if p.wsl && !projects::ubuntu_running(probe) {
                return Err("stopped");
            }
            let name = if p.wsl {
                format!(r"\\wsl.localhost\Ubuntu{}", p.path.replace('/', r"\"))
            } else {
                p.path.clone()
            };
            match other {
                "open" => return open_path(&name),
                "terminal" => {
                    #[cfg(windows)]
                    {
                        let mut c = cmd("wt.exe");
                        if p.wsl {
                            c.args(["wsl.exe", "-d", "Ubuntu", "--cd", &p.path]);
                        } else {
                            c.args(["-d", &p.path]);
                        }
                        c.spawn().map_err(|_| "openError")?;
                    }
                    #[cfg(target_os = "linux")]
                    cmd("x-terminal-emulator")
                        .current_dir(&name)
                        .spawn()
                        .map_err(|_| "openError")?;
                    #[cfg(target_os = "macos")]
                    cmd("open")
                        .args(["-a", "Terminal", &name])
                        .spawn()
                        .map_err(|_| "openError")?;
                    return Ok(Value::Null);
                }
                "editor" => {
                    #[cfg(windows)]
                    let editors = {
                        let mut choices = Vec::new();
                        if let Ok(exe) = std::env::current_exe() {
                            if let Some(dir) = exe.parent() {
                                let app_dir = if dir.file_name().is_some_and(|n| n == "Preview") {
                                    dir.parent().unwrap_or(dir)
                                } else {
                                    dir
                                };
                                if let Some(parent) = app_dir.parent() {
                                    choices.push(parent.join("VSCodium/VSCodium.exe"));
                                }
                            }
                        }
                        choices.extend([PathBuf::from("codium.exe"), PathBuf::from("code.exe")]);
                        choices
                    };
                    #[cfg(not(windows))]
                    let editors = vec![PathBuf::from("codium"), PathBuf::from("code")];
                    for editor in editors {
                        if Command::new(editor).arg(&name).spawn().is_ok() {
                            return Ok(Value::Null);
                        }
                    }
                    return Err("openError");
                }
                "cloud" | "repo" => {
                    let slug = p.slug(probe).ok_or("git")?;
                    if other == "repo" {
                        return open_path(&format!("https://github.com/{slug}"));
                    }
                    let runs = cloud(&format!("{slug}/actions/runs?per_page=1"), probe)?;
                    let release = cloud(&format!("{slug}/releases?per_page=1"), probe)?;
                    let latest = &runs["workflow_runs"][0];
                    return Ok(
                        json!({"status":latest["conclusion"].as_str().or(latest["status"].as_str()),"version":release[0]["tag_name"]}),
                    );
                }
                _ => return Err("failed"),
            }
        }
    }
    let rows = items
        .iter()
        .enumerate()
        .map(|(i, p)| p.entry(i))
        .collect::<Vec<_>>();
    if let Some((folder, matched, added)) = imported {
        Ok(json!({"root":folder,"matched":matched,"added":added,"rows":rows}))
    } else {
        Ok(json!(rows))
    }
}
