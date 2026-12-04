//! One authenticated SSH connection per (host, port, user), shared by every
//! repository on that host, with keepalive and reconnect. Also the host-key
//! policy and the authentication chain.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use russh::client::{self, AuthResult, Handle, Msg};
use russh::{MethodKind, MethodSet};
use russh::keys::agent::client::AgentClient;
use russh::keys::agent::AgentIdentity;
use russh::keys::known_hosts::learn_known_hosts_path;
use russh::keys::{check_known_hosts_path, PrivateKeyWithHashAlg};
use russh::Channel;
use ssh_key::{HashAlg, PublicKey};
use serde::{Deserialize, Serialize};
use specta::Type;
use tokio::sync::Semaphore;
use tokio::time::Instant;

use crate::error::{GitError, Result};
use crate::keys::secrets::PassphraseCache;
use crate::settings::Connection;
use crate::transport::paths::SshSpec;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SshTarget {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub identity_files: Vec<PathBuf>,
    pub identities_only: bool,
}

/// Shared by all SSH transports: the pool, passphrases, host-key policy.
pub struct SshContext {
    pub pool: SshPool,
    pub passphrases: Arc<PassphraseCache>,
    pub known_hosts: PathBuf,
    /// Accept and record unknown host keys without asking (per-repo opt-in
    /// handled by the caller; tests set it directly).
    pub accept_new: std::sync::atomic::AtomicBool,
    /// Host keys offered by servers we refused, keyed by `host:port`, so the
    /// UI can show the fingerprint and "Trust this host" can record it.
    pub offered_keys: Mutex<HashMap<String, PublicKey>>,
    /// Passwords supplied through the UI, keyed by `user@host:port`.
    pub passwords: PassphraseCache,
    /// Where connection states go: the app sends them on as `transport_state` events.
    pub on_state: Mutex<Option<StateSink>>,
}

pub type StateSink = Box<dyn Fn(TransportState) + Send + Sync>;

/// What the connection to one SSH server is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ConnectionState {
    /// Logging in, for the first time or again after the connection was lost.
    Connecting,
    Ready,
    /// The connection failed or was lost for a reason that may pass (the network, the server
    /// restarting); the next attempt is after `retryInMs`.
    Degraded,
    /// It failed for a reason trying again will not fix (a refused login, a changed host key);
    /// the next command tries again.
    Disconnected,
}

/// A change in the connection to `user@host:port`, sent to the frontend as an event.
#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
#[serde(rename_all = "camelCase")]
pub struct TransportState {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub state: ConnectionState,
    /// What went wrong, for Degraded and Disconnected.
    pub detail: Option<String>,
    /// For Degraded: how long until the next attempt.
    pub retry_in_ms: Option<u64>,
}

/// How long to wait before trying again after the n-th network failure in a row.
const BACKOFF: [Duration; 6] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(10),
    Duration::from_secs(30),
    Duration::from_secs(60),
];

pub fn backoff_delay(failures: u32) -> Duration {
    BACKOFF[(failures.max(1) as usize - 1).min(BACKOFF.len() - 1)]
}

/// Failures that may pass by themselves, so they are retried after a pause; anything else (a
/// refused login, a host key, a passphrase) needs the user and is not.
fn passes_by_itself(e: &GitError) -> bool {
    matches!(e, GitError::SshConnectFailed { .. } | GitError::TransportDisconnected { .. } | GitError::Timeout { .. } | GitError::Io { .. })
}

/// Consecutive network failures for one server, and when the next attempt may be made.
struct Backoff {
    failures: u32,
    next_try: Instant,
    error: GitError,
}

impl SshContext {
    pub fn new(passphrases: Arc<PassphraseCache>, known_hosts: PathBuf) -> SshContext {
        SshContext {
            pool: SshPool::default(),
            passphrases,
            known_hosts,
            accept_new: std::sync::atomic::AtomicBool::new(false),
            offered_keys: Mutex::new(HashMap::new()),
            passwords: PassphraseCache::default(),
            on_state: Mutex::new(None),
        }
    }

    fn report(&self, target: &SshTarget, state: ConnectionState, detail: Option<String>, retry_in: Option<Duration>) {
        let ev = TransportState {
            host: target.host.clone(),
            port: target.port,
            user: target.user.clone(),
            state,
            detail,
            retry_in_ms: retry_in.map(|d| d.as_millis() as u64),
        };
        if let Ok(sink) = self.on_state.lock() {
            if let Some(f) = sink.as_ref() {
                f(ev);
            }
        }
    }

