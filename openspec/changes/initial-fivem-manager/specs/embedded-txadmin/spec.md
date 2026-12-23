# Spec Delta

## Purpose

Embeds the running server's txAdmin / FXServer web interface directly inside the desktop application so developers can monitor resources, players, and configs without leaving the manager.

## ADDED Requirements

### Requirement: Embed active server txAdmin web UI in-app
The system SHALL display the active server's txAdmin web interface (`http://127.0.0.1:<txadmin_port>`) inside an embedded panel within the desktop application whenever a server with txAdmin enabled is running.

#### Scenario: Open embedded txAdmin for running server
- **WHEN** a developer navigates to the txAdmin tab while a server is running on txAdmin port `40120`
- **THEN** the app loads `http://127.0.0.1:40120` directly inside the embedded webview panel

### Requirement: Provide navigation controls and offline fallback
The system SHALL provide reload, status indicator, and "Open in External Browser" actions on the embedded txAdmin view, and display a clean waiting/offline state when the server or txAdmin port is not yet reachable.

#### Scenario: Server stopped shows idle placeholder
- **WHEN** no managed server is listening on the configured txAdmin port
- **THEN** the embedded view displays an idle state naming the expected port and offering a quick Start Server action instead of a raw browser error page
