# Design

## Context

This is a greenfield Rust desktop application at `F:\Development\Active-Projects\FiveM-Project-Manager`. See `proposal.md` for motivation and scope. Verified machine environment:
- `rustc 1.98.0` / `cargo 1.98.0`
- `node` / `npm` available (needed for Tailwind v4 CSS tooling if required by `dioxus-ui`)
- `dx` (`dioxus-cli`) is not yet installed and must be installed during setup
- XAMPP is located at `C:\xampp` with `apache_start.bat`, `apache_stop.bat`, `mysql_start.bat`, `mysql_stop.bat`, and `xampp-control.ini`

## Goals / Non-Goals

**Goals:**
- Keep the entire application (UI + core engine) in pure Rust using Dioxus Desktop and `rust-ui/ui` (`dioxus-ui`) owned components.
- Zero-duplication FXServer artifact management by default, with safe instant upgrade/downgrade/rollback and optional isolated copy portability.
- Crash-safe local persistence in `%APPDATA%\FiveM-Project-Manager\registry.json`.
- Native in-app txAdmin web embedding via WebView2.
- Clean separation between UI components (`src/components/`, `src/views/`) and core backend services (`src/core/`).

**Non-Goals:**
- Remote VPS/SSH server management (local Windows dev servers only in v1).
- Automatic framework git-pulling or Tebex resource license management.
- Full SQL editor or replacement for HeidiSQL/phpMyAdmin (only health checks + shortcut link).

## Decisions

### 1. Dioxus Desktop + `rust-ui/ui` (`dioxus-ui`) instead of Tauri or pure egui
- **Why**: `rust-ui/ui` provides Shadcn-inspired Tailwind v4 components owned directly inside `src/components/ui/*.rs`, giving modern UI quality without maintaining a separate React/TypeScript frontend. Dioxus Desktop renders via Windows WebView2 (WRY), so embedding txAdmin inside the app works natively.
- **Alternatives considered**:
  - *Tauri v2 + React/Svelte*: Great WebView2 support, but splits the codebase into Rust + JS/TS.
  - *egui / iced*: Pure Rust, lighter binary, but embedding a live webview for txAdmin is fragile and requires extra platform plumbing.

### 2. Modular Crate/Module Layout
```text
src/
  main.rs                 # Dioxus Desktop entry, window config, global state
  components/
    ui/                   # Owned rust-ui/ui components (button, card, badge, dialog, tabs, table)
    server_card.rs        # Reusable server card with status/framework/actions
    xampp_bar.rs          # Compact Apache/MySQL status bar
  views/
    dashboard.rs          # All servers grid/list + filters + XAMPP summary
    create_server.rs      # Guided new server creation wizard
    server_detail.rs      # Live console, quick actions, config/DB summary, pin build
    artifacts.rs          # Cfx.re builds list, download progress, cache manager
    txadmin.rs            # Embedded txAdmin WebView/iframe host + controls
    settings.rs           # XAMPP path, default scan roots, artifact cache path
  core/
    registry.rs           # JSON load/save, atomic write-then-rename, .bak recovery
    scanner.rs            # Folder scan & framework auto-detection
    process.rs            # FXServer spawn/stop/switch, tokio stdout/stderr tail
    ports.rs              # server.cfg / txAdmin port parser & TCP/UDP occupancy check
    artifacts.rs          # Cfx.re artifact scraper/API, download, 7z/zip extract, cache
    xampp.rs              # Apache/MySQL PID/port probe, start/stop scripts, DB check
    config.rs             # server.cfg parser (endpoints, mysql_connection_string)
```

