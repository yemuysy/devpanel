//! Read-only jobs. One generation per independent lane prevents late IPC from
//! reviving a request that the user already cancelled.
use crate::{collect, error_kind, Result, LIMIT};
use std::{
    io::Write,
    process::{Child, ChildStdout, Command, Stdio},
    sync::{
        atomic::{AtomicU64, AtomicUsize, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Default)]
pub struct Lane(Arc<AtomicU64>);

impl Lane {
    pub fn begin(&self, id: u64) -> Probe {
        self.0.fetch_max(id, Ordering::SeqCst);
        Probe {
            lane: self.clone(),
            id,
        }
    }
    pub fn cancel(&self, id: u64) {
        self.0.fetch_max(id.saturating_add(1), Ordering::SeqCst);
    }
}

#[derive(Default)]
pub struct Probe {
    lane: Lane,
    id: u64,
}

static ACTIVE: AtomicUsize = AtomicUsize::new(0);
struct Running;
impl Drop for Running {
    fn drop(&mut self) {
        ACTIVE.fetch_sub(1, Ordering::SeqCst);
    }
}

pub fn drain() {
    let deadline = Instant::now() + Duration::from_millis(500);
    while ACTIVE.load(Ordering::SeqCst) > 0 && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(5));
    }
}

impl Probe {
    pub fn check(&self) -> Result<()> {
        if self.lane.0.load(Ordering::SeqCst) == self.id {
            Ok(())
        } else {
            Err("cancelled")
        }
    }

    pub fn output(&self, cmd: Command, input: &str, seconds: u64) -> Result<Vec<u8>> {
        self.read(cmd, input, seconds, |stream| {
            let bytes = collect(stream);
            if bytes.len() as u64 > LIMIT {
                Err("oversize")
            } else {
                Ok(bytes)
            }
        })
    }

    pub fn read<T: Send + 'static>(
        &self,
        mut cmd: Command,
        input: &str,
        seconds: u64,
        parse: impl FnOnce(ChildStdout) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        ACTIVE.fetch_add(1, Ordering::SeqCst);
        let _running = Running;
        self.check()?;
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        let mut child = cmd
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(if input.is_empty() {
                Stdio::null()
            } else {
                Stdio::piped()
            })
            .spawn()
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => "missing",
                std::io::ErrorKind::PermissionDenied => "denied",
                _ => "unavailable",
            })?;
        #[cfg(windows)]
        let _job = job(&child);
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        if let Some(mut stdin) = child.stdin.take() {
            let payload = input.to_owned();
            thread::spawn(move || {
                let _ = stdin.write_all(payload.as_bytes());
            });
        }
        let (tx, rx) = mpsc::sync_channel(1);
        thread::spawn(move || {
            let _ = tx.send(parse(stdout));
        });
        let err = thread::spawn(move || collect(stderr));
        let deadline = Instant::now() + Duration::from_secs(seconds);
        let result = (|| {
            let data = loop {
                self.pending(deadline)?;
                match rx.recv_timeout(Duration::from_millis(20)) {
                    Ok(value) => break value?,
                    Err(mpsc::RecvTimeoutError::Disconnected) => return Err("incomplete"),
                    Err(mpsc::RecvTimeoutError::Timeout) => (),
                }
            };
            loop {
                self.pending(deadline)?;
                if err.is_finished() {
                    if let Some(status) = child.try_wait().map_err(|_| "unavailable")? {
                        let messages = err.join().map_err(|_| "incomplete")?;
                        return if status.success() {
                            Ok(data)
                        } else {
                            Err(error_kind(&String::from_utf8_lossy(&messages)))
                        };
                    }
                }
                thread::sleep(Duration::from_millis(1));
            }
        })();
        if result.is_err() && child.try_wait().ok().flatten().is_none() {
            terminate(&mut child);
        }
        result
    }
    fn pending(&self, deadline: Instant) -> Result<()> {
        self.check()?;
        if Instant::now() >= deadline {
            return Err("timeout");
        }
        Ok(())
    }
}

fn terminate(child: &mut Child) {
    #[cfg(unix)]
    // SAFETY: the live child leads its own group created by process_group(0).
    unsafe {
        libc::killpg(child.id() as libc::pid_t, libc::SIGKILL);
    }
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(windows)]
fn job(child: &Child) -> Option<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::JobObjects::*;
    // SAFETY: handles stay owned through the calls. A restrictive parent job
    // can refuse nesting, in which case terminate still kills the direct child.
    unsafe {
        let raw = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if raw.is_null() {
            return None;
        }
        let handle = OwnedHandle::from_raw_handle(raw);
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            raw,
            JobObjectExtendedLimitInformation,
            (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            std::mem::size_of_val(&info) as u32,
        ) == 0
            || AssignProcessToJobObject(raw, child.as_raw_handle()) == 0
        {
            return None;
        }
        Some(handle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn late_request_cannot_revive_or_cancel_newer_work() {
        let lane = Lane::default();
        lane.cancel(4);
        let old = lane.begin(4);
        assert_eq!(old.check(), Err("cancelled"));
        let current = lane.begin(5);
        lane.cancel(3);
        assert!(current.check().is_ok());
    }

    #[test]
    fn cancel_silent_child() {
        let lane = Lane::default();
        let read = lane.begin(1);
        let (tx, rx) = mpsc::channel();
        let worker = thread::spawn(move || {
            #[cfg(unix)]
            let mut cmd = Command::new("/bin/sleep");
            #[cfg(unix)]
            cmd.arg("20");
            #[cfg(windows)]
            let mut cmd = Command::new("powershell.exe");
            #[cfg(windows)]
            cmd.args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Start-Sleep -Seconds 20",
            ]);
            read.read(cmd, "", 10, move |s| {
                tx.send(()).unwrap();
                Ok(collect(s))
            })
        });
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let start = Instant::now();
        lane.cancel(1);
        assert_eq!(worker.join().unwrap(), Err("cancelled"));
        assert!(start.elapsed() < Duration::from_secs(2));
    }
}
