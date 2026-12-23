use regex::Regex;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct MysqlConnectionInfo {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: String,
    pub database: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ParsedServerConfig {
    pub tcp_port: Option<u16>,
    pub udp_port: Option<u16>,
    pub hostname: Option<String>,
    pub license_key_set: bool,
    pub mysql: Option<MysqlConnectionInfo>,
    pub ensured_resources: Vec<String>,
}

pub fn parse_server_cfg_file(server_root: &Path) -> Option<ParsedServerConfig> {
    let cfg_path = server_root.join("server.cfg");
    let content = fs::read_to_string(cfg_path).ok()?;
    Some(parse_server_cfg(&content))
}

pub fn parse_server_cfg(content: &str) -> ParsedServerConfig {
    let mut cfg = ParsedServerConfig::default();

    let tcp_re = Regex::new(r#"(?i)endpoint_add_tcp\s+"?[^":\s]+:(\d+)"?"#).unwrap();
    let udp_re = Regex::new(r#"(?i)endpoint_add_udp\s+"?[^":\s]+:(\d+)"?"#).unwrap();
    let host_re = Regex::new(r#"(?i)sv_hostname\s+"([^"]+)""#).unwrap();
    let license_re = Regex::new(r#"(?i)sv_licenseKey\s+"?([^"\s]+)"?"#).unwrap();
    let mysql_re = Regex::new(r#"(?i)(?:set|sets)?\s*mysql_connection_string\s+"([^"]+)""#).unwrap();
    let ensure_re = Regex::new(r#"(?i)^(?:ensure|start)\s+([^\s#]+)"#).unwrap();

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }

        if cfg.tcp_port.is_none() {
            if let Some(cap) = tcp_re.captures(line) {
                cfg.tcp_port = cap.get(1).and_then(|m| m.as_str().parse().ok());
            }
        }
        if cfg.udp_port.is_none() {
            if let Some(cap) = udp_re.captures(line) {
                cfg.udp_port = cap.get(1).and_then(|m| m.as_str().parse().ok());
            }
        }
        if cfg.hostname.is_none() {
            if let Some(cap) = host_re.captures(line) {
                cfg.hostname = Some(cap[1].to_string());
            }
        }
        if let Some(cap) = license_re.captures(line) {
            let val = cap[1].trim();
            if !val.is_empty() && !val.contains("changeme") && !val.contains("YOUR_KEY") {
                cfg.license_key_set = true;
            }
        }
        if cfg.mysql.is_none() {
            if let Some(cap) = mysql_re.captures(line) {
                cfg.mysql = parse_mysql_connection_string(&cap[1]);
            }
        }
        if let Some(cap) = ensure_re.captures(line) {
            cfg.ensured_resources.push(cap[1].to_string());
        }
    }

    cfg
}

/// Parses both URI format (`mysql://user:pass@localhost:3306/dbname?charset=utf8mb4`)
/// and semicolon format (`server=localhost;database=qbcore;userid=root;password=`).
pub fn parse_mysql_connection_string(raw: &str) -> Option<MysqlConnectionInfo> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }

    if s.to_lowercase().starts_with("mysql://") {
        let without_scheme = &s[8..];
        let (auth_and_host, path_and_query) = without_scheme
            .split_once('/')
            .unwrap_or((without_scheme, ""));
        let database = path_and_query
            .split('?')
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        if database.is_empty() {
            return None;
        }

        let (creds, host_port) = auth_and_host
            .rsplit_once('@')
            .unwrap_or(("root", auth_and_host));
        let (user, password) = creds.split_once(':').unwrap_or((creds, ""));
        let (host, port) = if let Some((h, p)) = host_port.rsplit_once(':') {
            (h.to_string(), p.parse().unwrap_or(3306))
        } else {
            (host_port.to_string(), 3306)
        };

        return Some(MysqlConnectionInfo {
            host: if host.is_empty() {
                "127.0.0.1".to_string()
            } else {
                host
            },
            port,
            user: user.to_string(),
            password: password.to_string(),
            database,
        });
    }

    // Semicolon-delimited format
    let mut info = MysqlConnectionInfo {
        host: "127.0.0.1".to_string(),
        port: 3306,
        user: "root".to_string(),
        password: String::new(),
        database: String::new(),
    };

    for part in s.split(';') {
        let part = part.trim();
        if let Some((k, v)) = part.split_once('=') {
            let key = k.trim().to_lowercase();
            let val = v.trim();
            match key.as_str() {
                "server" | "host" | "data source" => {
                    if !val.is_empty() {
                        info.host = val.to_string();
                    }
                }
                "port" => {
                    if let Ok(p) = val.parse() {
                        info.port = p;
                    }
                }
                "database" | "initial catalog" => info.database = val.to_string(),
                "userid" | "user id" | "uid" | "user" => info.user = val.to_string(),
                "password" | "pwd" => info.password = val.to_string(),
                _ => {}
            }
        }
    }

    if info.database.is_empty() {
        None
    } else {
        Some(info)
    }
}

#[allow(dead_code)]
pub fn generate_default_server_cfg(
    name: &str,
    framework_ensure: Option<&str>,
    server_port: u16,
    db_name: Option<&str>,
    license_key: Option<&str>,
) -> String {
    let db_line = match db_name.filter(|d| !d.trim().is_empty()) {
        Some(db) => format!(
            "set mysql_connection_string \"mysql://root@localhost/{}?charset=utf8mb4\"\n",
            db.trim()
        ),
        None => String::new(),
    };
    let fw_line = match framework_ensure {
        Some(fw) => format!("ensure {}\n", fw),
        None => String::new(),
    };
    let key = license_key
        .map(|k| k.trim())
        .filter(|k| !k.is_empty())
        .unwrap_or("changeme");

    format!(
        r#"# Generated by FiveM Project Manager
endpoint_add_tcp "0.0.0.0:{server_port}"
endpoint_add_udp "0.0.0.0:{server_port}"

sv_hostname "{name}"
sets sv_projectName "{name}"
sets sv_projectDesc "Local development server"
sv_maxclients 48

# Replace with your key from https://keymaster.fivem.net
set sv_licenseKey "{key}"

{db_line}
ensure mapmanager
ensure chat
ensure spawnmanager
ensure sessionmanager
ensure basic-gamemode
ensure hardcap
{fw_line}"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mysql_uri_format() {
        let info = parse_mysql_connection_string(
            "mysql://root:secret@127.0.0.1:3307/qbcore_dev?charset=utf8mb4",
        )
        .unwrap();
        assert_eq!(info.user, "root");
        assert_eq!(info.password, "secret");
        assert_eq!(info.host, "127.0.0.1");
        assert_eq!(info.port, 3307);
        assert_eq!(info.database, "qbcore_dev");
    }

    #[test]
    fn parses_mysql_semicolon_format() {
        let info = parse_mysql_connection_string(
            "server=localhost;database=esx_legacy;userid=root;password=;",
        )
        .unwrap();
        assert_eq!(info.host, "localhost");
        assert_eq!(info.port, 3306);
        assert_eq!(info.user, "root");
        assert_eq!(info.password, "");
        assert_eq!(info.database, "esx_legacy");
    }

    #[test]
    fn parses_endpoints_and_ensures() {
        let cfg = r#"
# comment
endpoint_add_tcp "0.0.0.0:30125"
endpoint_add_udp "0.0.0.0:30125"
sv_hostname "My Dev RP"
set mysql_connection_string "mysql://root@localhost/qbox_dev"
ensure qbx_core
start ox_inventory
"#;
        let parsed = parse_server_cfg(cfg);
        assert_eq!(parsed.tcp_port, Some(30125));
        assert_eq!(parsed.udp_port, Some(30125));
        assert_eq!(parsed.hostname.as_deref(), Some("My Dev RP"));
        assert!(!parsed.license_key_set);
        assert_eq!(parsed.mysql.unwrap().database, "qbox_dev");
        assert_eq!(parsed.ensured_resources, vec!["qbx_core", "ox_inventory"]);
    }
}
