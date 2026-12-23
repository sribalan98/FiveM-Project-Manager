# Spec Delta

## Purpose

Downloads, caches, pins, upgrades, downgrades, and rolls back Windows FXServer builds without risking server data or duplicating large binaries across servers.

## ADDED Requirements

### Requirement: Fetch and display available FXServer Windows builds
The system SHALL fetch the list of available Windows FXServer builds from the Cfx.re artifacts endpoint, highlighting recommended, latest, and locally cached builds, and handle offline/network failure gracefully by showing cached builds.

#### Scenario: Offline mode still shows cached builds
- **WHEN** the Cfx.re artifact endpoint is unreachable
- **THEN** the system displays an offline indicator and keeps all locally cached builds selectable

### Requirement: Maintain a central shared artifact cache
The system SHALL download and extract each FXServer build once into `%LOCALAPPDATA%\FiveM-Project-Manager\artifacts\<build>\` and verify the archive extracts cleanly containing `FXServer.exe` before marking the build as ready.

#### Scenario: Download build once and reuse across servers
- **WHEN** a developer downloads build `10241` and assigns it to two different servers in shared mode
- **THEN** both servers reference the single cached copy under `%LOCALAPPDATA%\FiveM-Project-Manager\artifacts\build-10241\`

### Requirement: Upgrade, downgrade, and roll back server artifacts safely
The system SHALL allow changing any stopped server's pinned build to any newer or older cached build without modifying `resources/`, `server.cfg`, or `txData/`, recording the previous build to enable one-click rollback.

#### Scenario: Downgrade server artifact preserves server data
- **WHEN** a developer downgrades a stopped server from build `A` to build `B`
- **THEN** the server's pinned build becomes `B`, `previous_build` records `A`, and all files under `resources/`, `server.cfg`, and `txData/` remain untouched

### Requirement: Support optional isolated copy mode
The system SHALL allow developers to opt a specific server into `Isolated Copy` mode, copying the selected cached FXServer build into that server's own `server-bin/` directory for portability to another machine or VPS.

#### Scenario: Toggle server to isolated copy mode
- **WHEN** a developer switches a server's artifact mode to `Isolated Copy`
- **THEN** the system copies the active cached FXServer build into `<server_root>\server-bin\` and launches `FXServer.exe` from that local directory
