use crate::core::artifacts::resolve_fxserver_exe;
use crate::core::ports::wait_for_port_release;
use crate::core::registry::ServerRecord;
use anyhow::{anyhow, Context, Result};
use chrono::Utc;
use std::collections::{HashMap, VecDeque};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

const MAX_LOG_LINES: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerState {
    Stopped,
    Starting,
    Running,
    Stopping,
    Crashed,
}

impl ServerState {
    pub fn label(&self) -> &'static str {
        match self {
            ServerState::Stopped => "Stopped",
            ServerState::Starting => "Starting",
            ServerState::Running => "Running",
            ServerState::Stopping => "Stopping",
            ServerState::Crashed => "Crashed",
        }
    }

    pub fn is_active(&self) -> bool {
        matches!(
            self,
            ServerState::Starting | ServerState::Running | ServerState::Stopping
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct LogLine {
    pub timestamp: String,
    pub stream: &'static str,
    pub level: LogLevel,
    pub text: String,
}

/// Strips ANSI CSI (`\x1b[...m`) and OSC (`\x1b]...BEL`) escape sequences
/// (and raw bracketed remnants) from FXServer/txAdmin console lines.
pub fn strip_ansi_codes(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    // Consume CSI sequence until final byte (0x40..=0x7E)
                    for nc in chars.by_ref() {
                        if ('@'..='~').contains(&nc) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    // Consume OSC sequence until BEL (\x07) or ST (\x1b\)
                    while let Some(nc) = chars.next() {
                        if nc == '\x07' {
                            break;
                        }
                        if nc == '\x1b' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                }
                _ => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub fn classify_log_line(text: &str) -> LogLevel {
    let upper = text.to_uppercase();
    if upper.contains("SCRIPT ERROR")
        || upper.contains("ERROR:")
        || upper.contains("SQL ERROR")
        || upper.contains("COULD NOT FIND RESOURCE")
        || upper.contains("FAILED TO LOAD")
        || upper.contains("FATAL")
        || upper.contains("ECONNREFUSED")
    {
        LogLevel::Error
    } else if upper.contains("WARNING") || upper.contains("WARN") || upper.contains("DEPRECATED") {
        LogLevel::Warn
    } else {
        LogLevel::Info
    }
}

struct ManagedProcess {
    child: Child,
    pid: u32,
}

#[derive(Clone, Default)]
pub struct ProcessManager {
    inner: Arc<Mutex<ManagerInner>>,
}

impl PartialEq for ProcessManager {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

#[derive(Default)]
struct ManagerInner {
    processes: HashMap<String, ManagedProcess>,
    states: HashMap<String, ServerState>,
    logs: HashMap<String, VecDeque<LogLine>>,
}

impl ProcessManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_state(&self, server_id: &str) -> ServerState {
        let mut inner = self.inner.lock().unwrap();
        // Refresh dead processes lazily
        let exited = if let Some(proc_entry) = inner.processes.get_mut(server_id) {
            match proc_entry.child.try_wait() {
                Ok(Some(status)) => Some(status.success()),
                _ => None,
            }
        } else {
            None
        };
        if let Some(success) = exited {
            inner.processes.remove(server_id);
            let prev = inner
                .states
                .get(server_id)
                .copied()
                .unwrap_or(ServerState::Stopped);
            let next = if prev == ServerState::Stopping || success {
                ServerState::Stopped
            } else {
                ServerState::Crashed
            };
            inner.states.insert(server_id.to_string(), next);
        }
        inner
            .states
            .get(server_id)
            .copied()
            .unwrap_or(ServerState::Stopped)
    }

    pub fn get_pid(&self, server_id: &str) -> Option<u32> {
        let inner = self.inner.lock().unwrap();
        inner.processes.get(server_id).map(|p| p.pid)
    }

    pub fn get_logs(&self, server_id: &str) -> Vec<LogLine> {
        let inner = self.inner.lock().unwrap();
        inner
            .logs
            .get(server_id)
            .map(|q| q.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn clear_logs(&self, server_id: &str) {
        let mut inner = self.inner.lock().unwrap();
        if let Some(q) = inner.logs.get_mut(server_id) {
            q.clear();
        }
    }

    pub fn push_log(&self, server_id: &str, stream: &'static str, text: String) {
        let clean = strip_ansi_codes(&text);
        let ts = Utc::now().format("%H:%M:%S").to_string();
        // Append to live log file so Pop Out CMD can tail without restarting the server
        if let Ok(log_path) = ensure_server_log_file(server_id) {
            if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(log_path) {
                let _ = writeln!(f, "[{ts}] {clean}");
            }
        }
        let mut inner = self.inner.lock().unwrap();
        let entry = inner.logs.entry(server_id.to_string()).or_default();
        if entry.len() >= MAX_LOG_LINES {
            entry.pop_front();
        }
        entry.push_back(LogLine {
            timestamp: ts,
            stream,
            level: classify_log_line(&clean),
            text: clean,
        });
    }

    pub fn start_server(&self, server: &ServerRecord, cache_root: &Path) -> Result<u32> {
        if self.get_state(&server.id).is_active() {
            return Err(anyhow!("Server '{}' is already running.", server.name));
        }

        let exe = resolve_fxserver_exe(server, cache_root)?;
        let server_root = Path::new(&server.path);
        if !server_root.is_dir() {
            return Err(anyhow!(
                "Server directory '{}' does not exist.",
                server.path
            ));
        }

        let mut cmd = Command::new(&exe);
        // If server lives inside `<root>/txData/<server>.base`, run txAdmin against `<root>/txData`
        let txdata_dir = server_root.parent().filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.eq_ignore_ascii_case("txdata"))
                .unwrap_or(false)
        });

        let working_dir = if server.use_txadmin {
            txdata_dir
                .and_then(|td| td.parent())
                .unwrap_or(server_root)
        } else {
            server_root
        };

        cmd.current_dir(working_dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        if server.use_txadmin {
            cmd.env("TXHOST_TXA_PORT", server.txadmin_port.to_string());
            if let Some(td) = txdata_dir {
                cmd.env("TXHOST_DATA_PATH", td.to_string_lossy().to_string());
            }
        } else {
            cmd.arg("+exec").arg("server.cfg");
        }

        #[cfg(target_os = "windows")]
        cmd.creation_flags(CREATE_NO_WINDOW);

        self.push_log(
            &server.id,
            "sys",
            format!("Launching {} (cwd: {})", exe.display(), working_dir.display()),
        );

        let pid = self.spawn_command(&server.id, cmd)?;
        Ok(pid)
    }

    pub fn spawn_command(&self, server_id: &str, mut cmd: Command) -> Result<u32> {
        let mut child = cmd.spawn().context("Failed to spawn server process")?;
        let pid = child.id();

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        {
            let mut inner = self.inner.lock().unwrap();
            inner
                .states
                .insert(server_id.to_string(), ServerState::Starting);
            inner
                .processes
                .insert(server_id.to_string(), ManagedProcess { child, pid });
        }

        if let Some(out) = stdout {
            let mgr = self.clone();
            let id = server_id.to_string();
            std::thread::spawn(move || {
                use std::io::{BufRead, BufReader};
                for line in BufReader::new(out).lines().map_while(Result::ok) {
                    mgr.mark_running(&id);
                    mgr.push_log(&id, "out", line);
                }
            });
        }

        if let Some(err) = stderr {
            let mgr = self.clone();
            let id = server_id.to_string();
            std::thread::spawn(move || {
                use std::io::{BufRead, BufReader};
                for line in BufReader::new(err).lines().map_while(Result::ok) {
                    mgr.push_log(&id, "err", line);
                }
            });
        }

        self.mark_running(server_id);
        Ok(pid)
    }

    fn mark_running(&self, server_id: &str) {
        let mut inner = self.inner.lock().unwrap();
        if inner.states.get(server_id) == Some(&ServerState::Starting) {
            inner
                .states
                .insert(server_id.to_string(), ServerState::Running);
        }
    }

    pub fn stop_server(&self, server_id: &str) -> Result<()> {
        let pid = {
            let mut inner = self.inner.lock().unwrap();
            if let Some(proc_entry) = inner.processes.get(server_id) {
                let p = proc_entry.pid;
                inner
                    .states
                    .insert(server_id.to_string(), ServerState::Stopping);
                Some(p)
            } else {
                inner
                    .states
                    .insert(server_id.to_string(), ServerState::Stopped);
                None
            }
        };

        if let Some(pid) = pid {
            self.push_log(server_id, "sys", format!("Stopping process tree (PID {pid})..."));
            #[cfg(target_os = "windows")]
            {
                let mut kill = Command::new("taskkill");
                kill.args(["/PID", &pid.to_string(), "/T", "/F"]);
                kill.creation_flags(CREATE_NO_WINDOW);
                let _ = kill.output();
            }

            let mut inner = self.inner.lock().unwrap();
            if let Some(mut proc_entry) = inner.processes.remove(server_id) {
                let _ = proc_entry.child.kill();
                let _ = proc_entry.child.wait();
            }
            inner
                .states
                .insert(server_id.to_string(), ServerState::Stopped);
            drop(inner);
            self.push_log(server_id, "sys", "Server stopped.".to_string());
        }
        Ok(())
    }

    pub fn switch_server(
        &self,
        stop_target: &ServerRecord,
        start_target: &ServerRecord,
        cache_root: &Path,
    ) -> Result<u32> {
        self.stop_server(&stop_target.id)?;
        let _ = wait_for_port_release(stop_target.server_port, Duration::from_secs(6));
        if stop_target.use_txadmin {
            let _ = wait_for_port_release(stop_target.txadmin_port, Duration::from_secs(6));
        }
        self.start_server(start_target, cache_root)
    }

    #[allow(dead_code)]
    pub fn running_server_ids(&self) -> Vec<String> {
        let mut inner = self.inner.lock().unwrap();
        let ids: Vec<String> = inner.processes.keys().cloned().collect();
        let mut active = Vec::new();
        for id in ids {
            let still_running = inner
                .processes
                .get_mut(&id)
                .map(|p| matches!(p.child.try_wait(), Ok(None)))
                .unwrap_or(false);
            if still_running {
                active.push(id);
            } else {
                inner.processes.remove(&id);
                inner.states.insert(id, ServerState::Stopped);
            }
        }
        active
    }
}

pub fn server_log_path(server_id: &str) -> PathBuf {
    let local_app = std::env::var("LOCALAPPDATA")
        .unwrap_or_else(|_| "C:\\Users\\Default\\AppData\\Local".to_string());
    PathBuf::from(local_app)
        .join("FiveM-Project-Manager")
        .join("logs")
        .join(format!("{server_id}.log"))
}

fn ensure_server_log_file(server_id: &str) -> Result<PathBuf> {
    let path = server_log_path(server_id);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    if !path.exists() {
        fs::write(&path, "")?;
    }
    Ok(path)
}

/// Opens a detached external PowerShell/CMD window tailing the live server log.
pub fn pop_out_console_window(server_id: &str, server_name: &str) -> Result<()> {
    let log_path = ensure_server_log_file(server_id)?;
    let safe_title = server_name.replace('\'', "");
    let escaped_path = log_path.to_string_lossy().replace('\'', "''");
    let ps_cmd = format!(
        "$Host.UI.RawUI.WindowTitle = '{safe_title} - Live Console'; Get-Content -Path '{escaped_path}' -Wait -Tail 120"
    );

    Command::new("cmd")
        .args(["/C", "start", "", "powershell", "-NoExit", "-Command", &ps_cmd])
        .spawn()
        .context("Failed to pop out console window")?;
    Ok(())
}

pub fn clear_server_cache(server_root: &Path, is_running: bool) -> Result<usize> {
    if is_running {
        return Err(anyhow!(
            "Cannot clear cache while the server is running. Stop the server first."
        ));
    }
    let cache_dir = server_root.join("cache");
    if !cache_dir.exists() {
        return Ok(0);
    }
    let mut removed = 0;
    for entry in fs::read_dir(&cache_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            fs::remove_dir_all(&path)?;
        } else {
            fs::remove_file(&path)?;
        }
        removed += 1;
    }
    Ok(removed)
}

pub fn open_folder(path: &Path) -> Result<()> {
    open::that(path).with_context(|| format!("Failed to open {}", path.display()))
}

pub fn open_server_cfg(server_root: &Path) -> Result<()> {
    let cfg = server_root.join("server.cfg");
    if !cfg.exists() {
        return Err(anyhow!("server.cfg not found at {}", cfg.display()));
    }
    open::that(&cfg).with_context(|| format!("Failed to open {}", cfg.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn clear_cache_rejects_running_and_preserves_resources() {
        let dir = tempdir().unwrap();
        let cache = dir.path().join("cache");
        let res = dir.path().join("resources");
        fs::create_dir_all(cache.join("files")).unwrap();
        fs::write(cache.join("temp.bin"), "abc").unwrap();
        fs::create_dir_all(&res).unwrap();
        fs::write(res.join("keep.lua"), "print('hi')").unwrap();

        assert!(clear_server_cache(dir.path(), true).is_err());
        let count = clear_server_cache(dir.path(), false).unwrap();
        assert_eq!(count, 2);
        assert!(cache.exists());
        assert_eq!(fs::read_dir(&cache).unwrap().count(), 0);
        assert!(res.join("keep.lua").exists());
    }

    #[test]
    fn strips_ansi_csi_and_osc_sequences() {
        let raw = "\x1b]0;(0) Dev_esx - txAdmin\x07\x1b[38;5;83m[ resources]\x1b[0m \x1b[97mStarted resource ox_inventory\x1b[0m";
        assert_eq!(strip_ansi_codes(raw), "[ resources] Started resource ox_inventory");
    }

    #[test]
    fn classifies_error_and_warn_lines() {
        assert_eq!(
            classify_log_line("[script:qb-core] SCRIPT ERROR: attempt to index nil"),
            LogLevel::Error
        );
        assert_eq!(
            classify_log_line("Warning: deprecated native used"),
            LogLevel::Warn
        );
        assert_eq!(classify_log_line("Started resource chat"), LogLevel::Info);
    }

    #[test]
    fn spawns_and_captures_stub_process_logs() {
        let mgr = ProcessManager::new();
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "echo hello-fivem && echo SCRIPT ERROR: test 1>&2 && ping -n 2 127.0.0.1 >nul"]);
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

        let pid = mgr.spawn_command("stub-1", cmd).unwrap();
        assert!(pid > 0);
        std::thread::sleep(Duration::from_millis(250));
        let logs = mgr.get_logs("stub-1");
        assert!(logs.iter().any(|l| l.text.contains("hello-fivem")));
        assert!(logs.iter().any(|l| l.level == LogLevel::Error));
        mgr.stop_server("stub-1").unwrap();
        assert_eq!(mgr.get_state("stub-1"), ServerState::Stopped);
    }
}
