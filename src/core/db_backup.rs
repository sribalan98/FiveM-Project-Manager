use crate::core::config::MysqlConnectionInfo;
use crate::core::ports::is_tcp_port_open;
use anyhow::{anyhow, Context, Result};
use chrono::{DateTime, Utc};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DbBackupEntry {
    pub filename: String,
    pub database: String,
    pub trigger: String,
    pub size_bytes: u64,
    pub created_at: DateTime<Utc>,
}

pub fn backups_dir(server_root: &Path) -> PathBuf {
    server_root.join("db-backups")
}

fn manifest_path(server_root: &Path) -> PathBuf {
    backups_dir(server_root).join("backups.json")
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

pub fn list_backups(server_root: &Path) -> Vec<DbBackupEntry> {
    let mp = manifest_path(server_root);
    let mut entries: Vec<DbBackupEntry> = fs::read_to_string(&mp)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    let dir = backups_dir(server_root);
    entries.retain(|e| dir.join(&e.filename).is_file());
    entries.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    entries
}

fn save_manifest(server_root: &Path, entries: &[DbBackupEntry]) -> Result<()> {
    let dir = backups_dir(server_root);
    fs::create_dir_all(&dir)?;
    let json = serde_json::to_string_pretty(entries)?;
    fs::write(manifest_path(server_root), json)?;
    Ok(())
}

pub fn create_backup(
    server_root: &Path,
    xampp_path: &str,
    info: &MysqlConnectionInfo,
    trigger: &str,
) -> Result<DbBackupEntry> {
    if !is_tcp_port_open(info.port) {
        return Err(anyhow!(
            "MySQL is not reachable on port {}. Start MySQL first.",
            info.port
        ));
    }

    let mysqldump = Path::new(xampp_path)
        .join("mysql")
        .join("bin")
        .join("mysqldump.exe");
    if !mysqldump.is_file() {
        return Err(anyhow!(
            "mysqldump.exe not found at '{}'. Check XAMPP path in Settings.",
            mysqldump.display()
        ));
    }

    let dir = backups_dir(server_root);
    fs::create_dir_all(&dir)?;

    let ts = Utc::now().format("%Y-%m-%d_%H-%M-%S").to_string();
    let safe_db: String = info
        .database
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let filename = format!("{safe_db}_{ts}_{trigger}.sql.gz");
    let target_path = dir.join(&filename);

    let mut cmd = Command::new(&mysqldump);
    cmd.arg(format!("-h{}", info.host))
        .arg(format!("-P{}", info.port))
        .arg(format!("-u{}", info.user))
        .arg("--single-transaction")
        .arg("--routines")
        .arg("--triggers")
        .arg("--events")
        .arg(&info.database)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if !info.password.is_empty() {
        cmd.env("MYSQL_PWD", &info.password);
    }

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd
        .output()
        .with_context(|| format!("Failed to execute {}", mysqldump.display()))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(anyhow!("mysqldump failed: {stderr}"));
    }

    if output.stdout.is_empty() {
        return Err(anyhow!("mysqldump produced an empty backup."));
    }

    let file = File::create(&target_path)?;
    let mut encoder = GzEncoder::new(file, Compression::default());
    encoder.write_all(&output.stdout)?;
    encoder.finish()?;

    let size_bytes = fs::metadata(&target_path)?.len();
    let entry = DbBackupEntry {
        filename,
        database: info.database.clone(),
        trigger: trigger.to_string(),
        size_bytes,
        created_at: Utc::now(),
    };

    let mut entries = list_backups(server_root);
    entries.insert(0, entry.clone());
    save_manifest(server_root, &entries)?;

    Ok(entry)
}

pub fn restore_backup(
    server_root: &Path,
    xampp_path: &str,
    info: &MysqlConnectionInfo,
    filename: &str,
    is_server_running: bool,
) -> Result<()> {
    if is_server_running {
        return Err(anyhow!("Stop the server before restoring a database backup."));
    }
    if !is_tcp_port_open(info.port) {
        return Err(anyhow!("MySQL is stopped. Start MySQL before restoring."));
    }

    let backup_file = backups_dir(server_root).join(filename);
    if !backup_file.is_file() {
        return Err(anyhow!("Backup file not found: {}", backup_file.display()));
    }

    // Take an automatic safety snapshot before overwriting the DB
    let _ = create_backup(server_root, xampp_path, info, "pre-restore");

    let mysql_cli = Path::new(xampp_path)
        .join("mysql")
        .join("bin")
        .join("mysql.exe");
    if !mysql_cli.is_file() {
        return Err(anyhow!(
            "mysql.exe not found at '{}'.",
            mysql_cli.display()
        ));
    }

    let mut sql_bytes = Vec::new();
    let f = File::open(&backup_file)?;
    let mut decoder = GzDecoder::new(f);
    decoder.read_to_end(&mut sql_bytes)?;

    let mut cmd = Command::new(&mysql_cli);
    cmd.arg(format!("-h{}", info.host))
        .arg(format!("-P{}", info.port))
        .arg(format!("-u{}", info.user))
        .arg(&info.database)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped());

    if !info.password.is_empty() {
        cmd.env("MYSQL_PWD", &info.password);
    }

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd.spawn().context("Failed to spawn mysql.exe")?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(&sql_bytes)?;
    }
    let out = child.wait_with_output()?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(anyhow!("Restore failed: {stderr}"));
    }

    Ok(())
}

pub fn delete_backup(server_root: &Path, filename: &str) -> Result<()> {
    let path = backups_dir(server_root).join(filename);
    if path.exists() {
        fs::remove_file(path)?;
    }
    let mut entries = list_backups(server_root);
    entries.retain(|e| e.filename != filename);
    save_manifest(server_root, &entries)?;
    Ok(())
}
