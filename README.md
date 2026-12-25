# FiveM Project Manager

Pure Rust desktop control center for managing local **FiveM** servers, **FXServer** artifacts, **XAMPP** services, and an embedded **txAdmin** web view. Built with **Dioxus 0.7 Desktop** and **Tailwind v4**.

## Features

- **Server Registry**: Register, scan, auto-detect framework (`QBCore`, `Qbox`, `ESX`, `ox_core`, `Standalone`), tag, edit, and remove server profiles stored atomically in `%APPDATA%\FiveM-Project-Manager\registry.json` (with `.bak` recovery).
- **Server Lifecycle & One-Click Switching**: Create new server folders, start/stop/restart `FXServer.exe`, switch active servers safely (stop -> wait port release -> start), detect port conflicts, and filter live stdout/stderr logs (`SCRIPT ERROR`, SQL errors, missing resources).
- **Quick Developer Actions**: Clear cache (blocked while running), open `resources/`, and open `server.cfg`.
- **FXServer Artifact Manager**: Fetch Windows FXServer builds from Cfx.re, cache them centrally in `%LOCALAPPDATA%\FiveM-Project-Manager\artifacts\build-<id>\`, pin/upgrade/downgrade/rollback (`previous_build`), or run in **Isolated Copy** mode (`<server_root>\server-bin\`).
- **XAMPP Health Monitor**: Auto-detect `C:\xampp` (configurable), monitor Apache (`:80`/`:443`) and MySQL (`:3306`), start/stop services, and verify each server's database from `mysql_connection_string`.
- **Embedded txAdmin**: Host `http://127.0.0.1:<txadmin_port>` directly inside the desktop WebView2 window with reload, status, and external browser fallback.

## Requirements

- Windows 10/11 (WebView2 runtime)
- Rust toolchain (`cargo`) & Dioxus CLI (`dx`)
- Optional: XAMPP (`C:\xampp`) for Apache/MySQL monitoring

## Build & Run

```powershell
# Run tests
cargo test

# Development (Windows gnullvm toolchain)
.\run.ps1
# or: dx serve --platform desktop

# Release build
$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-gnullvm"
cargo build --release
```

## Portable Mode

Place `FiveM-Project-Manager.dll` beside `FiveM-Project-Manager.exe` and `WebView2Loader.dll` (included in the [v0.1.1 Portable Release](https://github.com/sribalan98/FiveM-Project-Manager/releases/tag/v0.1.1)) to keep all app data self-contained inside the executable's folder:

- Registry & settings: `.\data\registry.json` (with `.bak` recovery)
- FXServer artifact cache: `.\data\artifacts\`
- WebView2 cache/session data: `.\data\webview2\`

## Data Locations (Standard Mode)

When `FiveM-Project-Manager.dll` is not present beside the executable, standard Windows AppData folders are used:

- Registry: `%APPDATA%\FiveM-Project-Manager\registry.json`
- Artifact cache: `%LOCALAPPDATA%\FiveM-Project-Manager\artifacts\`
- Per-server DB backups: `<server_root>\db-backups\`
