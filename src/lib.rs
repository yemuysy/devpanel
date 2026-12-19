pub mod probe;
pub mod projects;
use probe::Probe;
use serde::Serialize;
use std::{collections::BTreeMap, io::Read, process::Command};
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

fn run(cmd: Command, input: &str, seconds: u64) -> Result<Vec<u8>> {
    Probe::default().output(cmd, input, seconds)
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
fn wsl_names(probe: &Probe, running: bool) -> Result<Vec<String>> {
    let mut cmd = system("wsl.exe");
    cmd.args(["--list", "--quiet"]);
    if running {
        cmd.arg("--running");
    }
    let data = probe.output(cmd, "", 6)?;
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
    distributions(&Probe::default())
}
pub fn distributions(_probe: &Probe) -> Result<Vec<Distro>> {
    #[cfg(windows)]
    {
        let names = wsl_names(_probe, false)?;
        let active = wsl_names(_probe, true)?;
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
        if !wsl_names(&Probe::default(), false)?
            .iter()
            .any(|n| n == name)
        {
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

// Windows PowerShell and Docker can block independently. Keep the local
// deadline bounded even when the engine or the TCP provider is unavailable.
#[cfg(windows)]
fn local_windows(probe: &Probe) -> Result<Snapshot> {
    let powershell = |section: &str, seconds| {
        let mut cmd = system(r"WindowsPowerShell\v1.0\powershell.exe");
        cmd.env("DEVPANEL_PROBE_SECTION", section).args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("probe.ps1"),
        ]);
        probe
            .output(cmd, "", seconds)
            .and_then(|bytes| parse(&String::from_utf8_lossy(&bytes)))
    };
    std::thread::scope(|scope| {
        let engine = scope.spawn(|| {
            let mut cmd = Command::new("docker.exe");
            cmd.args([
                "ps",
                "-a",
                "--format",
                "{{.Names}}\t{{.Image}}\t{{.State}}\t{{.Status}}",
            ]);
            probe.output(cmd, "", 5)
        });
        // Avoid running two PowerShell instances at once. Leave one second
        // of the former 15 s allowance for launching and reaping helpers.
        let services = powershell("services", 4);
        let ports = powershell("ports", 10);
        let docker = engine.join().map_err(|_| "unavailable")?;
        probe.check()?;
        merge_windows(services, ports, docker)
    })
}

#[cfg(any(windows, test))]
fn merge_windows(
    services: Result<Snapshot>,
    ports: Result<Snapshot>,
    docker: Result<Vec<u8>>,
) -> Result<Snapshot> {
    if matches!(services, Err("cancelled"))
        || matches!(ports, Err("cancelled"))
        || matches!(docker, Err("cancelled"))
    {
        return Err("cancelled");
    }
    // Never manufacture a successful host response if neither system probe
    // completed. A Docker-only result cannot validate the Windows host.
    let mut snap = match (services, ports) {
        (Ok(mut s), Ok(p)) => {
            s.ports = p.ports;
            s.notices.extend(p.notices);
            s
        }
        (Ok(s), Err(error)) if s.notices.contains_key("services") => return Err(error),
        (Err(error), Ok(p)) if p.notices.contains_key("ports") => return Err(error),
        (Ok(mut s), Err(error)) => {
            s.notices.insert("ports".into(), error.into());
            s
        }
        (Err(error), Ok(mut s)) => {
            s.notices.insert("services".into(), error.into());
            s
        }
        (Err(error), Err(_)) => return Err(error),
    };
    if snap.notices.contains_key("services") && snap.notices.contains_key("ports") {
        return Err("unavailable");
    }
    match docker {
        Ok(bytes) => {
            for line in String::from_utf8_lossy(&bytes).lines() {
                let mut fields = line.splitn(4, '\t');
                if let (Some(name), Some(image), Some(state), Some(info)) =
                    (fields.next(), fields.next(), fields.next(), fields.next())
                {
                    snap.docker
                        .push([name, image, state, info].map(str::to_owned));
                }
            }
            snap.docker.sort();
        }
        Err(error) => {
            snap.notices.insert("docker".into(), error.into());
        }
    }
    Ok(snap)
}

pub fn inspect(kind: &str, name: &str) -> Result<Snapshot> {
    inventory(&Probe::default(), kind, name)
}
pub fn inventory(probe: &Probe, kind: &str, name: &str) -> Result<Snapshot> {
    let bytes = match kind {
        "local" => {
            #[cfg(windows)]
            return local_windows(probe);
            #[cfg(not(windows))]
            {
                probe.output(Command::new("/bin/sh"), UNIX, 12)?
            }
        }
        #[cfg(windows)]
        "wsl" => {
            if !wsl_names(probe, true)?.iter().any(|n| n == name) {
                return Err("stopped");
            }
            let mut cmd = system("wsl.exe");
            cmd.args(["-d", name, "--exec", "/bin/sh", "-s"]);
            probe.output(cmd, UNIX, 12)?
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
            probe.output(cmd, UNIX, 15)?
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
    fn windows_section_timeout_keeps_other_results() {
        let services = || parse("os\tWindows\nservice\tDemo\tRunning\tDemo\ndone\n");
        let ports = || parse("os\tWindows\nport\t80\t::\t42\tdemo\ndone\n");
        let denied = parse("os\tWindows\nnotice\tservices\tdenied\ndone\n");
        let missing = parse("os\tWindows\nnotice\tports\tmissing\ndone\n");
        assert_eq!(
            merge_windows(denied, missing, Ok(vec![])).unwrap_err(),
            "unavailable"
        );
        let snapshot = merge_windows(services(), ports(), Err("timeout")).unwrap();
        assert_eq!(snapshot.ports.len(), 1);
        assert_eq!(snapshot.services.len(), 1);
        assert_eq!(snapshot.notices["docker"], "timeout");
        let snapshot = merge_windows(
            services(),
            Err("timeout"),
            Ok(b"box\timage\trunning\tUp\r\n".to_vec()),
        )
        .unwrap();
        assert_eq!(snapshot.notices["ports"], "timeout");
        assert_eq!(snapshot.services.len(), 1);
        assert_eq!(snapshot.docker[0][0], "box");
        let snapshot = merge_windows(Err("denied"), ports(), Err("missing")).unwrap();
        assert_eq!(snapshot.notices["services"], "denied");
        assert_eq!(snapshot.ports.len(), 1);
        assert_eq!(
            merge_windows(Err("timeout"), Err("timeout"), Ok(vec![])).unwrap_err(),
            "timeout"
        );
        assert_eq!(
            merge_windows(services(), ports(), Err("cancelled")).unwrap_err(),
            "cancelled"
        );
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
        #[cfg(windows)]
        {
            assert_eq!(snap.os, "Windows");
            assert!(
                !snap.services.is_empty() || !snap.ports.is_empty(),
                "No local Windows probe returned records: {:?}",
                snap.notices
            );
        }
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

fn service_allowed(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "postgresql"
            | "mysql"
            | "mysql80"
            | "mysql84"
            | "mariadb"
            | "redis"
            | "redis-server"
            | "nginx"
            | "caddy"
            | "mongod"
            | "mongodb"
    ) || lower
        .strip_prefix("postgresql-x64-")
        .is_some_and(|v| !v.is_empty() && v.len() <= 3 && v.bytes().all(|x| x.is_ascii_digit()))
}
fn allowed(s: &str) -> bool {
    s.len() <= 128
        && s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}
fn host_command(kind: &str, name: &str, program: &str, args: &[&str]) -> Result<Vec<u8>> {
    let mut c = match kind {
        "local" if name.is_empty() => {
            #[cfg(windows)]
            let c = if program == "sc.exe" {
                system("sc.exe")
            } else {
                Command::new(program)
            };
            #[cfg(not(windows))]
            let c = Command::new(program);
            c
        }
        #[cfg(windows)]
        "wsl"
            if wsl_names(&Probe::default(), true)?
                .iter()
                .any(|x| x == name) =>
        {
            let mut c = system("wsl.exe");
            c.args(["-d", name, "--exec", program]);
            c
        }
        _ => return Err("invalid"),
    };
    c.args(args);
    if program == "pg_isready" {
        for (key, _) in std::env::vars_os() {
            if key.to_string_lossy().starts_with("PG") {
                c.env_remove(key);
            }
        }
    }
    run(c, "", 20)
}
pub fn operate(kind: &str, name: &str, section: &str, item: &str, action: &str) -> Result<()> {
    if !matches!(kind, "local" | "wsl") || !allowed(item) {
        return Err("invalid");
    }
    if section == "ports" && action == "health" && item == "5432" {
        let data = inspect(kind, name)?;
        if !data
            .ports
            .iter()
            .any(|r| r[0] == item && r[3].to_ascii_lowercase().starts_with("postgres"))
        {
            return Err("changed");
        }
        host_command(
            kind,
            name,
            "pg_isready",
            &["-h", "127.0.0.1", "-p", "5432", "-t", "3", "-q"],
        )
        .map_err(|e| if e == "missing" { e } else { "notReady" })?;
        return Ok(());
    }
    if !matches!(action, "start" | "stop")
        || !(section == "docker" || section == "services" && service_allowed(item))
    {
        return Err("invalid");
    }
    let data = inspect(kind, name)?;
    let check = |st: &str| match action {
        "start" => matches!(
            st.to_ascii_lowercase().as_str(),
            "stopped" | "inactive" | "exited" | "created" | "failed"
        ),
        _ => matches!(st.to_ascii_lowercase().as_str(), "active" | "running"),
    };
    if section == "docker" {
        if !data.docker.iter().any(|r| r[0] == item && check(&r[2])) {
            return Err("changed");
        }
        if kind == "local" && std::env::var_os("DOCKER_HOST").is_some() {
            return Err("context");
        }
        let out = host_command(
            kind,
            name,
            "docker",
            &[
                "context",
                "inspect",
                "--format",
                "{{.Endpoints.docker.Host}}",
            ],
        )?;
        let endpoint = std::str::from_utf8(&out).map_err(|_| "context")?.trim();
        if !endpoint.starts_with("unix:///") && !endpoint.starts_with("npipe:////./pipe/") {
            return Err("context");
        }
        host_command(
            kind,
            name,
            "docker",
            &["--host", endpoint, "container", action, "--", item],
        )?;
    } else {
        if !data.services.iter().any(|r| r[0] == item && check(&r[1])) {
            return Err("changed");
        }
        match data.os.as_str() {
            "Windows" if cfg!(windows) && kind == "local" => {
                host_command(kind, name, "sc.exe", &[action, item])?;
            }
            "Linux" => {
                host_command(
                    kind,
                    name,
                    "systemctl",
                    &[
                        "--no-ask-password",
                        action,
                        "--",
                        &format!("{item}.service"),
                    ],
                )?;
            }
            _ => return Err("invalid"),
        }
    }
    Ok(())
}
#[cfg(test)]
mod control_tests {
    use super::*;
    #[test]
    fn reject_invalid_requests() {
        for bad in ["--all", "x y", "$PATH", "a/b", "", ";"] {
            assert!(!allowed(bad))
        }
        assert!(service_allowed("postgresql-x64-16"));
        assert!(!service_allowed("postgresql-x64-16-extra"));
        for (kind, section, item, action) in [
            ("ssh", "docker", "db", "start"),
            ("local", "services", "system", "stop"),
            ("local", "docker", "db", "delete"),
            ("local", "ports", "80", "health"),
        ] {
            assert_eq!(operate(kind, "", section, item, action), Err("invalid"))
        }
    }
}