    pub fn default_known_hosts() -> PathBuf {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default();
        home.join(".ssh").join("known_hosts")
    }

    /// Record the key a server offered earlier, so the next connect succeeds.
    pub fn trust_offered(&self, host: &str, port: u16) -> Result<()> {
        let key = self
            .offered_keys
            .lock()
            .ok()
            .and_then(|m| m.get(&format!("{host}:{port}")).cloned())
            .ok_or_else(|| GitError::internal("no host key was offered for this host yet"))?;
        if let Some(dir) = self.known_hosts.parent() {
            std::fs::create_dir_all(dir)?;
        }
        learn_known_hosts_path(host, port, &key, &self.known_hosts).map_err(|e| GitError::Io { detail: e.to_string() })
    }
}

/// Resolve the user's `~/.ssh/config` and the repo's explicit settings into a target.
pub fn resolve_target(spec: &SshSpec, connection: &Connection) -> Result<SshTarget> {
    let (c_host, c_user, c_port, c_identity) = match connection {
        Connection::Ssh { host, user, port, identity_file, .. } => (
            Some(host.clone()).filter(|h| !h.trim().is_empty()),
            user.clone(),
            *port,
            identity_file.clone(),
        ),
        _ => (None, None, None, None),
    };
    let alias = c_host.unwrap_or_else(|| spec.host.clone());
    let cfg = russh_config::parse_home(&alias).ok().map(|c| c.host_config);
    combine_target(&alias, spec, c_user, c_port, c_identity, cfg.as_ref())
}

/// Combine the repo's explicit settings, the SSH URL and the `~/.ssh/config` entries that
/// match `alias`. The repo's settings win, then the URL, then the config file, as with
/// `ssh` itself.
fn combine_target(
    alias: &str,
    spec: &SshSpec,
    c_user: Option<String>,
    c_port: Option<u16>,
    c_identity: Option<String>,
    cfg: Option<&russh_config::HostConfig>,
) -> Result<SshTarget> {
    if let Some(c) = cfg {
        if c.proxy_command.is_some() || c.proxy_jump.is_some() {
            return Err(GitError::SshUnsupportedFeature { feature: format!("ProxyCommand/ProxyJump for host {alias}") });
        }
    }
    // The values the file gives are in `HostConfig`. `russh_config::Config::host_name`,
    // `user` and `port` only repeat what was asked for, so they never hold the file's values.
    let host = cfg
        .and_then(|c| c.hostname.clone())
        .map(|h| h.trim().to_string())
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| alias.to_string());
    let user = c_user
        .or_else(|| spec.user.clone())
        .or_else(|| cfg.and_then(|c| c.user.clone()))
        .or_else(|| std::env::var("USER").ok())
        .or_else(|| std::env::var("USERNAME").ok())
        .unwrap_or_else(|| "root".to_string());
    let port = c_port.or(spec.port).or_else(|| cfg.and_then(|c| c.port)).unwrap_or(22);
    let mut identity_files: Vec<PathBuf> = Vec::new();
    if let Some(f) = c_identity.filter(|f| !f.trim().is_empty()) {
        identity_files.push(PathBuf::from(f));
    }
    if let Some(files) = cfg.and_then(|c| c.identity_file.clone()) {
        identity_files.extend(files);
    }
    // russh-config does not expose IdentitiesOnly; an explicit identity file implies it.
    let identities_only = !identity_files.is_empty();
    Ok(SshTarget { host, port, user, identity_files, identities_only })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HostKeyVerdict {
    Known,
    Unknown,
    Changed,
}

struct ClientHandler {
    host: String,
    port: u16,
    known_hosts: PathBuf,
    accept_new: bool,
    verdict: Arc<Mutex<Option<(HostKeyVerdict, PublicKey)>>>,
}

impl client::Handler for ClientHandler {
    type Error = russh::Error;

