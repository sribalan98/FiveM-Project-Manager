use crate::core::config::parse_server_cfg_file;
use crate::core::registry::{Framework, Registry, ServerRecord};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// Checks if txAdmin has finished deploying a server inside `<server_root>\txData\`
/// (reading `txData\default\config.json` or discovering a newly created `*.base` folder).
/// Returns `Some(summary_message)` if the `ServerRecord` was updated with real browser-deployed metadata.
pub fn sync_server_from_txdata(server: &mut ServerRecord) -> Option<String> {
    let root = PathBuf::from(&server.path);
    // txData may sit inside `<server_root>\txData` or one level up (`<root>\txData\<name>.base`)
    let txdata_candidates = [
        root.join("txData"),
        root.parent()
            .map(|p| p.to_path_buf())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.eq_ignore_ascii_case("txdata"))
                    .unwrap_or(false)
            })
            .unwrap_or_default(),
    ];

    let txdata_dir = txdata_candidates.iter().find(|p| p.is_dir())?;
    let mut changed = false;
    let mut details = Vec::new();

    // 1. Inspect txData/default/config.json written by txAdmin browser setup
    let cfg_json_path = txdata_dir.join("default").join("config.json");
    let mut discovered_data_path: Option<PathBuf> = None;

    if let Ok(raw) = fs::read_to_string(&cfg_json_path) {
        if let Ok(val) = serde_json::from_str::<Value>(&raw) {
            if let Some(sname) = val
                .pointer("/global/serverName")
                .or_else(|| val.pointer("/general/serverName"))
                .and_then(|v| v.as_str())
                .map(|s| s.trim())
                .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("change-me"))
            {
                if server.name != sname {
                    server.name = sname.to_string();
                    changed = true;
                    details.push(format!("name='{sname}'"));
                }
            }
            if let Some(dp) = val
                .pointer("/server/dataPath")
                .or_else(|| val.pointer("/fxRunner/serverDataPath"))
                .and_then(|v| v.as_str())
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
            {
                let p = PathBuf::from(dp);
                if p.is_dir() {
                    discovered_data_path = Some(p);
                }
            }
        }
    }

    // 2. Fallback: look for a deployed `*.base` folder inside txData
    if discovered_data_path.is_none() {
        if let Ok(entries) = fs::read_dir(txdata_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir()
                    && p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| n.ends_with(".base"))
                        .unwrap_or(false)
                    && is_fivem_server_dir(&p)
                {
                    discovered_data_path = Some(p);
                    break;
                }
            }
        }
    }

    // 3. Sync deployed path, framework, and server port if a real deployed folder exists
    if let Some(data_path) = discovered_data_path {
        let dp_str = data_path.to_string_lossy().to_string();
        if !server.path.eq_ignore_ascii_case(&dp_str) && is_fivem_server_dir(&data_path) {
            server.path = dp_str;
            changed = true;
            details.push("path synced".to_string());
        }
        if !server.framework_override {
            let detected = detect_framework(&data_path);
            if detected != Framework::Standalone && server.framework != detected {
                server.framework = detected;
                changed = true;
                details.push(format!("framework={}", detected.label()));
            }
        }
        if let Some(cfg) = parse_server_cfg_file(&data_path) {
            if let Some(port) = cfg.tcp_port {
                if server.server_port != port {
                    server.server_port = port;
                    changed = true;
                    details.push(format!("port={port}"));
                }
            }
        }
    }

    if changed {
        Some(format!(
            "Synced '{}' from txAdmin ({})",
            server.name,
            details.join(", ")
        ))
    } else {
        None
    }
}

#[derive(Debug, Clone)]
pub struct ScannedServer {
    pub name: String,
    pub path: String,
    pub framework: Framework,
    pub server_port: u16,
    pub already_registered: bool,
}

pub fn is_fivem_server_dir(dir: &Path) -> bool {
    dir.join("server.cfg").is_file() || dir.join("resources").is_dir()
}

pub fn detect_framework(server_root: &Path) -> Framework {
    // 1. Check server.cfg ensured resources
    if let Some(cfg) = parse_server_cfg_file(server_root) {
        let joined: Vec<String> = cfg
            .ensured_resources
            .iter()
            .map(|r| r.to_lowercase())
            .collect();
        if let Some(fw) = match_framework_names(&joined) {
            return fw;
        }
    }

    // 2. Walk resources directory (shallow up to 3 levels to stay fast)
    let resources_dir = server_root.join("resources");
    if resources_dir.is_dir() {
        let mut names = Vec::new();
        collect_dir_names(&resources_dir, 0, 3, &mut names);
        if let Some(fw) = match_framework_names(&names) {
            return fw;
        }
    }

    Framework::Standalone
}

fn match_framework_names(names: &[String]) -> Option<Framework> {
    if names.iter().any(|n| n == "qbx_core" || n == "qbx-core") {
        Some(Framework::Qbox)
    } else if names.iter().any(|n| n == "qb-core" || n == "qb_core") {
        Some(Framework::QBCore)
    } else if names
        .iter()
        .any(|n| n == "es_extended" || n == "esx_core" || n == "esx")
    {
        Some(Framework::ESX)
    } else if names.iter().any(|n| n == "ox_core" || n == "ox-core") {
        Some(Framework::OxCore)
    } else {
        None
    }
}

