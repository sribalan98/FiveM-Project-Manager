# Tasks

## 1. Project Scaffolding & UI Foundation

- [x] 1.1 Install `dioxus-cli` (`dx`) if absent and initialize the Cargo/Dioxus Desktop project at `F:\Development\Active-Projects\FiveM-Project-Manager` with `Cargo.toml`, `Dioxus.toml`, and Tailwind v4 config; verify `cargo check` succeeds
- [x] 1.2 Integrate `rust-ui/ui` (`dioxus-ui`) base theme styles and copy initial owned components (`button`, `card`, `badge`, `dialog`, `input`, `tabs`, `table`) into `src/components/ui/`; verify a minimal desktop shell compiles and opens via `dx serve --platform desktop`

## 2. Core Registry & Configuration Parsing

- [x] 2.1 Implement `src/core/registry.rs` with `%APPDATA%\FiveM-Project-Manager\registry.json` schema v1, default initialization, atomic write-then-rename, and `.bak` recovery; verify unit tests cover first-run init, duplicate-path rejection, save/reload, and corrupt-file recovery
- [x] 2.2 Implement `src/core/config.rs` and `src/core/ports.rs` to parse `endpoint_add_tcp`, `endpoint_add_udp`, txAdmin port, and `mysql_connection_string` from `server.cfg` and probe local port occupancy; verify unit tests cover both URI and semicolon MySQL connection string formats
- [x] 2.3 Implement `src/core/scanner.rs` to scan parent directories for FiveM server folders and auto-detect `QBCore`, `Qbox`, `ESX`, `ox_core`, and `Standalone`; verify unit tests cover each framework marker and duplicate filtering

## 3. FXServer Artifact Manager

- [x] 3.1 Implement `src/core/artifacts.rs` to fetch available Windows FXServer builds from the Cfx.re artifacts endpoint, fall back to cached builds when offline, download archives, and extract into `%LOCALAPPDATA%\FiveM-Project-Manager\artifacts\build-<id>\` with `FXServer.exe` verification; verify integration/unit tests validate cache listing and offline fallback
- [x] 3.2 Add safe artifact pin, upgrade, downgrade, rollback (`previous_build`), and `Isolated Copy` (`<server_root>\server-bin\`) operations without touching `resources/`, `server.cfg`, or `txData/`; verify unit tests confirm server data files remain unchanged across switches

## 4. Process Supervisor & XAMPP Monitor

- [x] 4.1 Implement `src/core/process.rs` to spawn/stop/restart `FXServer.exe` in shared or isolated mode, stream stdout/stderr lines with error tagging (`SCRIPT ERROR`, SQL errors, missing resources), detect port conflicts, and execute one-click server switching (stop A -> wait port release -> start B); verify with a stub child-process unit test
- [x] 4.2 Implement quick developer actions (`clear_cache` blocked while running, open `resources/`, open `server.cfg`); verify unit test confirms cache clear deletes only inside `cache/` and rejects running servers
- [x] 4.3 Implement `src/core/xampp.rs` to detect `C:\xampp` (or configured path), probe Apache (`:80`/`:443`) and MySQL (`:3306`) PID/port status, invoke start/stop batch scripts cleanly, and check database existence against MySQL; verify status check runs accurately against local `C:\xampp`

## 5. Desktop Views & Embedded txAdmin

- [x] 5.1 Build `src/views/dashboard.rs`, `src/components/server_card.rs`, and `src/components/xampp_bar.rs` using `src/components/ui/` components showing framework badges, tags, running state, port/DB warnings, and start/stop/switch actions; verify `cargo check` passes and UI renders cleanly
- [x] 5.2 Build `src/views/create_server.rs` (new server wizard + folder scan import dialog) and `src/views/settings.rs` (XAMPP path, artifact cache dir, default scan roots); verify creating and editing a server updates `registry.json`
- [x] 5.3 Build `src/views/server_detail.rs` (live console stream with error filtering, quick actions, config/DB status, artifact pin/rollback/isolated toggle) and `src/views/artifacts.rs` (build browser, download progress, cache management); verify switching builds updates `pinned_build` and `previous_build`
- [x] 5.4 Build `src/views/txadmin.rs` hosting `http://127.0.0.1:<txadmin_port>` inside the embedded WebView2 view (with child-window fallback if headers block iframe embedding), reload/status/external-browser controls, and idle placeholder when stopped; verify both idle and active states render properly

## 6. Integration Verification

- [x] 6.1 Run `cargo test` and a full `dx build --platform desktop` release/debug build, then manually smoke-test first launch, scanning a folder, checking XAMPP status, creating a test server entry, and opening the txAdmin view

## Workflow follow-up

- Review the completed implementation against all five capability specs and run `openspec validate --change initial-fivem-manager`.
- Archive the change once SRIYO confirms everything is verified.
