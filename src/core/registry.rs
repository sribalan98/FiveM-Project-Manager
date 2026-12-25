use anyhow::{anyhow, Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const CURRENT_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Framework {
    QBCore,
    Qbox,
    ESX,
    #[serde(rename = "ox_core")]
    OxCore,
    #[default]
    Standalone,
}

impl Framework {
    pub fn label(&self) -> &'static str {
        match self {
            Framework::QBCore => "QBCore",
            Framework::Qbox => "Qbox",
            Framework::ESX => "ESX",
            Framework::OxCore => "ox_core",
            Framework::Standalone => "Standalone",
        }
    }

    pub fn all() -> &'static [Framework] {
        &[
            Framework::QBCore,
            Framework::Qbox,
            Framework::ESX,
            Framework::OxCore,
            Framework::Standalone,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ArtifactMode {
    #[default]
    Shared,
    Isolated,
}

impl ArtifactMode {
    pub fn label(&self) -> &'static str {
        match self {
            ArtifactMode::Shared => "Shared Cache",
            ArtifactMode::Isolated => "Isolated Copy",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub xampp_path: String,
    pub artifact_cache_dir: String,
    pub default_scan_roots: Vec<String>,
    pub default_txadmin_port: u16,
    pub default_server_port: u16,
    /// Only key labels are stored here; actual `cfxk_...` values live in Windows Credential Manager.
    #[serde(default)]
    pub saved_key_labels: Vec<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        let artifact_cache_dir = if let Some(data_dir) = portable_data_dir() {
            data_dir.join("artifacts").to_string_lossy().to_string()
        } else {
            let local_app = std::env::var("LOCALAPPDATA")
                .unwrap_or_else(|_| "C:\\Users\\Default\\AppData\\Local".to_string());
            PathBuf::from(local_app)
                .join("FiveM-Project-Manager")
                .join("artifacts")
                .to_string_lossy()
                .to_string()
        };

        Self {
            xampp_path: "C:\\xampp".to_string(),
            artifact_cache_dir,
            default_scan_roots: vec!["F:\\Gaming-FiveM".to_string()],
            default_txadmin_port: 40120,
            default_server_port: 30120,
            saved_key_labels: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServerRecord {
    pub id: String,
    pub name: String,
    pub path: String,
    pub framework: Framework,
    #[serde(default)]
    pub framework_override: bool,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub pinned_build: Option<String>,
    #[serde(default)]
    pub previous_build: Option<String>,
    #[serde(default)]
    pub artifact_mode: ArtifactMode,
    pub server_port: u16,
    pub txadmin_port: u16,
    #[serde(default = "default_true")]
    pub use_txadmin: bool,
    #[serde(default)]
    pub last_started_at: Option<DateTime<Utc>>,
}

fn default_true() -> bool {
    true
}

impl ServerRecord {
    pub fn new(
        name: impl Into<String>,
        path: impl Into<String>,
        framework: Framework,
        server_port: u16,
        txadmin_port: u16,
        pinned_build: Option<String>,
    ) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            path: path.into(),
            framework,
            framework_override: false,
            tags: Vec::new(),
            notes: String::new(),
            pinned_build,
            previous_build: None,
            artifact_mode: ArtifactMode::Shared,
            server_port,
            txadmin_port,
            use_txadmin: true,
            last_started_at: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Registry {
    pub schema_version: u32,
    pub settings: AppSettings,
    pub servers: Vec<ServerRecord>,
}

impl Default for Registry {
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            settings: AppSettings::default(),
            servers: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct LoadOutcome {
    pub registry: Registry,
    pub recovered_from_backup: bool,
}

pub const PORTABLE_MARKER_DLL: &str = "FiveM-Project-Manager.dll";

/// Returns the executable's directory when `FiveM-Project-Manager.dll` sits beside it.
pub fn portable_root() -> Option<PathBuf> {
    let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    if exe_dir.join(PORTABLE_MARKER_DLL).is_file() {
        Some(exe_dir)
    } else {
        None
    }
}

/// Returns `<exe_dir>\data` in portable mode, or `None` for standard AppData mode.
pub fn portable_data_dir() -> Option<PathBuf> {
    portable_root().map(|root| root.join("data"))
}

pub fn default_registry_path() -> PathBuf {
    if let Some(data_dir) = portable_data_dir() {
        return data_dir.join("registry.json");
    }
    let app_data = std::env::var("APPDATA")
        .unwrap_or_else(|_| "C:\\Users\\Default\\AppData\\Roaming".to_string());
    PathBuf::from(app_data)
        .join("FiveM-Project-Manager")
        .join("registry.json")
}

pub fn backup_path_for(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|s| s.to_os_string())
        .unwrap_or_default();
    name.push(".bak");
    path.with_file_name(name)
}

pub fn temp_path_for(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|s| s.to_os_string())
        .unwrap_or_default();
    name.push(".tmp");
    path.with_file_name(name)
}

pub fn normalize_path(path: &str) -> String {
    path.trim()
        .trim_end_matches(['\\', '/'])
        .replace('/', "\\")
        .to_lowercase()
}

pub fn load_registry_at(path: &Path) -> Result<LoadOutcome> {
    if !path.exists() {
        let reg = Registry::default();
        save_registry_at(path, &reg)?;
        return Ok(LoadOutcome {
            registry: reg,
            recovered_from_backup: false,
        });
    }

    let raw = fs::read_to_string(path)
        .with_context(|| format!("Failed to read registry file at {}", path.display()))?;

    match serde_json::from_str::<Registry>(&raw) {
        Ok(reg) => Ok(LoadOutcome {
            registry: reg,
            recovered_from_backup: false,
        }),
        Err(primary_err) => {
            let bak = backup_path_for(path);
            if bak.exists() {
                let bak_raw = fs::read_to_string(&bak).with_context(|| {
                    format!(
                        "Primary registry corrupt ({primary_err}) and failed reading backup {}",
                        bak.display()
                    )
                })?;
                let recovered = serde_json::from_str::<Registry>(&bak_raw).with_context(|| {
                    format!(
                        "Primary registry corrupt ({primary_err}) and backup {} is also invalid",
                        bak.display()
                    )
                })?;
                save_registry_at(path, &recovered)?;
                Ok(LoadOutcome {
                    registry: recovered,
                    recovered_from_backup: true,
                })
            } else {
                Err(anyhow!(
                    "Registry at {} is corrupted and no backup exists: {}",
                    path.display(),
                    primary_err
                ))
            }
        }
    }
}

pub fn save_registry_at(path: &Path, registry: &Registry) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create directory {}", parent.display()))?;
    }

    let json = serde_json::to_string_pretty(registry).context("Failed to serialize registry")?;
    let tmp = temp_path_for(path);
    let bak = backup_path_for(path);

    {
        use std::io::Write;
        let mut f = fs::File::create(&tmp)
            .with_context(|| format!("Failed to create temp file {}", tmp.display()))?;
        f.write_all(json.as_bytes())?;
        f.sync_all()?;
    }

    // Only back up primary if it currently parses cleanly
    if path.exists() {
        if let Ok(existing) = fs::read_to_string(path) {
            if serde_json::from_str::<Registry>(&existing).is_ok() {
                let _ = fs::copy(path, &bak);
            }
        }
    }

    fs::rename(&tmp, path).with_context(|| {
        format!(
            "Failed to atomically replace {} with {}",
            path.display(),
            tmp.display()
        )
    })?;

    Ok(())
}

impl Registry {
    pub fn has_path(&self, candidate: &str) -> bool {
        let target = normalize_path(candidate);
        self.servers.iter().any(|s| normalize_path(&s.path) == target)
    }

    pub fn add_server(&mut self, server: ServerRecord) -> Result<()> {
        if self.has_path(&server.path) {
            return Err(anyhow!(
                "A server with path '{}' is already registered.",
                server.path
            ));
        }
        self.servers.push(server);
        Ok(())
    }

    pub fn remove_server(&mut self, id: &str) -> bool {
        let before = self.servers.len();
        self.servers.retain(|s| s.id != id);
        self.servers.len() < before
    }

    pub fn get_server(&self, id: &str) -> Option<&ServerRecord> {
        self.servers.iter().find(|s| s.id == id)
    }

    pub fn get_server_mut(&mut self, id: &str) -> Option<&mut ServerRecord> {
        self.servers.iter_mut().find(|s| s.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn first_launch_creates_default_registry() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("registry.json");
        let outcome = load_registry_at(&path).unwrap();
        assert!(!outcome.recovered_from_backup);
        assert!(path.exists());
        assert_eq!(outcome.registry.schema_version, CURRENT_SCHEMA_VERSION);
        assert!(outcome.registry.servers.is_empty());
    }

    #[test]
    fn duplicate_path_is_rejected_case_insensitively() {
        let mut reg = Registry::default();
        let s1 = ServerRecord::new(
            "Main RP",
            "F:\\Gaming-FiveM\\Servers\\qb-dev",
            Framework::QBCore,
            30120,
            40120,
            Some("10241".to_string()),
        );
        let s2 = ServerRecord::new(
            "Duplicate",
            "f:/gaming-fivem/servers/qb-dev/",
            Framework::QBCore,
            30121,
            40121,
            None,
        );
        reg.add_server(s1).unwrap();
        assert!(reg.add_server(s2).is_err());
        assert_eq!(reg.servers.len(), 1);
    }

    #[test]
    fn save_reload_and_backup_recovery() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("registry.json");
        let mut reg = Registry::default();
        reg.add_server(ServerRecord::new(
            "ESX Test",
            "F:\\Servers\\esx",
            Framework::ESX,
            30120,
            40120,
            Some("9981".to_string()),
        ))
        .unwrap();
        save_registry_at(&path, &reg).unwrap();

        // Save second time so .bak gets written with valid previous state
        reg.servers[0].notes = "updated".to_string();
        save_registry_at(&path, &reg).unwrap();
        assert!(backup_path_for(&path).exists());

        // Corrupt primary registry
        fs::write(&path, "{ invalid json !!!").unwrap();

        let recovered = load_registry_at(&path).unwrap();
        assert!(recovered.recovered_from_backup);
        assert_eq!(recovered.registry.servers.len(), 1);
        assert_eq!(recovered.registry.servers[0].name, "ESX Test");
    }
}
