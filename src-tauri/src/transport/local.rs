//! Run an executable directly on the machine StashPanda runs on. Also used for
//! Windows `git.exe` invoked from inside WSL through interop.

use std::path::PathBuf;
use std::process::Stdio;

use async_trait::async_trait;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::process::{Child, Command};

use super::paths::{NativePath, PathMapper};
use super::{Cmd, Process, Program, StdinMode, Transport, TransportInfo, TransportKind};
use crate::error::{GitError, Result};
use crate::git::versions::{GitVersion, MIN_GIT};

pub struct LocalTransport {
    pub git: PathBuf,
    pub mapper: Box<dyn PathMapper>,
    /// True when `git` is a Windows executable reached from Linux; the
    /// resolver uses it to phrase warnings, the transport treats it the same.
    pub windows_git_from_linux: bool,
}

pub struct TokioProcess {
    pub child: Child,
    /// Taken at spawn, since `Child::id` forgets it once the process has been waited for.
    pid: Option<u32>,
    /// Spawned with `Cmd::own_session`: terminate and kill reach its whole process group (Unix)
    /// or process tree (Windows).
    own_session: bool,
    /// `wait` has reported the exit, so the pid may already belong to another process.
    exited: bool,
}

impl TokioProcess {
    pub fn new(child: Child) -> TokioProcess {
        let pid = child.id();
        TokioProcess { child, pid, own_session: false, exited: false }
    }

    fn with_own_session(child: Child) -> TokioProcess {
        let pid = child.id();
        TokioProcess { child, pid, own_session: true, exited: false }
    }
}

impl Drop for TokioProcess {
    /// `kill_on_drop` reaches only the process itself. One with its own session takes the rest of
    /// its group or tree with it.
    fn drop(&mut self) {
        let (true, false, Some(pid)) = (self.own_session, self.exited, self.pid) else { return };
        #[cfg(unix)]
        let _ = signal_group(pid, SIGKILL);
        #[cfg(not(unix))]
        tauri::async_runtime::spawn(async move {
            let _ = kill_tree(pid).await;
        });
    }
}

