# Spec Delta

## Purpose

Controls creation, execution, safe switching, port conflict prevention, live console observation, and routine developer maintenance actions for managed FiveM servers.

## ADDED Requirements

### Requirement: Create new FiveM server workspace
The system SHALL provide a guided creation flow that scaffolds a new server directory with `resources/`, `server.cfg` (ports, license key placeholder, optional `mysql_connection_string`), selected framework template metadata, and registers it with a pinned FXServer artifact build.

#### Scenario: Create new server in target directory
- **WHEN** a developer completes the new server form with name, destination path, framework, ports, and artifact build
- **THEN** the system creates the server folder structure, generates `server.cfg`, and adds the server to the registry

### Requirement: Start, stop, and restart managed servers
The system SHALL launch `FXServer.exe` for any registered server, track its live process state (`Stopped`, `Starting`, `Running`, `Stopping`, `Crashed`), gracefully stop it on request, and restart it cleanly.

#### Scenario: Start server streams live console output
- **WHEN** a developer clicks Start on a stopped server with valid paths and available ports
- **THEN** the server transitions to `Starting` and then `Running`, streaming stdout and stderr lines into the server console view

### Requirement: Guard against port collisions and support one-click switching
The system SHALL parse `endpoint_add_tcp`, `endpoint_add_udp`, and txAdmin ports from each server's configuration and detect conflicts with currently running servers or external processes. When switching from a running server to another server using the same port, the system SHALL offer one-click switch that stops the active server, confirms port release, and starts the target server.

#### Scenario: One-click switch between conflicting servers
- **WHEN** Server A is running on port `30120` and a developer clicks Switch on Server B configured for port `30120`
- **THEN** the system stops Server A, waits until port `30120` is released, and starts Server B automatically

### Requirement: Provide quick developer actions per server
The system SHALL expose one-click actions on each server card to clear the `cache/` directory, open `resources/` in File Explorer, open `server.cfg` in the default editor, and highlight error lines (`SCRIPT ERROR`, SQL errors, missing resources) in live logs.

#### Scenario: Clear server cache safely
- **WHEN** a developer clicks Clear Cache on a stopped server
- **THEN** the system deletes contents inside that server's `cache/` folder without modifying `resources/` or `server.cfg`

#### Scenario: Block cache clear while server is running
- **WHEN** a developer clicks Clear Cache on a currently running server
- **THEN** the system blocks the operation and prompts the developer to stop the server first
