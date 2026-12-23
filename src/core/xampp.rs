use crate::core::config::MysqlConnectionInfo;
use crate::core::ports::is_tcp_port_open;
use anyhow::{anyhow, Context, Result};
use std::path::Path;
use std::process::Command;
use sysinfo::System;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServiceStatus {
    pub running: bool,
    pub pid: Option<u32>,
    pub port: u16,
    pub alt_port_open: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct XamppStatus {
    pub installed: bool,
    pub path: String,
    pub apache: ServiceStatus,
    pub mysql: ServiceStatus,
}

pub fn check_xampp_status(xampp_path: &str) -> XamppStatus {
    let root = Path::new(xampp_path);
    if !root.is_dir() {
        return XamppStatus {
            installed: false,
            path: xampp_path.to_string(),
            apache: ServiceStatus {
                port: 80,
                ..Default::default()
            },
            mysql: ServiceStatus {
                port: 3306,
                ..Default::default()
            },
        };
    }

    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

    let mut apache_pid = None;
    let mut mysql_pid = None;

    for (pid, process) in sys.processes() {
        let name = process.name().to_string_lossy().to_lowercase();
        if apache_pid.is_none() && (name == "httpd.exe" || name == "apache2.exe") {
            apache_pid = Some(pid.as_u32());
        }
        if mysql_pid.is_none() && (name == "mysqld.exe" || name == "mariadbd.exe") {
            mysql_pid = Some(pid.as_u32());
        }
    }

    let port_80 = is_tcp_port_open(80);
    let port_443 = is_tcp_port_open(443);
    let port_3306 = is_tcp_port_open(3306);

    XamppStatus {
        installed: true,
        path: xampp_path.to_string(),
        apache: ServiceStatus {
            running: apache_pid.is_some() || port_80,
            pid: apache_pid,
            port: 80,
            alt_port_open: port_443,
        },
        mysql: ServiceStatus {
            running: mysql_pid.is_some() || port_3306,
            pid: mysql_pid,
            port: 3306,
            alt_port_open: false,
        },
    }
}

pub fn run_xampp_script(xampp_path: &str, script_name: &str) -> Result<()> {
    let script = Path::new(xampp_path).join(script_name);
    if !script.is_file() {
        return Err(anyhow!("XAMPP script not found: {}", script.display()));
    }

    let mut cmd = Command::new("cmd");
    cmd.current_dir(xampp_path)
        .args(["/C", &script.to_string_lossy()]);

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    cmd.spawn()
        .with_context(|| format!("Failed to execute {}", script.display()))?;
    Ok(())
}

fn is_any_process_running(names: &[&str]) -> bool {
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    sys.processes().values().any(|p| {
        let pname = p.name().to_string_lossy().to_lowercase();
        names.iter().any(|n| pname == *n)
    })
}

fn wait_until_stopped(names: &[&str], port: u16, timeout_ms: u64) -> bool {
    let start = std::time::Instant::now();
    let limit = std::time::Duration::from_millis(timeout_ms);
    while start.elapsed() < limit {
        if !is_any_process_running(names) && !is_tcp_port_open(port) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    !is_any_process_running(names) && !is_tcp_port_open(port)
}

fn wait_until_port_ready(port: u16, timeout_ms: u64) -> bool {
    let start = std::time::Instant::now();
    let limit = std::time::Duration::from_millis(timeout_ms);
    while start.elapsed() < limit {
        if is_tcp_port_open(port) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    is_tcp_port_open(port)
}

fn kill_process_by_name(image_name: &str) -> Result<()> {
    let mut cmd = Command::new("taskkill");
    cmd.args(["/IM", image_name, "/T", "/F"]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd
        .output()
        .with_context(|| format!("Failed to execute taskkill for {image_name}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let lower = stderr.to_lowercase();
        // Ignore "not found" because the process already exited
        if !lower.contains("not found") && !stderr.is_empty() {
            return Err(anyhow!("taskkill {image_name}: {stderr}"));
        }
    }
    Ok(())
}

pub fn start_apache(xampp_path: &str) -> Result<()> {
    if is_tcp_port_open(80) && is_any_process_running(&["httpd.exe", "apache2.exe"]) {
        return Ok(());
    }
    let httpd = Path::new(xampp_path)
        .join("apache")
        .join("bin")
        .join("httpd.exe");
    if httpd.is_file() {
        let mut cmd = Command::new(&httpd);
        cmd.current_dir(Path::new(xampp_path).join("apache"))
            .stderr(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null());
        #[cfg(target_os = "windows")]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let mut child = cmd
            .spawn()
            .with_context(|| format!("Failed to start {}", httpd.display()))?;

        std::thread::sleep(std::time::Duration::from_millis(500));
        if let Ok(Some(status)) = child.try_wait() {
            let mut err = String::new();
            if let Some(mut s) = child.stderr.take() {
                use std::io::Read;
                let _ = s.read_to_string(&mut err);
            }
            let detail = err.trim();
            return Err(anyhow!(
                "Apache exited immediately ({status}){}",
                if detail.is_empty() {
                    String::new()
                } else {
                    format!(": {detail}")
                }
            ));
        }
        let _ = wait_until_port_ready(80, 2500);
        return Ok(());
    }
    run_xampp_script(xampp_path, "apache_start.bat")
}

pub fn stop_apache(xampp_path: &str) -> Result<()> {
    let kill_err = kill_process_by_name("httpd.exe").err();
    let _ = kill_process_by_name("apache2.exe");

    if !wait_until_stopped(&["httpd.exe", "apache2.exe"], 80, 3000) {
        if let Some(e) = kill_err {
            return Err(e);
        }
        return Err(anyhow!(
            "Apache is still running on port 80 (try running as Administrator)."
        ));
    }

    let pid_file = Path::new(xampp_path)
        .join("apache")
        .join("logs")
        .join("httpd.pid");
    if pid_file.exists() {
        let _ = std::fs::remove_file(pid_file);
    }
    Ok(())
}

pub fn start_mysql(xampp_path: &str) -> Result<()> {
    if is_tcp_port_open(3306) && is_any_process_running(&["mysqld.exe", "mariadbd.exe"]) {
        return Ok(());
    }
    let root = Path::new(xampp_path);
    let mysqld = root.join("mysql").join("bin").join("mysqld.exe");
    let my_ini = root.join("mysql").join("bin").join("my.ini");
    if mysqld.is_file() {
        let mut cmd = Command::new(&mysqld);
        cmd.current_dir(root)
            .stderr(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null());
        if my_ini.is_file() {
            cmd.arg(format!("--defaults-file={}", my_ini.display()));
        }
        cmd.arg("--standalone");
        #[cfg(target_os = "windows")]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let mut child = cmd
            .spawn()
            .with_context(|| format!("Failed to start {}", mysqld.display()))?;

        std::thread::sleep(std::time::Duration::from_millis(600));
        if let Ok(Some(status)) = child.try_wait() {
            let mut err = String::new();
            if let Some(mut s) = child.stderr.take() {
                use std::io::Read;
                let _ = s.read_to_string(&mut err);
            }
            let detail = err.trim();
            return Err(anyhow!(
                "MySQL exited immediately ({status}){}",
                if detail.is_empty() {
                    String::new()
                } else {
                    format!(": {detail}")
                }
            ));
        }
        let _ = wait_until_port_ready(3306, 3000);
        return Ok(());
    }
    run_xampp_script(xampp_path, "mysql_start.bat")
}

pub fn stop_mysql(xampp_path: &str) -> Result<()> {
    let root = Path::new(xampp_path);
    let mut admin_err: Option<String> = None;

    // 1. Attempt graceful shutdown first so MariaDB flushes InnoDB cleanly
    let mysqladmin = root.join("mysql").join("bin").join("mysqladmin.exe");
    if mysqladmin.is_file() && is_tcp_port_open(3306) {
        let mut cmd = Command::new(&mysqladmin);
        cmd.args(["-u", "root", "shutdown"]);
        #[cfg(target_os = "windows")]
        cmd.creation_flags(CREATE_NO_WINDOW);
        if let Ok(out) = cmd.output() {
            if !out.status.success() {
                let s = String::from_utf8_lossy(&out.stderr).trim().to_string();
                if !s.is_empty() {
                    admin_err = Some(s);
                }
            }
        }
    }

    // 2. Wait briefly for graceful shutdown, then force-kill if still alive
    let mut stopped = wait_until_stopped(&["mysqld.exe", "mariadbd.exe"], 3306, 2000);
    let mut kill_err: Option<anyhow::Error> = None;
    if !stopped {
        if let Err(e) = kill_process_by_name("mysqld.exe") {
            kill_err = Some(e);
        }
        if let Err(e) = kill_process_by_name("mariadbd.exe") {
            if kill_err.is_none() {
                kill_err = Some(e);
            }
        }
        stopped = wait_until_stopped(&["mysqld.exe", "mariadbd.exe"], 3306, 3000);
    }

    if !stopped {
        if let Some(e) = kill_err {
            return Err(e);
        }
        if let Some(ae) = admin_err {
            return Err(anyhow!("MySQL did not stop: {ae}"));
        }
        return Err(anyhow!(
            "MySQL is still running on port 3306 (try running as Administrator)."
        ));
    }

    let data_dir = root.join("mysql").join("data");
    if let Ok(entries) = std::fs::read_dir(data_dir) {
        for entry in entries.flatten() {
            if entry.path().extension().and_then(|e| e.to_str()) == Some("pid") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DbCheckStatus {
    Exists,
    Missing,
    MysqlStopped,
    NoConfig,
    Error(String),
}

pub fn check_database_exists(xampp_path: &str, info: &MysqlConnectionInfo) -> DbCheckStatus {
    if !is_tcp_port_open(info.port) {
        return DbCheckStatus::MysqlStopped;
    }

    let mysql_cli = Path::new(xampp_path)
        .join("mysql")
        .join("bin")
        .join("mysql.exe");
    if !mysql_cli.is_file() {
        return DbCheckStatus::Error("mysql.exe not found in XAMPP".to_string());
    }

    let safe_db = info.database.replace(['\'', '"', ';', '\\'], "");
    let query = format!("SHOW DATABASES LIKE '{}';", safe_db);

    let mut cmd = Command::new(mysql_cli);
    cmd.arg(format!("-h{}", info.host))
        .arg(format!("-P{}", info.port))
        .arg(format!("-u{}", info.user))
        .arg("--batch")
        .arg("--skip-column-names")
        .arg("-e")
        .arg(query);

    if !info.password.is_empty() {
        cmd.arg(format!("-p{}", info.password));
    }

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    match cmd.output() {
        Ok(out) if out.status.success() => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            if stdout.lines().any(|l| l.trim().eq_ignore_ascii_case(&safe_db)) {
                DbCheckStatus::Exists
            } else {
                DbCheckStatus::Missing
            }
        }
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            DbCheckStatus::Error(if err.is_empty() {
                "Query failed".to_string()
            } else {
                err
            })
        }
        Err(e) => DbCheckStatus::Error(e.to_string()),
    }
}

#[allow(dead_code)]
pub fn create_database_if_missing(xampp_path: &str, db_name: &str) -> Result<String> {
    let safe_db: String = db_name
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    if safe_db.is_empty() {
        return Err(anyhow!("Invalid database name."));
    }
    if !is_tcp_port_open(3306) {
        return Err(anyhow!("MySQL is stopped on port 3306. Start MySQL first."));
    }
    let mysql_cli = Path::new(xampp_path)
        .join("mysql")
        .join("bin")
        .join("mysql.exe");
    if !mysql_cli.is_file() {
        return Err(anyhow!("mysql.exe not found in XAMPP ({})", xampp_path));
    }

    let query = format!(
        "CREATE DATABASE IF NOT EXISTS `{safe_db}` CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;"
    );
    let mut cmd = Command::new(mysql_cli);
    cmd.args(["-h127.0.0.1", "-P3306", "-uroot", "-e", &query]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd.output().context("Failed to run mysql.exe")?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(anyhow!("CREATE DATABASE failed: {stderr}"));
    }
    Ok(safe_db)
}