/// Make the child lead a new session, so it has no controlling terminal and its pid is also the
/// id of the process group its children join.
#[cfg(unix)]
fn set_own_session(c: &mut Command) {
    // SAFETY: setsid is async-signal-safe and touches no memory of the parent.
    unsafe {
        c.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

#[cfg(not(unix))]
fn set_own_session(_: &mut Command) {}

/// Send `signal` to every process in the group `pgid` leads.
#[cfg(unix)]
fn signal_group(pgid: u32, signal: i32) -> Result<()> {
    // SAFETY: a plain system call; a negative pid addresses the process group.
    let rc = unsafe { libc::kill(-(pgid as i32), signal) };
    let err = std::io::Error::last_os_error();
    // ESRCH: the whole group has already exited.
    if rc == -1 && err.raw_os_error() != Some(libc::ESRCH) {
        return Err(err.into());
    }
    Ok(())
}

#[cfg(unix)]
const SIGTERM: i32 = libc::SIGTERM;
#[cfg(unix)]
const SIGKILL: i32 = libc::SIGKILL;

#[cfg_attr(unix, allow(dead_code))]
/// Kill `pid` and every process it started, with `taskkill /T /F`. Git for Windows' `git.exe` in
/// `cmd\` is a launcher that starts the real `git.exe` in `mingw64\bin\`, which in turn starts
/// `git-remote-https.exe` or `ssh.exe`; killing only the first leaves the others running.
async fn kill_tree(pid: u32) -> Result<()> {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    let mut c = base_command(&format!(r"{root}\System32\taskkill.exe"));
    c.args(["/T", "/F", "/PID", &pid.to_string()]);
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    c.status().await?;
    Ok(())
}

#[async_trait]
impl Process for TokioProcess {
    fn stdin(&mut self) -> Option<Box<dyn AsyncWrite + Send + Unpin>> {
        self.child.stdin.take().map(|s| Box::new(s) as _)
    }
    fn stdout(&mut self) -> Option<Box<dyn AsyncRead + Send + Unpin>> {
        self.child.stdout.take().map(|s| Box::new(s) as _)
    }
    fn stderr(&mut self) -> Option<Box<dyn AsyncRead + Send + Unpin>> {
        self.child.stderr.take().map(|s| Box::new(s) as _)
    }
    async fn wait(&mut self) -> Result<Option<i32>> {
        let status = self.child.wait().await?;
        self.exited = true;
        Ok(status.code())
    }
    async fn kill(&mut self) -> Result<()> {
        if let (true, Some(pid)) = (self.own_session, self.pid) {
            #[cfg(unix)]
            signal_group(pid, SIGKILL)?;
            #[cfg(not(unix))]
            kill_tree(pid).await?;
        }
        self.child.kill().await?;
        Ok(())
    }
    async fn terminate(&mut self) -> Result<()> {
        match (self.own_session, self.pid) {
            #[cfg(unix)]
            (true, Some(pid)) => signal_group(pid, SIGTERM),
            #[cfg(not(unix))]
            (true, Some(pid)) => kill_tree(pid).await,
            _ => self.kill().await,
        }
    }
}

/// Build a `tokio::process::Command` that never shows a console window on
/// Windows and never inherits stdio (a GUI process has no console handles).
pub fn base_command(program: &str) -> Command {
    let mut c = Command::new(program);
    c.kill_on_drop(true);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

pub fn apply_stdin(c: &mut Command, mode: &StdinMode) {
    match mode {
        StdinMode::Null => c.stdin(Stdio::null()),
        StdinMode::Piped | StdinMode::Bytes(_) => c.stdin(Stdio::piped()),
    };
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
}

/// `WSLENV` for a Windows program started from inside WSL: interop hands a Linux environment
/// variable on only when `WSLENV` names it, so without this Windows `git.exe` would never see
/// `GIT_TERMINAL_PROMPT` or `LC_ALL`. The names in `env` come first, then whatever `existing`
/// (the user's own `WSLENV`) already lists.
fn wslenv(env: &[(String, String)], existing: Option<String>) -> String {
    let mut names: Vec<String> = env.iter().map(|(k, _)| k.clone()).collect();
    names.extend(existing.filter(|e| !e.is_empty()));
    names.join(":")
}

impl LocalTransport {
    fn program_path(&self, p: &Program) -> String {
        match p {
            Program::Git => self.git.to_string_lossy().into_owned(),
            Program::Other(s) => s.clone(),
        }
    }
}

#[async_trait]
impl Transport for LocalTransport {
    fn kind(&self) -> TransportKind {
        TransportKind::Local
    }
    fn paths(&self) -> &dyn PathMapper {
        self.mapper.as_ref()
    }
    fn render(&self, cmd: &Cmd) -> Vec<String> {
        let mut v = Vec::with_capacity(cmd.args.len() + 1);
        v.push(self.program_path(&cmd.program));
        v.extend(cmd.args.iter().cloned());
        v
    }
    async fn spawn(&self, cmd: Cmd) -> Result<Box<dyn Process>> {
        let program = self.program_path(&cmd.program);
        let mut c = base_command(&program);
        c.args(&cmd.args);
        for (k, v) in &cmd.env {
            c.env(k, v);
        }
        if self.windows_git_from_linux && !cmd.env.is_empty() {
            c.env("WSLENV", wslenv(&cmd.env, std::env::var("WSLENV").ok()));
        }
        // Not for Windows `git.exe` reached from Linux: its `ssh` cannot start a Linux program.
        if let (Some(askpass), false) = (&cmd.askpass, self.windows_git_from_linux) {
            let exe = crate::askpass::exe_for_env(&askpass.exe);
            c.env("SSH_ASKPASS", &exe).env("GIT_ASKPASS", &exe);
            // Without this, ssh only uses the helper when DISPLAY is set.
            c.env("SSH_ASKPASS_REQUIRE", "force");
            c.env(crate::askpass::ENDPOINT_ENV, &askpass.endpoint);
        }
        apply_stdin(&mut c, &cmd.stdin);
        if cmd.own_session {
            set_own_session(&mut c);
        }
        let child = c.spawn().map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                GitError::GitNotFound {
                    searched: vec![program.clone()],
                }
            } else {
                GitError::Io {
                    detail: format!("could not start {program}: {e}"),
                }
            }
        })?;
        Ok(Box::new(if cmd.own_session { TokioProcess::with_own_session(child) } else { TokioProcess::new(child) }))
    }
    async fn probe(&self) -> Result<TransportInfo> {
        let out = self
            .run(Cmd::git("version", vec!["--version".into()]))
            .await?;
        if !out.success() {
            return Err(GitError::CommandFailed {
                label: "version".into(),
                argv: self.render(&Cmd::git("version", vec!["--version".into()])),
                exit_code: out.exit_code,
                stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            });
        }
        let git_version = GitVersion::parse(&out.stdout)?;
        if git_version < MIN_GIT {
            return Err(GitError::GitVersionTooOld {
                found: git_version.to_string(),
                required: MIN_GIT.to_string(),
            });
        }
        Ok(TransportInfo {
            git_version,
            git_executable: self.git.to_string_lossy().into_owned(),
            warnings: Vec::new(),
        })
    }
    async fn read_file(&self, path: &NativePath, limit: usize) -> Result<Vec<u8>> {
        // The native path is also a host path for Local, except for Windows
        // git driven from Linux, where the host view is the /mnt path.
        let host = self.mapper.to_host(path)?;
        let meta = tokio::fs::metadata(&host.0).await?;
        if meta.len() as usize > limit {
            return Err(GitError::TooLarge {
                bytes: meta.len(),
                limit: limit as u64,
            });
        }
        Ok(tokio::fs::read(&host.0).await?)
    }
    async fn write_file(&self, path: &NativePath, bytes: &[u8]) -> Result<()> {
        // `fs::write` opens the existing file with truncation, which keeps its mode.
        let host = self.mapper.to_host(path)?;
        Ok(tokio::fs::write(&host.0, bytes).await?)
    }
    async fn remove_file(&self, path: &NativePath) -> Result<()> {
        let host = self.mapper.to_host(path)?;
        match tokio::fs::remove_file(&host.0).await {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
    async fn modified_times(&self, paths: &[NativePath]) -> Result<Vec<Option<i64>>> {
        super::host_modified_times(self.mapper.as_ref(), paths).await
    }
    async fn symlinks(&self, paths: &[NativePath]) -> Result<Vec<bool>> {
        super::host_symlinks(self.mapper.as_ref(), paths).await
    }
    async fn list_dir(&self, path: &NativePath) -> Result<Option<Vec<String>>> {
        super::host_list_dir(self.mapper.as_ref(), path).await
    }
    async fn remove_dir_all(&self, path: &NativePath) -> Result<()> {
        super::host_remove_dir_all(self.mapper.as_ref(), path).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wslenv_names_the_variables_before_the_users_own() {
        let env = vec![("GIT_TERMINAL_PROMPT".to_string(), "0".to_string()), ("LC_ALL".to_string(), "C.UTF-8".to_string())];
        assert_eq!(wslenv(&env, None), "GIT_TERMINAL_PROMPT:LC_ALL");
        assert_eq!(wslenv(&env, Some(String::new())), "GIT_TERMINAL_PROMPT:LC_ALL");
        assert_eq!(wslenv(&env, Some("USERPROFILE/p:TERM".into())), "GIT_TERMINAL_PROMPT:LC_ALL:USERPROFILE/p:TERM");
    }

    /// A process that exits without reading its input still gives its exit code and stderr,
    /// not a broken pipe. 4 MB is far more than a pipe holds, so the write always hits it.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_process_that_ignores_its_input_still_reports_its_exit() {
        use crate::transport::paths::IdentityMapper;
        let t = LocalTransport { git: "git".into(), mapper: Box::new(IdentityMapper), windows_git_from_linux: false };
        let mut cmd = Cmd::git("t", vec!["-c".into(), "echo refused >&2; exit 3".into()]).stdin_bytes(vec![b'x'; 4 << 20]);
        cmd.program = Program::Other("sh".into());
        let out = t.run(cmd).await.unwrap();
        assert_eq!(out.exit_code, Some(3));
        assert_eq!(String::from_utf8_lossy(&out.stderr), "refused\n");
    }
}
