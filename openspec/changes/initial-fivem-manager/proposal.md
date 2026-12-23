# Proposal

## Why

Managing multiple local FiveM servers across different frameworks (QBCore, Qbox, ESX, Standalone) currently requires juggling separate folders, manual FXServer artifact swaps, browser tabs for txAdmin, and separate XAMPP checks. A single desktop control center built in pure Rust gives FiveM developers instant visibility into which server is running, safe one-click switching, zero-clutter artifact upgrades/downgrades, and unified XAMPP/txAdmin access.

## What Changes

- Initialize a new Rust desktop application (`FiveM-Project-Manager`) using **Dioxus Desktop** with **`rust-ui/ui` (`dioxus-ui`)** Shadcn-inspired Tailwind v4 components owned directly in `src/components/ui/`.
- Add a persistent **JSON server registry** in `%APPDATA%\FiveM-Project-Manager\registry.json` with atomic write-then-rename and `.bak` recovery.
- Add **new server creation** and **existing server registration/scanning** with automatic framework detection (`qb-core`, `qbx_core`, `es_extended`, `ox_core`, or `Standalone`).
- Add **FXServer artifact management** using a **central artifact cache** (`%LOCALAPPDATA%\FiveM-Project-Manager\artifacts\<build>\`) supporting listing, downloading, upgrading, downgrading, rollback, and an optional isolated copy mode.
- Add **process supervision & one-click server switching** with start, stop, restart, live console log streaming, port collision detection, and quick developer actions (clear cache, open `resources/`, open `server.cfg`).
- Add **XAMPP health monitoring** for Apache (`:80`/`:443`) and MySQL/MariaDB (`:3306`) detected from `C:\xampp` (configurable path), with start/stop controls and per-server database verification from `mysql_connection_string`.
- Add **embedded txAdmin / FXServer web hosting** directly inside the Dioxus Desktop WebView2 window so developers do not have to switch to an external browser.

## Capabilities

### New Capabilities
- `server-registry`: Register, scan, auto-detect framework, tag, edit, and remove FiveM server profiles persisted in an atomic AppData JSON registry.
- `server-lifecycle`: Create new FiveM server folders, start/stop/restart processes, perform safe one-click switching with port collision checks, tail live logs, and run quick developer actions.
- `artifact-management`: Fetch, cache, pin, upgrade, downgrade, and roll back Windows FXServer builds via a shared central cache with optional isolated per-server copy mode.
- `xampp-monitoring`: Detect XAMPP installation, monitor Apache/MySQL running state and ports, start/stop services, and verify each server's configured MySQL database exists.
- `embedded-txadmin`: Embed the active server's txAdmin / FXServer web interface inside the desktop app with status indicators, reload, and external browser fallback.

### Modified Capabilities
- None (greenfield project).

## Impact

- New project root at `F:\Development\Active-Projects\FiveM-Project-Manager`.
- Requires `dioxus-cli` (`dx`) for desktop bundling and Tailwind v4 styling (currently not installed on the machine; `rustc`/`cargo` 1.98.0 and `node`/`npm` are already available).
- Runtime state stored outside the project repository in `%APPDATA%\FiveM-Project-Manager\registry.json` and `%LOCALAPPDATA%\FiveM-Project-Manager\artifacts\`.
- Integrates with local Windows processes (`FXServer.exe`, XAMPP Apache/MySQL binaries at `C:\xampp`) and the Cfx.re Windows artifact server endpoint.
