use anyhow::{Context, Result};
use std::net::{SocketAddr, TcpStream};
use std::process::Command;
use std::time::{Duration, Instant};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Deep-releases lingering `FXServer.exe` processes and any process holding `port`.
/// Equivalent to `D:\FivemESX\fix_port_40120.bat`, running natively without a popup window.
pub fn fix_port(port: u16) -> Result<String> {
    let ps_script = format!(
        r#"
$count = 0
Get-CimInstance Win32_Process -Filter "Name = 'FXServer.exe'" -ErrorAction SilentlyContinue | ForEach-Object {{
    Invoke-CimMethod -InputObject $_ -MethodName Terminate | Out-Null
    $count++
}}
Get-NetTCPConnection -LocalPort {port} -ErrorAction SilentlyContinue |
    Select-Object -ExpandProperty OwningProcess -Unique |
    ForEach-Object {{
        if ($_ -gt 0) {{
            Stop-Process -Id $_ -Force -ErrorAction SilentlyContinue
            $count++
        }}
    }}
Write-Output $count
"#
    );

    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-Command", &ps_script]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().context("Failed to run port cleanup")?;

    // Fallback taskkill sweep for any remaining FXServer.exe
    let mut kill = Command::new("taskkill");
    kill.args(["/F", "/IM", "FXServer.exe"]);
    #[cfg(target_os = "windows")]
    kill.creation_flags(CREATE_NO_WINDOW);
    let _ = kill.output();

    let count = String::from_utf8_lossy(&out.stdout)
        .trim()
        .lines()
        .last()
        .and_then(|l| l.parse::<u32>().ok())
        .unwrap_or(0);

    Ok(format!(
        "Port {port} cleared ({count} process(es) terminated)."
    ))
}

pub fn is_wmic_installed() -> bool {
    let mut cmd = Command::new("where");
    cmd.arg("wmic");
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.output().map(|o| o.status.success()).unwrap_or(false)
}

/// Launches an elevated DISM installer for the official Microsoft WMIC optional capability.
pub fn launch_install_wmic() -> Result<()> {
    let mut cmd = Command::new("powershell");
    cmd.args([
        "-NoProfile",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        "Start-Process cmd -Verb RunAs -ArgumentList '/k \"title Microsoft WMIC Installer && DISM /Online /Add-Capability /CapabilityName:WMIC~~~~ && echo. && where wmic && echo. && pause\"'",
    ]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.spawn().context("Failed to request Administrator prompt for WMIC install")?;
    Ok(())
}

pub fn is_tcp_port_open(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(120)).is_ok()
}

pub fn wait_for_port_release(port: u16, timeout: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if !is_tcp_port_open(port) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    !is_tcp_port_open(port)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortConflict {
    pub port: u16,
    pub label: String,
    pub occupied_by_server_id: Option<String>,
}

pub fn detect_conflicts(
    target_id: &str,
    server_port: u16,
    txadmin_port: u16,
    use_txadmin: bool,
    running_servers: &[(String, String, u16, u16, bool)], // (id, name, server_port, txadmin_port, use_txadmin)
) -> Vec<PortConflict> {
    let mut conflicts = Vec::new();

    for (id, name, sp, tp, tx) in running_servers {
        if id == target_id {
            continue;
        }
        if *sp == server_port {
            conflicts.push(PortConflict {
                port: server_port,
                label: format!("Server port {} used by {}", server_port, name),
                occupied_by_server_id: Some(id.clone()),
            });
        }
        if use_txadmin && *tx && *tp == txadmin_port {
            conflicts.push(PortConflict {
                port: txadmin_port,
                label: format!("txAdmin port {} used by {}", txadmin_port, name),
                occupied_by_server_id: Some(id.clone()),
            });
        }
    }

    if conflicts.is_empty() && is_tcp_port_open(server_port) {
        conflicts.push(PortConflict {
            port: server_port,
            label: format!("Port {} is already in use by an external process", server_port),
            occupied_by_server_id: None,
        });
    }

    conflicts
}
