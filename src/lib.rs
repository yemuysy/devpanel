use serde::Serialize;
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, &'static str>;
const UNIX: &str = include_str!("probe.sh");
const LIMIT: u64 = 4 * 1024 * 1024;

#[derive(Default, Debug, Serialize)]
pub struct Snapshot {
    pub os: String,
    pub ports: Vec<[String; 4]>,
    pub services: Vec<[String; 3]>,
    pub docker: Vec<[String; 4]>,
    pub notices: BTreeMap<String, String>,
}
#[derive(Debug, Serialize)]
pub struct Distro {
    pub name: String,
    pub running: bool,
}

fn parse(raw: &str) -> Result<Snapshot> {
    let mut snap = Snapshot::default();
    let mut finished = false;
    for line in raw.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        match fields.as_slice() {
            ["os", kind @ ("Darwin" | "Windows" | "Linux")] => snap.os = kind.to_string(),
            ["port", port, addr, pid, name] if port.parse::<u16>().is_ok() => {
                snap.ports
                    .push([*port, *addr, *pid, *name].map(String::from));
            }
            ["service", name, state, info] => {
                snap.services.push([*name, *state, *info].map(String::from))
            }
            ["container", name, image, state, info] => snap
                .docker
                .push([*name, *image, *state, *info].map(String::from)),
            ["notice", key @ ("docker" | "ports" | "services"), msg @ ("missing" | "denied" | "unavailable")] =>
            {
                snap.notices.insert(key.to_string(), msg.to_string());
            }
            ["done"] => finished = true,
            _ => (),
        }
    }
    if snap.os.is_empty() || !finished {
        return Err("incomplete");
    }
    snap.ports
        .sort_by_key(|row| row[0].parse::<u16>().unwrap_or_default());
    snap.services.sort_by_key(|row| row[0].to_lowercase());
    snap.docker.sort();
    Ok(snap)
}

fn error_kind(msg: &str) -> &'static str {
    let s = msg.to_lowercase();
    if s.contains("host key") || s.contains("host identification") {
        "hostKey"
    } else if s.contains("permission denied")
        || s.contains("access is denied")
        || s.contains("拒绝访问")
    {
        "denied"
    } else if s.contains("timed out") {
        "timeout"
    } else if s.contains("not found") && !s.contains("hostname") {
        "missing"
    } else {
        "unavailable"
    }
}

fn collect(mut stream: impl Read) -> Vec<u8> {
    let mut buf = Vec::new();
    let _ = Read::by_ref(&mut stream)
        .take(LIMIT + 1)
        .read_to_end(&mut buf);
    buf
}

fn run(mut cmd: Command, input: &str, seconds: u64) -> Result<Vec<u8>> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => "missing",
            std::io::ErrorKind::PermissionDenied => "denied",
            _ => "unavailable",
        })?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let payload = input.to_owned();
    thread::spawn(move || {
        let _ = stdin.write_all(payload.as_bytes());
    });
    let out = thread::spawn(move || collect(stdout));
    let err = thread::spawn(move || collect(stderr));
    let deadline = Instant::now() + Duration::from_secs(seconds);
    loop {
        let status = child.try_wait().map_err(|_| "unavailable")?;
        if let Some(status) = status {
            if out.is_finished() && err.is_finished() {
                let data = out.join().map_err(|_| "incomplete")?;
                let errors = err.join().map_err(|_| "incomplete")?;
                if data.len() as u64 > LIMIT {
                    return Err("oversize");
                }
                if !status.success() {
                    return Err(error_kind(&String::from_utf8_lossy(&errors)));
                }
                return Ok(data);
            }
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err("timeout");
        }
        thread::sleep(Duration::from_millis(30));
    }
}
fn valid_host(s: &str) -> bool {
    let parts: Vec<_> = s.split('@').collect();
    s.len() <= 255
        && parts.len() <= 2
        && parts.iter().all(|part| {
            part.as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphanumeric)
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
        })
}

#[cfg(windows)]
fn system(path: &str) -> Command {
    let base = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    Command::new(std::path::Path::new(&base).join("System32").join(path))
}

#[cfg(windows)]
fn wsl_names(running: bool) -> Result<Vec<String>> {
    let mut cmd = system("wsl.exe");
    cmd.args(["--list", "--quiet"]);
    if running {
        cmd.arg("--running");
    }
    let data = run(cmd, "", 6)?;
    let text = if data.contains(&0) {
        String::from_utf16_lossy(
            &data
                .chunks_exact(2)
                .map(|p| u16::from_le_bytes([p[0], p[1]]))
                .collect::<Vec<_>>(),
        )
    } else {
        String::from_utf8_lossy(&data).into_owned()
    };
    Ok(text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|n| {
            !n.is_empty()
                && n.len() < 128
                && !n.starts_with('-')
                && !n.contains(['\0', '\t', '"', '/', '\\'])
        })
        .map(str::to_string)
        .collect())
}

pub fn distros() -> Result<Vec<Distro>> {
    #[cfg(windows)]
    {
        let names = wsl_names(false)?;
        let active = wsl_names(true)?;
        Ok(names
            .into_iter()
            .map(|name| Distro {
                running: active.contains(&name),
                name,
            })
            .collect())
    }
    #[cfg(not(windows))]
    {
        Ok(vec![])
    }
}