fn collect_dir_names(dir: &Path, depth: usize, max_depth: usize, out: &mut Vec<String>) {
    if depth > max_depth {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                out.push(name.to_lowercase());
                // Recurse into [category] bracket folders or shallow resource groups
                if name.starts_with('[') || depth < 2 {
                    collect_dir_names(&path, depth + 1, max_depth, out);
                }
            }
        }
    }
}

pub fn scan_directory(root: &Path, registry: &Registry) -> Vec<ScannedServer> {
    let mut found = Vec::new();
    if !root.is_dir() {
        return found;
    }

    if is_fivem_server_dir(root) {
        found.push(build_scanned_entry(root, registry));
        return found;
    }

    let mut queue: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = queue.pop() {
        if depth > 2 {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_lowercase();
            if matches!(
                name.as_str(),
                "node_modules" | ".git" | "cache" | "resources" | "txdata" | "server-bin"
            ) {
                continue;
            }
            if is_fivem_server_dir(&path) {
                found.push(build_scanned_entry(&path, registry));
            } else {
                queue.push((path, depth + 1));
            }
        }
    }

    found.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    found
}

fn build_scanned_entry(path: &Path, registry: &Registry) -> ScannedServer {
    let path_str = path.to_string_lossy().to_string();
    let folder_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("FiveM Server")
        .to_string();
    let cfg = parse_server_cfg_file(path);
    let server_port = cfg
        .as_ref()
        .and_then(|c| c.tcp_port)
        .unwrap_or(registry.settings.default_server_port);
    let framework = detect_framework(path);
    let already_registered = registry.has_path(&path_str);

    ScannedServer {
        name: folder_name,
        path: path_str,
        framework,
        server_port,
        already_registered,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::registry::ServerRecord;
    use tempfile::tempdir;

    #[test]
    fn detects_all_frameworks() {
        let dir = tempdir().unwrap();

        let qb = dir.path().join("qb");
        fs::create_dir_all(qb.join("resources/[qb]/qb-core")).unwrap();
        assert_eq!(detect_framework(&qb), Framework::QBCore);

        let qbx = dir.path().join("qbx");
        fs::create_dir_all(qbx.join("resources/qbx_core")).unwrap();
        assert_eq!(detect_framework(&qbx), Framework::Qbox);

        let esx = dir.path().join("esx");
        fs::create_dir_all(&esx).unwrap();
        fs::write(esx.join("server.cfg"), "ensure es_extended\n").unwrap();
        assert_eq!(detect_framework(&esx), Framework::ESX);

        let ox = dir.path().join("ox");
        fs::create_dir_all(ox.join("resources/ox_core")).unwrap();
        assert_eq!(detect_framework(&ox), Framework::OxCore);

        let standalone = dir.path().join("standalone");
        fs::create_dir_all(standalone.join("resources/my_script")).unwrap();
        assert_eq!(detect_framework(&standalone), Framework::Standalone);
    }

    #[test]
    fn scans_parent_dir_and_flags_duplicates() {
        let dir = tempdir().unwrap();
        let s1 = dir.path().join("srv-one");
        let s2 = dir.path().join("srv-two");
        fs::create_dir_all(s1.join("resources/qb-core")).unwrap();
        fs::create_dir_all(&s2).unwrap();
        fs::write(s2.join("server.cfg"), "endpoint_add_tcp \"0.0.0.0:30122\"\n").unwrap();

        let mut reg = Registry::default();
        reg.add_server(ServerRecord::new(
            "One",
            s1.to_string_lossy().to_string(),
            Framework::QBCore,
            30120,
            40120,
            None,
        ))
        .unwrap();

        let scanned = scan_directory(dir.path(), &reg);
        assert_eq!(scanned.len(), 2);
        let one = scanned.iter().find(|s| s.name == "srv-one").unwrap();
        let two = scanned.iter().find(|s| s.name == "srv-two").unwrap();
        assert!(one.already_registered);
        assert!(!two.already_registered);
        assert_eq!(two.server_port, 30122);
    }

    #[test]
    fn syncs_server_metadata_from_txadmin_config() {
        let dir = tempdir().unwrap();
        let srv_root = dir.path().join("my-new-server");
        let tx_default = srv_root.join("txData/default");
        let deployed = srv_root.join("txData/QBCore_1234.base");
        fs::create_dir_all(&tx_default).unwrap();
        fs::create_dir_all(deployed.join("resources/[qb]/qb-core")).unwrap();
        fs::write(
            deployed.join("server.cfg"),
            "endpoint_add_tcp \"0.0.0.0:30130\"\nensure qb-core\n",
        )
        .unwrap();
        fs::write(
            tx_default.join("config.json"),
            format!(
                r#"{{"global":{{"serverName":"Sriyo RP Dev"}},"server":{{"dataPath":"{}"}}}}"#,
                deployed.to_string_lossy().replace('\\', "\\\\")
            ),
        )
        .unwrap();

        let mut rec = ServerRecord::new(
            "Initial Name",
            srv_root.to_string_lossy().to_string(),
            Framework::Standalone,
            30120,
            40120,
            Some("38435".to_string()),
        );
        let msg = sync_server_from_txdata(&mut rec);
        assert!(msg.is_some());
        assert_eq!(rec.name, "Sriyo RP Dev");
        assert_eq!(rec.framework, Framework::QBCore);
        assert_eq!(rec.server_port, 30130);
        assert!(rec.path.ends_with("QBCore_1234.base"));
    }
}
