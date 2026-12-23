# Spec Delta

## Purpose

Maintains the persistent catalog of managed FiveM server folders, their detected frameworks, tags, pinned artifact builds, and user notes in a crash-safe local registry.

## ADDED Requirements

### Requirement: Persist server profiles in AppData JSON registry
The system SHALL store all registered server profiles and application settings in a JSON file at `%APPDATA%\FiveM-Project-Manager\registry.json`, writing updates atomically via temporary file rename and retaining a `.bak` backup of the previous valid state.

#### Scenario: First launch initializes registry
- **WHEN** the application starts and `%APPDATA%\FiveM-Project-Manager\registry.json` does not exist
- **THEN** the system creates the directory and writes a valid default JSON registry with empty server list and default settings

#### Scenario: Corrupted primary registry recovers from backup
- **WHEN** `registry.json` fails to parse and `registry.json.bak` contains valid JSON
- **THEN** the system restores state from `registry.json.bak` and notifies the developer that recovery occurred

### Requirement: Register and scan existing server folders
The system SHALL allow developers to register an individual existing FiveM server folder or scan a parent directory to discover multiple server folders containing `server.cfg` or `resources/`.

#### Scenario: Parent directory scan discovers multiple servers
- **WHEN** a developer triggers a scan on a directory containing multiple FiveM server folders
- **THEN** the system lists candidate folders not yet registered and lets the developer add selected folders to the registry

#### Scenario: Duplicate folder path rejected
- **WHEN** a developer attempts to register a folder path that already exists in the registry
- **THEN** the system prevents duplicate creation and highlights the existing entry

### Requirement: Automatically detect server framework
The system SHALL inspect registered server folders and classify each server's framework as `QBCore`, `Qbox`, `ESX`, `ox_core`, or `Standalone` based on resource and config markers, while allowing manual override.

#### Scenario: QBCore server detected automatically
- **WHEN** a registered server folder contains `qb-core` under `resources/` or ensures `qb-core` in `server.cfg`
- **THEN** the system assigns the `QBCore` framework badge automatically

### Requirement: Tag, edit, and remove server entries without deleting files
The system SHALL allow developers to edit display name, framework badge override, notes, tags, artifact mode, and ports, and remove a server from the registry without deleting its folder on disk.

#### Scenario: Removing a server keeps files intact
- **WHEN** a developer removes a server entry from the manager
- **THEN** the entry disappears from `registry.json` and the server's directory on disk remains untouched