pub fn open_terminal(name: &str) -> Result<()> {
    #[cfg(windows)]
    {
        if !wsl_names(false)?.iter().any(|n| n == name) {
            return Err("missing");
        }
        use std::os::windows::process::CommandExt;
        system("wsl.exe").args(["-d", name, "--cd","~","--exec","/bin/sh","-c",
          "if [ -d \"$HOME/workspace\" ]; then cd \"$HOME/workspace\"; fi; exec \"${SHELL:-/bin/sh}\" -l"])
          .creation_flags(0x00000010).spawn().map_err(|_|"unavailable")?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        Err("missing")
    }
}

pub fn inspect(kind: &str, name: &str) -> Result<Snapshot> {
    let bytes = match kind {
        "local" => {
            #[cfg(windows)]
            {
                let mut cmd = system(r"WindowsPowerShell\v1.0\powershell.exe");
                cmd.args([
                    "-NoLogo",
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    include_str!("probe.ps1"),
                ]);
                run(cmd, "", 15)?
            }
            #[cfg(not(windows))]
            {
                run(Command::new("/bin/sh"), UNIX, 12)?
            }
        }
        #[cfg(windows)]
        "wsl" => {
            if !wsl_names(true)?.iter().any(|n| n == name) {
                return Err("stopped");
            }
            let mut cmd = system("wsl.exe");
            cmd.args(["-d", name, "--exec", "/bin/sh", "-s"]);
            run(cmd, UNIX, 12)?
        }
        "ssh" if valid_host(name) => {
            #[cfg(windows)]
            let mut cmd = system(r"OpenSSH\ssh.exe");
            #[cfg(not(windows))]
            let mut cmd = Command::new("/usr/bin/ssh");
            cmd.args([
                "-T",
                "-oBatchMode=yes",
                "-oStrictHostKeyChecking=yes",
                "-oConnectTimeout=6",
                "-oClearAllForwardings=yes",
                "-oForwardAgent=no",
                "-oForwardX11=no",
                "-oPermitLocalCommand=no",
                "-oUpdateHostKeys=no",
                "-oControlMaster=no",
                "-oControlPath=none",
                "--",
                name,
                "sh",
                "-s",
            ]);
            run(cmd, UNIX, 15)?
        }
        _ => return Err("invalid"),
    };
    parse(&String::from_utf8_lossy(&bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn host_syntax() {
        for s in ["alice@dev-box", "studio.local", "127.0.0.1", "dev_1"] {
            assert!(valid_host(s));
        }
        for s in [
            "-V", "x;id", "foo bar", "a@-o", "x@a@b", "user@", "a\nb", "$(id)", "",
        ] {
            assert!(!valid_host(s));
        }
    }
    #[test]
    fn handles_partial() {
        assert_eq!(parse("os\tLinux\n").unwrap_err(), "incomplete");
        let d =
            parse("os\tDarwin\nnotice\tports\tdenied\nservice\tapp\tinactive\t-\ndone\n").unwrap();
        assert_eq!(d.notices["ports"], "denied");
        assert_eq!(d.services.len(), 1);
    }
    #[test]
    fn parse_windows() {
        let s=parse("os\tWindows\r\nport\t5432\t::\t42\tdb\r\nport\t80\t*\t-\t-\r\nservice\tDemo\tRunning\t中文\r\ncontainer\ttest\ttool\trunning\tUp 3 hours\r\ndone\r\n").unwrap();
        assert_eq!(s.ports[0][0], "80");
        assert_eq!(s.services[0][2], "中文");
        assert_eq!(s.docker.len(), 1);
    }
    #[test]
    fn ssh_errors() {
        assert_eq!(error_kind("Host key verification failed."), "hostKey");
        assert_eq!(error_kind("Permission denied (publickey)"), "denied");
        assert_eq!(error_kind("Connection timed out"), "timeout");
    }
    #[test]
    fn invalid_target() {
        assert_eq!(inspect("ssh", "-option").unwrap_err(), "invalid");
    }
    #[test]
    fn actual_local() {
        let snap = inspect("local", "").unwrap();
        println!(
            "{}: {} ports, {} services, {} containers. {:?}",
            snap.os,
            snap.ports.len(),
            snap.services.len(),
            snap.docker.len(),
            snap.notices
        );
        assert!(!snap.os.is_empty());
    }
    #[cfg(windows)]
    #[test]
    fn probe_wsl() {
        for d in distros().unwrap_or_default() {
            if d.running && d.name == "Ubuntu" {
                let snap = inspect("wsl", &d.name).unwrap();
                println!(
                    "WSL {} ports, {} services, {} containers",
                    snap.ports.len(),
                    snap.services.len(),
                    snap.docker.len()
                );
            } else if !d.running {
                assert_eq!(inspect("wsl", &d.name).unwrap_err(), "stopped");
            }
        }
    }
    #[cfg(unix)]
    #[test]
    fn timeout() {
        let mut c = Command::new("/bin/sleep");
        c.arg("3");
        assert_eq!(run(c, "", 1).unwrap_err(), "timeout");
    }
}
