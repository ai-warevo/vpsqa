use std::{
    io::Read,
    os::unix::{net::UnixStream, process::CommandExt},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10 * 60);
pub const DEFAULT_OUTPUT_LIMIT: usize = 20 * 1024 * 1024;

const ENV_PATH: &str = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";
const READ_POLL: Duration = Duration::from_millis(50);
const WAIT_STEP: Duration = Duration::from_millis(5);

#[derive(Clone, Debug)]
pub struct ShellConfig {
    pub cwd: PathBuf,
    pub home: PathBuf,
    pub timeout: Duration,
    pub output_limit: usize,
}

impl Default for ShellConfig {
    fn default() -> Self {
        Self {
            cwd: PathBuf::from("/root"),
            home: PathBuf::from("/root"),
            timeout: DEFAULT_TIMEOUT,
            output_limit: DEFAULT_OUTPUT_LIMIT,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunStatus {
    Exit(i32),
    Signal(i32),
    Timeout,
    OutputLimit,
    SpawnFailed,
}

#[derive(Debug)]
pub struct ShellResult {
    pub status: RunStatus,
    pub duration: Duration,
    pub output: Vec<u8>,
}

pub fn run(command: &str, config: &ShellConfig) -> ShellResult {
    let started = Instant::now();
    let (reader, writer) = match UnixStream::pair() {
        Ok(pair) => pair,
        Err(_) => return failed(started),
    };
    let stdout = match writer.try_clone() {
        Ok(stream) => stream,
        Err(_) => return failed(started),
    };
    let stderr = match writer.try_clone() {
        Ok(stream) => stream,
        Err(_) => return failed(started),
    };
    drop(writer);

    let stdout = std::os::fd::OwnedFd::from(stdout);
    let stderr = std::os::fd::OwnedFd::from(stderr);

    let mut process = Command::new("bash");
    process
        .arg("-lc")
        .arg(command)
        .current_dir(&config.cwd)
        .env_clear()
        .env("PATH", ENV_PATH)
        .env("HOME", &config.home)
        .env("LANG", "C.UTF-8")
        .env("USER", "root")
        .env("TERM", "dumb")
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr))
        .process_group(0);

    let mut child = match process.spawn() {
        Ok(child) => child,
        Err(_) => return failed(started),
    };
    // Do not keep parent copies of the child's output descriptors alive.
    drop(process);

    let pid = child.id();
    let overflow = Arc::new(AtomicBool::new(false));
    let finished = Arc::new(AtomicBool::new(false));
    let limit = config.output_limit;

    if reader.set_read_timeout(Some(READ_POLL)).is_err() {
        kill_group(pid);
        let _ = child.wait();
        return failed(started);
    }

    let reader_thread = {
        let overflow = Arc::clone(&overflow);
        let finished = Arc::clone(&finished);
        thread::spawn(move || read_output(reader, limit, &overflow, &finished))
    };

    let deadline = started + config.timeout;
    let mut terminal = None;
    let mut exit_status = None;

    loop {
        if overflow.load(Ordering::Acquire) {
            terminal = Some(RunStatus::OutputLimit);
            break;
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                exit_status = Some(status);
                break;
            }
            Ok(None) => {}
            Err(_) => {
                terminal = Some(RunStatus::SpawnFailed);
                break;
            }
        }
        if Instant::now() >= deadline {
            terminal = Some(RunStatus::Timeout);
            break;
        }
        thread::sleep(WAIT_STEP);
    }

    let status = match terminal {
        Some(status) => {
            kill_group(pid);
            let _ = child.wait();
            status
        }
        None => {
            // The shell exited; background members of its process group must
            // not outlive the command.
            kill_group(pid);
            status_from_exit(
                exit_status.expect("exit status is set when no terminal reason is set"),
            )
        }
    };

    finished.store(true, Ordering::Release);
    let output = reader_thread.join().unwrap_or_default();

    ShellResult {
        status,
        duration: started.elapsed(),
        output,
    }
}

fn failed(started: Instant) -> ShellResult {
    ShellResult {
        status: RunStatus::SpawnFailed,
        duration: started.elapsed(),
        output: Vec::new(),
    }
}

fn read_output(
    mut reader: UnixStream,
    limit: usize,
    overflow: &AtomicBool,
    finished: &AtomicBool,
) -> Vec<u8> {
    let mut output = Vec::with_capacity(limit.min(64 * 1024));
    let mut buffer = [0_u8; 64 * 1024];

    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => append(&mut output, &buffer[..read], limit, overflow),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock
                    || error.kind() == std::io::ErrorKind::TimedOut =>
            {
                if !finished.load(Ordering::Acquire) {
                    continue;
                }
                // The shell and its process group are gone. Drain what is
                // already buffered, then stop even if an escaped process keeps
                // the descriptor open.
                if reader.set_nonblocking(true).is_err() {
                    break;
                }
                loop {
                    match reader.read(&mut buffer) {
                        Ok(0) => break,
                        Ok(read) => append(&mut output, &buffer[..read], limit, overflow),
                        Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                        Err(_) => break,
                    }
                }
                break;
            }
            Err(_) => break,
        }
    }

    output
}