    async fn check_server_key(&mut self, key: &russh::keys::PublicKeyOrCertificate) -> std::result::Result<bool, Self::Error> {
        let pk: PublicKey = match key {
            russh::keys::PublicKeyOrCertificate::PublicKey { key, .. } => key.clone(),
            russh::keys::PublicKeyOrCertificate::Certificate(certificate) => {
                PublicKey::from(certificate.public_key().clone())
            }
        };
        let verdict = match check_known_hosts_path(&self.host, self.port, &pk, &self.known_hosts) {
            Ok(true) => HostKeyVerdict::Known,
            Ok(false) => {
                if self.accept_new {
                    if let Some(dir) = self.known_hosts.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    match learn_known_hosts_path(&self.host, self.port, &pk, &self.known_hosts) {
                        Ok(()) => HostKeyVerdict::Known,
                        Err(_) => HostKeyVerdict::Unknown,
                    }
                } else {
                    HostKeyVerdict::Unknown
                }
            }
            Err(russh::keys::Error::KeyChanged { .. }) => HostKeyVerdict::Changed,
            // Missing known_hosts file counts as unknown.
            Err(_) => {
                if self.accept_new {
                    let _ = self.known_hosts.parent().map(std::fs::create_dir_all);
                    match learn_known_hosts_path(&self.host, self.port, &pk, &self.known_hosts) {
                        Ok(()) => HostKeyVerdict::Known,
                        Err(_) => HostKeyVerdict::Unknown,
                    }
                } else {
                    HostKeyVerdict::Unknown
                }
            }
        };
        if let Ok(mut v) = self.verdict.lock() {
            *v = Some((verdict, pk));
        }
        Ok(verdict == HostKeyVerdict::Known)
    }
}

pub struct SshConn {
    handle: tokio::sync::Mutex<Handle<ClientHandler>>,
    /// OpenSSH servers default `MaxSessions` to 10; stay under it.
    pub slots: Arc<Semaphore>,
}

impl SshConn {
    pub async fn open_session(&self) -> Result<Channel<Msg>> {
        let h = self.handle.lock().await;
        h.channel_open_session().await.map_err(|e| GitError::TransportDisconnected { detail: e.to_string() })
    }
    pub async fn is_closed(&self) -> bool {
        self.handle.lock().await.is_closed()
    }
}

#[derive(Default)]
pub struct SshPool {
    conns: tokio::sync::Mutex<HashMap<(String, u16, String), Arc<SshConn>>>,
    backoff: Mutex<HashMap<(String, u16, String), Backoff>>,
}

/// The error from the last attempt, saying when the next one is.
fn error_with_retry(error: GitError, wait: Duration) -> GitError {
    let secs = wait.as_secs_f64().ceil() as u64;
    match error {
        GitError::SshConnectFailed { host, detail } => {
            GitError::SshConnectFailed { host, detail: format!("{detail} (trying again in {secs} s)") }
        }
        other => other,
    }
}

fn fingerprint(pk: &PublicKey) -> String {
    pk.fingerprint(HashAlg::Sha256).to_string()
}

impl SshPool {
    /// The open connection to `target`, or a new one. After a failure that may pass by itself,
    /// attempts wait 1, 2, 5, 10, 30, then 60 seconds; until then this fails at once with the last
    /// error, so every status poll and command does not try to connect again. Each attempt and
    /// its outcome is reported through `SshContext::on_state`.
    pub async fn get_or_connect(&self, target: &SshTarget, ctx: &SshContext) -> Result<Arc<SshConn>> {
        let key = (target.host.clone(), target.port, target.user.clone());
        let mut conns = self.conns.lock().await;
        if let Some(c) = conns.get(&key) {
            if !c.is_closed().await {
                return Ok(c.clone());
            }
            conns.remove(&key);
        }
        if let Some((error, wait)) = self.waiting(&key) {
            return Err(error_with_retry(error, wait));
        }
        ctx.report(target, ConnectionState::Connecting, None, None);
        match connect(target, ctx).await {
            Ok(conn) => {
                self.backoff.lock().expect("backoff lock").remove(&key);
                ctx.report(target, ConnectionState::Ready, None, None);
                let conn = Arc::new(conn);
                conns.insert(key, conn.clone());
                Ok(conn)
            }
            Err(e) if passes_by_itself(&e) => {
                let mut backoff = self.backoff.lock().expect("backoff lock");
                let failures = backoff.get(&key).map_or(1, |b| b.failures + 1);
                let wait = backoff_delay(failures);
                backoff.insert(key, Backoff { failures, next_try: Instant::now() + wait, error: e.clone() });
                ctx.report(target, ConnectionState::Degraded, Some(e.to_string()), Some(wait));
                Err(e)
            }
            Err(e) => {
                self.backoff.lock().expect("backoff lock").remove(&key);
                ctx.report(target, ConnectionState::Disconnected, Some(e.to_string()), None);
                Err(e)
            }
        }
    }

