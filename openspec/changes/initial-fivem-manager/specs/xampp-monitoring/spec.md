# Spec Delta

## Purpose

Monitors local XAMPP service health (Apache and MySQL/MariaDB), surfaces port conflicts, provides quick start/stop controls, and checks per-server database readiness.

## ADDED Requirements

### Requirement: Detect XAMPP installation and monitor Apache/MySQL health
The system SHALL detect XAMPP at `C:\xampp` by default (user-configurable), inspect whether Apache (`:80`/`:443`) and MySQL/MariaDB (`:3306`) are running, and report PID/port status continuously in the dashboard.

#### Scenario: Display healthy XAMPP services
- **WHEN** Apache is listening on port `80` and MySQL is listening on port `3306`
- **THEN** the XAMPP status panel reports both services as healthy with their active ports

#### Scenario: Detect missing XAMPP installation
- **WHEN** the configured XAMPP directory does not exist
- **THEN** the panel displays a clear warning with a button to browse and update the XAMPP path

### Requirement: Start and stop XAMPP Apache and MySQL services
The system SHALL allow developers to start and stop Apache and MySQL independently using the XAMPP control scripts inside the configured XAMPP folder, reporting any startup error or port conflict.

#### Scenario: Start MySQL from manager
- **WHEN** MySQL is stopped and a developer clicks Start MySQL
- **THEN** the system invokes `mysql_start.bat` (or configured equivalent) and updates the status indicator once port `3306` becomes active

### Requirement: Verify server database existence
The system SHALL parse `mysql_connection_string` from a server's `server.cfg` when present and check whether the target database exists in the running local MySQL instance.

#### Scenario: Missing database flagged before launch
- **WHEN** MySQL is running and a server's `server.cfg` references database `qbcore_dev` which does not exist
- **THEN** the server card displays a missing-database indicator alongside a shortcut to open phpMyAdmin