fn append(output: &mut Vec<u8>, bytes: &[u8], limit: usize, overflow: &AtomicBool) {
    let remaining = limit.saturating_sub(output.len());
    if bytes.len() > remaining {
        output.extend_from_slice(&bytes[..remaining]);
        overflow.store(true, Ordering::Release);
    } else {
        output.extend_from_slice(bytes);
    }
}

fn status_from_exit(status: std::process::ExitStatus) -> RunStatus {
    use std::os::unix::process::ExitStatusExt;

    if let Some(code) = status.code() {
        RunStatus::Exit(code)
    } else if let Some(signal) = status.signal() {
        RunStatus::Signal(signal)
    } else {
        RunStatus::SpawnFailed
    }
}

fn kill_group(pid: u32) {
    let Ok(pid) = i32::try_from(pid) else {
        return;
    };
    // The child is the leader of the process group created by
    // CommandExt::process_group(0); negative pid addresses the whole group.
    unsafe {
        libc::kill(-pid, libc::SIGKILL);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn config() -> ShellConfig {
        ShellConfig {
            cwd: std::env::temp_dir(),
            home: std::env::temp_dir(),
            timeout: DEFAULT_TIMEOUT,
            output_limit: DEFAULT_OUTPUT_LIMIT,
        }
    }

    fn marker_path() -> PathBuf {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "aw-devops-bot-shell-{}-{}.pid",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }

    fn is_dead(pid: u32) -> bool {
        let Ok(pid) = i32::try_from(pid) else {
            return true;
        };
        if unsafe { libc::kill(pid, 0) } != 0 {
            return true;
        }
        // A zombie is already dead; it only awaits its parent's wait().
        fs::read_to_string(format!("/proc/{pid}/stat"))
            .map(|stat| stat.split_whitespace().nth(2) == Some("Z"))
            .unwrap_or(true)
    }

    fn wait_dead(pid: u32) {
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if is_dead(pid) {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("process {pid} is still alive");
    }

    #[test]
    fn merges_stdout_and_stderr() {
        let result = run("printf 'out\\n'; printf 'err\\n' >&2", &config());
        assert_eq!(result.status, RunStatus::Exit(0));
        assert_eq!(result.output, b"out\nerr\n");
    }

    #[test]
    fn reports_exit_code_and_signal() {
        assert_eq!(run("exit 7", &config()).status, RunStatus::Exit(7));
        assert_eq!(run("kill -KILL $$", &config()).status, RunStatus::Signal(9));
    }

    #[test]
    fn runs_in_configured_directory_and_environment() {
        let result = run(
            "printf '%s|%s|%s|%s|%s' \"$PWD\" \"$HOME\" \"$LANG\" \"$USER\" \"$TERM\"",
            &config(),
        );
        let output = String::from_utf8(result.output).unwrap();
        assert_eq!(
            output,
            format!(
                "{}|{}|C.UTF-8|root|dumb",
                std::env::temp_dir().display(),
                std::env::temp_dir().display(),
            )
        );
    }

    #[test]
    fn timeout_kills_the_process_group() {
        let marker = marker_path();
        let command = format!("sleep 30 & echo $! > {}; wait", marker.display());
        let config = ShellConfig {
            timeout: Duration::from_millis(100),
            ..config()
        };
        let result = run(&command, &config);
        assert_eq!(result.status, RunStatus::Timeout);
        let pid = fs::read_to_string(&marker)
            .unwrap()
            .trim()
            .parse::<u32>()
            .unwrap();
        wait_dead(pid);
        fs::remove_file(marker).unwrap();
    }

    #[test]
    fn leftover_processes_are_killed_after_shell_exit() {
        let marker = marker_path();
        let result = run(
            &format!("sleep 30 & echo $! > {}", marker.display()),
            &config(),
        );
        assert_eq!(result.status, RunStatus::Exit(0));
        let pid = fs::read_to_string(&marker)
            .unwrap()
            .trim()
            .parse::<u32>()
            .unwrap();
        wait_dead(pid);
        fs::remove_file(marker).unwrap();
    }

    #[test]
    fn output_limit_keeps_the_prefix_and_kills_the_group() {
        let config = ShellConfig {
            output_limit: 32,
            ..config()
        };
        let result = run("head -c 100000 /dev/zero | tr '\\0' a", &config);
        assert_eq!(result.status, RunStatus::OutputLimit);
        assert_eq!(result.output.len(), 32);
        assert!(result.output.iter().all(|byte| *byte == b'a'));
    }

    #[test]
    fn command_without_output_is_a_clean_exit() {
        let result = run("true", &config());
        assert_eq!(result.status, RunStatus::Exit(0));
        assert!(result.output.is_empty());
    }
}