    /// The last error and the time left, while `key` must wait before trying again.
    fn waiting(&self, key: &(String, u16, String)) -> Option<(GitError, Duration)> {
        let backoff = self.backoff.lock().expect("backoff lock");
        let b = backoff.get(key)?;
        let now = Instant::now();
        (now < b.next_try).then(|| (b.error.clone(), b.next_try - now))
    }

    /// Whether a connection to `target` is open now. Never connects, and never waits: while
    /// another caller holds the pool (connecting, say), the answer is no.
    pub fn is_open(&self, target: &SshTarget) -> bool {
        let key = (target.host.clone(), target.port, target.user.clone());
        let Ok(conns) = self.conns.try_lock() else { return false };
        conns.get(&key).is_some_and(|c| c.handle.try_lock().is_ok_and(|h| !h.is_closed()))
    }

    pub async fn disconnect_all(&self) {
        let mut conns = self.conns.lock().await;
        for (_, c) in conns.drain() {
            let h = c.handle.lock().await;
            let _ = h.disconnect(russh::Disconnect::ByApplication, "StashPanda closing", "").await;
        }
    }
}

async fn connect(target: &SshTarget, ctx: &SshContext) -> Result<SshConn> {
    let config = Arc::new(client::Config {
        keepalive_interval: Some(Duration::from_secs(15)),
        keepalive_max: 3,
        inactivity_timeout: None,
        ..Default::default()
    });
    let verdict = Arc::new(Mutex::new(None));
    let handler = ClientHandler {
        host: target.host.clone(),
        port: target.port,
        known_hosts: ctx.known_hosts.clone(),
        accept_new: ctx.accept_new.load(std::sync::atomic::Ordering::Relaxed),
        verdict: verdict.clone(),
    };
    let addr = (target.host.as_str(), target.port);
    let connect_fut = client::connect(config, addr, handler);
    let mut handle = match tokio::time::timeout(Duration::from_secs(20), connect_fut).await {
        Err(_) => {
            return Err(GitError::SshConnectFailed { host: target.host.clone(), detail: "timed out after 20s".into() })
        }
        Ok(Err(e)) => {
            let v = verdict.lock().ok().and_then(|g| g.clone());
            return Err(match v {
                Some((HostKeyVerdict::Unknown, pk)) => {
                    if let Ok(mut m) = ctx.offered_keys.lock() {
                        m.insert(format!("{}:{}", target.host, target.port), pk.clone());
                    }
                    GitError::SshHostKeyUnknown { host: target.host.clone(), port: target.port, fingerprint: fingerprint(&pk) }
                }
                Some((HostKeyVerdict::Changed, pk)) => {
                    GitError::SshHostKeyChanged { host: target.host.clone(), port: target.port, fingerprint: fingerprint(&pk) }
                }
                _ => GitError::SshConnectFailed { host: target.host.clone(), detail: e.to_string() },
            });
        }
        Ok(Ok(h)) => h,
    };

    let mut tried: Vec<String> = Vec::new();
    // The methods the server still accepts, from its last refusal.
    let mut methods: Option<MethodSet> = None;
    let rsa_hash = handle.best_supported_rsa_hash().await.ok().flatten().flatten();

    // 1. Agent (unless IdentitiesOnly).
    if !target.identities_only {
        if let Some(ok) = try_agent(&mut handle, &target.user, rsa_hash, &mut tried, &mut methods).await {
            if ok {
                return Ok(SshConn { handle: tokio::sync::Mutex::new(handle), slots: Arc::new(Semaphore::new(8)) });
            }
        }
    }
    // 2. Identity files (explicit ones, then the usual defaults).
    let mut files = target.identity_files.clone();
    if !target.identities_only {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default();
        for n in ["id_ed25519", "id_ecdsa", "id_rsa"] {
            files.push(home.join(".ssh").join(n));
        }
    }
    // The first usual key file (`~/.ssh/id_ed25519` and the others) that needs its passphrase.
    let mut locked: Option<GitError> = None;
    for f in files {
        let f = expand_tilde(&f);
        if !f.is_file() {
            continue;
        }
        let path_s = f.to_string_lossy().into_owned();
        let bytes = match std::fs::read(&f) {
            Ok(b) => b,
            Err(_) => continue,
        };
        // Explicit identity: the UI must ask for the passphrase when it is missing or wrong.
        let explicit = target.identity_files.iter().any(|x| expand_tilde(x) == f);
        // The passphrase cache (and so the keychain) is only asked for a key that needs one.
        let key = match crate::keys::load_private_key(&path_s, &bytes, None) {
            Err(GitError::SshNeedsPassphrase { .. }) => match ctx.passphrases.get(&path_s) {
                Some(pass) => crate::keys::load_private_key(&path_s, &bytes, Some(pass.as_str())),
                None => Err(GitError::SshNeedsPassphrase { path: path_s.clone() }),
            },
            other => other,
        };
        let key = match key {
            Ok(k) => k,
            Err(e @ (GitError::SshNeedsPassphrase { .. } | GitError::SshWrongPassphrase { .. })) => {
                if matches!(e, GitError::SshWrongPassphrase { .. }) {
                    // A remembered passphrase that no longer fits (the key was re-encrypted
                    // elsewhere) is dropped, so the next prompt is not overruled by it.
                    let _ = ctx.passphrases.forget(&path_s);
                }
                tried.push(format!("key {} (needs passphrase)", f.display()));
                if explicit {
                    return Err(e);
                }
                locked.get_or_insert(e);
                continue;
            }
            Err(e) => {
                tried.push(format!("key {} ({e})", f.display()));
                continue;
            }
        };
        tried.push(format!("key {}", f.display()));
        let k = PrivateKeyWithHashAlg::new(Arc::new(key), rsa_hash);
        match handle.authenticate_publickey(target.user.clone(), k).await {
            Ok(AuthResult::Success) => {
                return Ok(SshConn { handle: tokio::sync::Mutex::new(handle), slots: Arc::new(Semaphore::new(8)) });
            }
            Ok(AuthResult::Failure { remaining_methods, .. }) => methods = Some(remaining_methods),
            Err(e) => {
                return Err(GitError::SshConnectFailed { host: target.host.clone(), detail: e.to_string() });
            }
        }
    }
    // 3. Password supplied through the UI. A refused one is forgotten, so the UI asks again.
    let password_key = password_key(&target.user, &target.host, target.port);
    // Nothing else got in, and a usual key file is encrypted: ask for its passphrase, as OpenSSH
    // does, unless a password from the UI is waiting to be tried, or the server takes passwords.
    // A server that takes passwords gets the password prompt instead, as OpenSSH falls back to
    // one when its passphrase prompt is skipped; choosing the key in the connection settings
    // makes it an explicit identity, which still asks for its passphrase.
    if let Some(e) = locked {
        if ctx.passwords.get(&password_key).is_none() {
            if methods.is_none() {
                if let Ok(AuthResult::Failure { remaining_methods, .. }) = handle.authenticate_none(target.user.clone()).await {
                    methods = Some(remaining_methods);
                }
            }
            if !methods.as_ref().is_some_and(|m| m.contains(&MethodKind::Password)) {
                let _ = handle.disconnect(russh::Disconnect::ByApplication, "passphrase needed", "").await;
                return Err(e);
            }
        }
    }
    let mut password_rejected = false;
    if let Some(pw) = ctx.passwords.get(&password_key) {
        tried.push("password".into());
        match handle.authenticate_password(target.user.clone(), pw.to_string()).await {
            Ok(AuthResult::Success) => {
                return Ok(SshConn { handle: tokio::sync::Mutex::new(handle), slots: Arc::new(Semaphore::new(8)) });
            }
            Ok(AuthResult::Failure { remaining_methods, .. }) => {
                methods = Some(remaining_methods);
                password_rejected = true;
                let _ = ctx.passwords.forget(&password_key);
            }
            Err(e) => {
                return Err(GitError::SshConnectFailed { host: target.host.clone(), detail: e.to_string() });
            }
        }
    }
    // Nothing was tried (no agent, no key files): ask the server which methods it accepts.
    if methods.is_none() {
        if let Ok(AuthResult::Failure { remaining_methods, .. }) = handle.authenticate_none(target.user.clone()).await {
            methods = Some(remaining_methods);
        }
    }
    let password_allowed = methods.is_some_and(|m| m.contains(&MethodKind::Password));
    let _ = handle.disconnect(russh::Disconnect::ByApplication, "authentication failed", "").await;
    Err(GitError::SshAuthFailed {
        host: target.host.clone(),
        port: Some(target.port),
        user: Some(target.user.clone()),
        methods_tried: tried,
        password_allowed,
        password_rejected,
    })
}