### 3. JSON Registry Schema (`%APPDATA%\FiveM-Project-Manager\registry.json`)
```json
{
  "schema_version": 1,
  "settings": {
    "xampp_path": "C:\\xampp",
    "artifact_cache_dir": "%LOCALAPPDATA%\\FiveM-Project-Manager\\artifacts",
    "default_scan_roots": ["F:\\Gaming-FiveM"],
    "default_txadmin_port": 40120,
    "default_server_port": 30120
  },
  "servers": [
    {
      "id": "uuid-v4",
      "name": "QBCore Dev",
      "path": "F:\\Gaming-FiveM\\Servers\\qbcore-dev",
      "framework": "QBCore",
      "framework_override": false,
      "tags": ["dev", "rp"],
      "notes": "",
      "pinned_build": "10241",
      "previous_build": "9981",
      "artifact_mode": "shared",
      "server_port": 30120,
      "txadmin_port": 40120,
      "use_txadmin": true,
      "last_started_at": null
    }
  ]
}
```
- **Atomic writes**: serialize to `registry.json.tmp`, flush/sync, copy current `registry.json` to `registry.json.bak`, then rename `.tmp` over `registry.json`.

### 4. Artifact Strategy: Central Shared Cache + Optional Isolated Copy
- **Why**: Each FXServer Windows build is ~150–300 MB. Sharing cached builds under `%LOCALAPPDATA%\FiveM-Project-Manager\artifacts\build-<id>\` lets developers switch between builds in seconds without duplicating gigabytes across 5+ servers.
- **Launch execution**:
  - `shared` mode: spawn `<cache>\build-<id>\FXServer.exe` with `current_dir` set to `<server_path>` and appropriate `+set` / `+exec server.cfg` (or txAdmin args).
  - `isolated` mode: copy the cached build into `<server_path>\server-bin\` and spawn from there so the folder is self-contained for VPS/PC transfers.
- **Rollback**: every build change stores `previous_build` on the server record for instant one-click revert.

### 5. txAdmin Embedding Strategy
- Primary approach: render an `iframe` pointing to `http://127.0.0.1:<txadmin_port>` inside the Dioxus Desktop WebView2 view with a small control toolbar (status pill, reload, external browser button).
- Fallback: if txAdmin sends `X-Frame-Options` or CSP headers that block iframe embedding on a given build, spawn a lightweight child Dioxus/WRY native webview window pointing directly at `http://127.0.0.1:<txadmin_port>` and offer an external browser button.

### 6. XAMPP Health & Database Verification
- Probe TCP ports (`80`, `443`, `3306`) and Windows process list (`httpd.exe`, `mysqld.exe`) via lightweight non-blocking checks.
- Start/stop Apache and MySQL via hidden `cmd /c` invocations of `apache_start.bat`, `apache_stop.bat`, `mysql_start.bat`, `mysql_stop.bat` inside `xampp_path`.
- Parse `mysql_connection_string` from `server.cfg` (supporting both `mysql://user:pass@host/db` and semicolon-delimited `server=...;database=...;`) and run a lightweight MySQL schema existence check (`SHOW DATABASES LIKE ...` or `mysql` crate / CLI ping).

## Risks / Trade-offs

- **[Risk] txAdmin headers block `iframe` embedding** -> Mitigation: verify on the target FXServer build early; if blocked, switch automatically to a dedicated child WRY/WebView2 window or strip header only inside the local app window if unsupported.
- **[Risk] Cfx.re artifact download format (`.7z` on Windows builds)** -> Mitigation: inspect the live artifact endpoint format during implementation and use a reliable extractor (`sevenz-rust` or bundled `7z.exe` fallback) with checksum/existence verification of `FXServer.exe`.
- **[Risk] `FXServer.exe` child process orphaned if manager closes** -> Mitigation: keep a graceful shutdown prompt/option (stop running servers or detach cleanly) and use Windows Job Objects or explicit `taskkill /T /F /PID` fallback when stopping a hung server tree.
- **[Risk] `rust-ui/ui` component updates or Tailwind v4 setup friction** -> Mitigation: verify `dioxus-cli` (`dx`) version compatibility with `rust-ui/ui` in task 1 before building feature views.