/// How `ssh_set_password` and the connection files a password.
pub fn password_key(user: &str, host: &str, port: u16) -> String {
    format!("{user}@{host}:{port}")
}

fn expand_tilde(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix("~/").or_else(|| s.strip_prefix("~\\")) {
        if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
            return PathBuf::from(home).join(rest);
        }
    }
    p.to_path_buf()
}

/// Returns Some(true) on success, Some(false) when the agent had keys but none
/// worked, None when no agent was reachable.
async fn try_agent(
    handle: &mut Handle<ClientHandler>,
    user: &str,
    rsa_hash: Option<HashAlg>,
    tried: &mut Vec<String>,
    methods: &mut Option<MethodSet>,
) -> Option<bool> {
    #[cfg(unix)]
    let mut agent = AgentClient::connect_env().await.ok()?;
    #[cfg(windows)]
    let mut agent = match AgentClient::connect_named_pipe(r"\\.\pipe\openssh-ssh-agent").await {
        Ok(a) => a,
        Err(_) => return None,
    };
    let ids = agent.request_identities().await.ok()?;
    if ids.is_empty() {
        return None;
    }
    for id in ids {
        let key = match id {
            AgentIdentity::PublicKey { key, .. } => key,
            AgentIdentity::Certificate { .. } => continue,
        };
        tried.push(format!("agent key {}", fingerprint(&key)));
        let hash = if key.algorithm().is_rsa() { rsa_hash } else { None };
        match handle.authenticate_publickey_with(user.to_string(), key, hash, &mut agent).await {
            Ok(AuthResult::Success) => return Some(true),
            Ok(AuthResult::Failure { remaining_methods, .. }) => *methods = Some(remaining_methods),
            Err(_) => return Some(false),
        }
    }
    Some(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = "Host box\n  HostName 192.0.2.7\n  User deploy\n  Port 2222\n  IdentityFile ~/.ssh/box\n\nHost *\n  User fallback\n";

    fn spec(user: Option<&str>, host: &str, port: Option<u16>) -> SshSpec {
        SshSpec { user: user.map(str::to_string), host: host.to_string(), port, path: "/srv/repo".to_string() }
    }

    fn host_config(alias: &str) -> russh_config::HostConfig {
        russh_config::parse(CONFIG, alias).unwrap().host_config
    }

    #[test]
    fn alias_takes_host_name_user_and_port_from_the_config() {
        let cfg = host_config("box");
        let t = combine_target("box", &spec(None, "box", None), None, None, None, Some(&cfg)).unwrap();
        assert_eq!(t.host, "192.0.2.7");
        assert_eq!(t.user, "deploy");
        assert_eq!(t.port, 2222);
        assert_eq!(t.identity_files.len(), 1);
    }

    #[test]
    fn url_and_repo_settings_win_over_the_config() {
        let cfg = host_config("box");
        let t = combine_target("box", &spec(Some("git"), "box", Some(22)), None, None, None, Some(&cfg)).unwrap();
        assert_eq!((t.host.as_str(), t.user.as_str(), t.port), ("192.0.2.7", "git", 22));
        let t = combine_target("box", &spec(Some("git"), "box", Some(22)), Some("me".into()), Some(2200), None, Some(&cfg)).unwrap();
        assert_eq!((t.user.as_str(), t.port), ("me", 2200));
    }

    #[test]
    fn host_without_a_host_name_keeps_its_own_name() {
        let cfg = host_config("example.org");
        let t = combine_target("example.org", &spec(None, "example.org", None), None, None, None, Some(&cfg)).unwrap();
        assert_eq!((t.host.as_str(), t.user.as_str(), t.port), ("example.org", "fallback", 22));
    }
}
