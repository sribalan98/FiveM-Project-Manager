use crate::components::ui::{
    Badge, BadgeVariant, Button, ButtonSize, ButtonVariant, Card, CardContent, CardDescription,
    CardHeader, CardTitle, Dialog, DialogFooter, Input, Label, TabsList, TabsTrigger, Textarea,
};
use crate::core::artifacts::{
    copy_build_to_server_isolated, detect_local_fxserver_exe, list_cached_builds,
    rollback_server_build, switch_server_build,
};
use crate::core::config::parse_server_cfg_file;
use crate::core::db_backup::{
    backups_dir, create_backup, delete_backup, format_bytes, list_backups, restore_backup,
    DbBackupEntry,
};
use crate::core::process::{
    clear_server_cache, open_folder, open_server_cfg, pop_out_console_window, LogLevel,
    ProcessManager, ServerState,
};
use crate::core::registry::{
    default_registry_path, save_registry_at, ArtifactMode, Framework, Registry,
};
use crate::core::xampp::{check_database_exists, DbCheckStatus, XamppStatus};
use dioxus::prelude::*;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq)]
pub enum DetailTab {
    Overview,
    Manage,
}

#[component]
pub fn ServerDetailView(
    server_id: String,
    initial_tab: DetailTab,
    registry: Signal<Registry>,
    process_mgr: ProcessManager,
    xampp_status: Signal<XamppStatus>,
    tick: Signal<u64>,
    on_back: EventHandler<()>,
    on_open_txadmin: EventHandler<String>,
    on_message: EventHandler<String>,
) -> Element {
    let current_tick = tick();
    let mut tab = use_signal(move || initial_tab);
    let mut errors_only = use_signal(|| false);
    let mut show_remove_confirm = use_signal(|| false);
    let mut backing_up = use_signal(|| false);
    let mut backup_list = use_signal(Vec::<DbBackupEntry>::new);
    let mut db_status = use_signal(|| DbCheckStatus::NoConfig);
    let mut db_name = use_signal(|| Option::<String>::None);
    let mut confirm_restore = use_signal(|| Option::<String>::None);
    let mut loaded_once = use_signal(|| false);

    let server_opt = registry.read().get_server(&server_id).cloned();
    let Some(server) = server_opt else {
        return rsx! {
            div { class: "flex flex-col items-center justify-center py-20 text-center",
                p { class: "text-sm text-zinc-400", "Server not found." }
                div { class: "mt-4",
                    Button { variant: ButtonVariant::Outline, onclick: move |_| on_back.call(()), "Back to Servers" }
                }
            }
        };
    };

    let srv_path_for_init = PathBuf::from(&server.path);
    let srv_path_for_db = PathBuf::from(&server.path);
    let srv_path_for_backup = PathBuf::from(&server.path);
    let srv_path_for_restore = PathBuf::from(&server.path);
    let srv_path_for_open_bk = PathBuf::from(&server.path);
    let srv_path_for_del_bk = PathBuf::from(&server.path);

    // Load DB status & backup list immediately on mount and refresh off the UI thread
    use_effect(move || {
        let should_run = !loaded_once() || current_tick % 6 == 0;
        if !should_run {
            return;
        }
        loaded_once.set(true);
        let p = srv_path_for_db.clone();
        let x_snap = xampp_status.read().clone();
        spawn(async move {
            let res = tokio::task::spawn_blocking(move || {
                let backups = list_backups(&p);
                let (name, status) = match parse_server_cfg_file(&p).and_then(|c| c.mysql) {
                    Some(info) if x_snap.mysql.running => {
                        let st = check_database_exists(&x_snap.path, &info);
                        (Some(info.database), st)
                    }
                    Some(info) => (Some(info.database), DbCheckStatus::MysqlStopped),
                    None => (None, DbCheckStatus::NoConfig),
                };
                (backups, name, status)
            })
            .await;
            if let Ok((bks, n, st)) = res {
                backup_list.set(bks);
                db_name.set(n);
                db_status.set(st);
            }
        });
    });

    let mut edit_name = use_signal(|| server.name.clone());
    let mut edit_notes = use_signal(|| server.notes.clone());
    let mut edit_tags = use_signal(|| server.tags.join(", "));
    let mut edit_port = use_signal(|| server.server_port.to_string());
    let mut edit_tx_port = use_signal(|| server.txadmin_port.to_string());

    let state = process_mgr.get_state(&server.id);
    let is_running = state.is_active();
    let pid = process_mgr.get_pid(&server.id);
    let cache_dir = PathBuf::from(&registry.read().settings.artifact_cache_dir);
    let cached_builds = list_cached_builds(&cache_dir);
    let has_local_fx = detect_local_fxserver_exe(Path::new(&server.path)).is_some();
    let xampp = xampp_status.read().clone();

    let all_logs = process_mgr.get_logs(&server.id);
    let error_count = all_logs
        .iter()
        .filter(|l| l.level == LogLevel::Error)
        .count();
    let warn_count = all_logs
        .iter()
        .filter(|l| l.level == LogLevel::Warn)
        .count();
    let logs: Vec<_> = if errors_only() {
        all_logs
            .into_iter()
            .filter(|l| matches!(l.level, LogLevel::Error | LogLevel::Warn))
            .collect()
    } else {
        all_logs
    };

    let srv_for_start = server.clone();
    let id_stop = server.id.clone();
    let id_tx = server.id.clone();
    let id_clear_logs = server.id.clone();
    let id_save = server.id.clone();
    let id_remove = server.id.clone();
    let id_rollback = server.id.clone();
    let id_mode = server.id.clone();
    let id_popout = server.id.clone();
    let name_popout = server.name.clone();
    let path_res = PathBuf::from(&server.path).join("resources");
    let path_root = PathBuf::from(&server.path);
    let path_cache = PathBuf::from(&server.path);
    let cache_for_start = cache_dir.clone();
    let cache_for_rb = cache_dir.clone();
    let cache_for_mode = cache_dir.clone();
    let xampp_for_bk = xampp.path.clone();
    let xampp_for_restore = xampp.path.clone();

    let pm_start = process_mgr.clone();
    let pm_stop = process_mgr.clone();
    let pm_logs = process_mgr.clone();

    let state_dot_color = match state {
        ServerState::Running => "bg-emerald-400",
        ServerState::Starting | ServerState::Stopping => "bg-amber-400",
        ServerState::Crashed => "bg-red-400",
        ServerState::Stopped => "bg-zinc-500",
    };

    let pinned_label = server.pinned_build.clone().unwrap_or_else(|| {
        if has_local_fx {
            "Local FX".to_string()
        } else {
            "None".to_string()
        }
    });

    rsx! {
        div { class: "space-y-6 max-w-6xl",
            // Hero Header Card
            div { class: "rounded-xl border border-zinc-800/90 bg-zinc-900/60 p-5",
                div { class: "flex flex-wrap items-start justify-between gap-4",
                    div { class: "space-y-2 min-w-0",
                        div { class: "flex items-center gap-2",
                            button {
                                r#type: "button",
                                class: "text-xs text-zinc-400 hover:text-zinc-100 transition-colors cursor-pointer",
                                onclick: move |_| on_back.call(()),
                                "<- Servers"
                            }
                            span { class: "text-zinc-700", "/" }
                            span { class: "text-xs text-zinc-400 truncate", "{server.name}" }
                        }

                        div { class: "flex flex-wrap items-center gap-2.5",
                            h1 { class: "text-2xl font-semibold tracking-tight text-zinc-50", "{server.name}" }
                            Badge { variant: BadgeVariant::Info, "{server.framework.label()}" }
                            Badge {
                                variant: match state {
                                    ServerState::Running => BadgeVariant::Success,
                                    ServerState::Crashed => BadgeVariant::Destructive,
                                    ServerState::Starting | ServerState::Stopping => BadgeVariant::Warning,
                                    ServerState::Stopped => BadgeVariant::Secondary,
                                },
                                span { class: "h-1.5 w-1.5 rounded-full {state_dot_color}" }
                                if let Some(p) = pid {
                                    "{state.label()} · PID {p}"
                                } else {
                                    "{state.label()}"
                                }
                            }
                            if let Some(build) = &server.pinned_build {
                                Badge { variant: BadgeVariant::Secondary, "FX #{build}" }
                            } else if has_local_fx {
                                Badge { variant: BadgeVariant::Outline, "Local FX" }
                            }
                        }

                        p { class: "font-mono text-[11px] text-zinc-500 selectable", "{server.path}" }
                    }

                    // Primary Controls
                    div { class: "flex flex-wrap items-center gap-2",
                        if is_running {
                            Button {
                                variant: ButtonVariant::Destructive,
                                size: ButtonSize::Default,
                                onclick: move |_| {
                                    match pm_stop.stop_server(&id_stop) {
                                        Ok(_) => on_message.call("Server stopped.".to_string()),
                                        Err(e) => on_message.call(format!("Stop error: {e}")),
                                    }
                                },
                                "Stop Server"
                            }
                            if server.use_txadmin {
                                Button {
                                    variant: ButtonVariant::Secondary,
                                    size: ButtonSize::Default,
                                    onclick: move |_| on_open_txadmin.call(id_tx.clone()),
                                    "Open txAdmin"
                                }
                            }
                        } else {
                            Button {
                                variant: ButtonVariant::Default,
                                size: ButtonSize::Default,
                                onclick: move |_| {
                                    match pm_start.start_server(&srv_for_start, &cache_for_start) {
                                        Ok(p) => on_message.call(format!("Started '{}' (PID {p})", srv_for_start.name)),
                                        Err(e) => on_message.call(format!("Start failed: {e}")),
                                    }
                                },
                                "Start Server"
                            }
                        }
                    }
                }

                // Sub-bar: Tabs + Backup Quick Action
                div { class: "mt-5 flex flex-wrap items-center justify-between gap-3 border-t border-zinc-800/80 pt-4",
                    TabsList {
                        TabsTrigger {
                            active: tab() == DetailTab::Overview,
                            onclick: move |_| tab.set(DetailTab::Overview),
                            "Overview & Console"
                        }
                        TabsTrigger {
                            active: tab() == DetailTab::Manage,
                            onclick: move |_| tab.set(DetailTab::Manage),
                            "Settings, Artifacts & Backups"
                        }
                    }

                    div { class: "flex items-center gap-2",
                        Button {
                            variant: ButtonVariant::Outline,
                            size: ButtonSize::Sm,
                            disabled: backing_up() || db_name().is_none(),
                            onclick: move |_| {
                                let p = srv_path_for_init.clone();
                                let p_after = srv_path_for_backup.clone();
                                let xp = xampp_for_bk.clone();
                                backing_up.set(true);
                                on_message.call("Creating database backup...".to_string());
                                spawn(async move {
                                    let res = tokio::task::spawn_blocking(move || {
                                        let info = parse_server_cfg_file(&p)
                                            .and_then(|c| c.mysql)
                                            .ok_or_else(|| anyhow::anyhow!("No mysql_connection_string found in server.cfg"))?;
                                        create_backup(&p, &xp, &info, "manual")
                                    })
                                    .await;
                                    backing_up.set(false);
                                    match res {
                                        Ok(Ok(entry)) => {
                                            let sz = format_bytes(entry.size_bytes);
                                            on_message.call(format!("Backed up '{}' ({sz})", entry.database));
                                            let updated = list_backups(&p_after);
                                            backup_list.set(updated);
                                        }
                                        Ok(Err(e)) => on_message.call(format!("Backup failed: {e}")),
                                        Err(e) => on_message.call(format!("Backup task error: {e}")),
                                    }
                                });
                            },
                            if backing_up() { "Backing up..." } else { "Backup DB" }
                        }
                        Button {
                            variant: ButtonVariant::Ghost,
                            size: ButtonSize::Sm,
                            onclick: move |_| {
                                if let Err(e) = open_folder(&path_res) {
                                    on_message.call(e.to_string());
                                }
                            },
                            "resources/"
                        }
                        Button {
                            variant: ButtonVariant::Ghost,
                            size: ButtonSize::Sm,
                            onclick: move |_| {
                                if let Err(e) = open_server_cfg(&path_root) {
                                    on_message.call(e.to_string());
                                }
                            },
                            "server.cfg"
                        }
                    }
                }
            }

            if tab() == DetailTab::Overview {
                // Clean 4-column Metric Tiles
                div { class: "grid grid-cols-2 gap-3 lg:grid-cols-4",
                    div { class: "rounded-xl border border-zinc-800/80 bg-zinc-900/50 p-4",
                        p { class: "text-[11px] font-medium uppercase tracking-wider text-zinc-500", "Runtime" }
                        p { class: "mt-1.5 flex items-center gap-2 text-sm font-semibold text-zinc-100",
                            span { class: "h-2 w-2 rounded-full {state_dot_color}" }
                            if let Some(p) = pid { "{state.label()} ({p})" } else { "{state.label()}" }
                        }
                    }
                    div { class: "rounded-xl border border-zinc-800/80 bg-zinc-900/50 p-4",
                        p { class: "text-[11px] font-medium uppercase tracking-wider text-zinc-500", "Endpoints" }
                        p { class: "mt-1.5 font-mono text-sm font-semibold text-zinc-100 selectable",
                            ":{server.server_port}  ·  tx :{server.txadmin_port}"
                        }
                    }
                    div { class: "rounded-xl border border-zinc-800/80 bg-zinc-900/50 p-4",
                        p { class: "text-[11px] font-medium uppercase tracking-wider text-zinc-500", "Database" }
                        p {
                            class: match db_status() {
                                DbCheckStatus::Exists => "mt-1.5 truncate font-mono text-sm font-semibold text-emerald-400 selectable",
                                DbCheckStatus::Missing => "mt-1.5 truncate font-mono text-sm font-semibold text-red-400 selectable",
                                _ => "mt-1.5 truncate font-mono text-sm font-semibold text-zinc-300 selectable",
                            },
                            if let Some(n) = db_name() {
                                "{n}"
                            } else {
                                "None configured"
                            }
                        }
                    }
                    div { class: "rounded-xl border border-zinc-800/80 bg-zinc-900/50 p-4",
                        p { class: "text-[11px] font-medium uppercase tracking-wider text-zinc-500", "DB Backups" }
                        p { class: "mt-1.5 text-sm font-semibold text-zinc-100",
                            {
                                let count = backup_list().len();
                                if let Some(latest) = backup_list().first() {
                                    format!("{count} saved · {}", format_bytes(latest.size_bytes))
                                } else {
                                    "No backups yet".to_string()
                                }
                            }
                        }
                    }
                }

                // Terminal-style Live Console Window
                div { class: "overflow-hidden rounded-xl border border-zinc-800 bg-zinc-950 shadow-xl",
                    // Console chrome bar
                    div { class: "flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 bg-zinc-900/80 px-4 py-2.5",
                        div { class: "flex items-center gap-3",
                            div { class: "flex items-center gap-1.5",
                                span { style: "width: 9px; height: 9px; background-color: #ef4444; border-radius: 9999px;" }
                                span { style: "width: 9px; height: 9px; background-color: #f59e0b; border-radius: 9999px;" }
                                span { style: "width: 9px; height: 9px; background-color: #22c55e; border-radius: 9999px;" }
                            }
                            span { class: "text-xs font-medium text-zinc-200", "Live Console" }
                            if error_count > 0 {
                                Badge { variant: BadgeVariant::Destructive, "{error_count} errors" }
                            }
                            if warn_count > 0 {
                                Badge { variant: BadgeVariant::Warning, "{warn_count} warns" }
                            }
                        }
                        div { class: "flex items-center gap-2",
                            Button {
                                variant: ButtonVariant::Secondary,
                                size: ButtonSize::Sm,
                                onclick: move |_| {
                                    match pop_out_console_window(&id_popout, &name_popout) {
                                        Ok(_) => on_message.call("Opened live console in external window.".to_string()),
                                        Err(e) => on_message.call(format!("Pop out failed: {e}")),
                                    }
                                },
                                "Pop Out CMD"
                            }
                            Button {
                                variant: if errors_only() { ButtonVariant::Destructive } else { ButtonVariant::Outline },
                                size: ButtonSize::Sm,
                                onclick: move |_| errors_only.set(!errors_only()),
                                if errors_only() { "Errors Only" } else { "Filter Errors" }
                            }
                            Button {
                                variant: ButtonVariant::Ghost,
                                size: ButtonSize::Sm,
                                onclick: move |_| pm_logs.clear_logs(&id_clear_logs),
                                "Clear"
                            }
                        }
                    }

                    // Log viewport
                    div { class: "h-96 overflow-auto bg-[#070709] p-4 font-mono text-[12px] leading-6 selectable",
                        if logs.is_empty() {
                            div { class: "flex h-full flex-col items-center justify-center text-center text-zinc-500",
                                p { class: "text-xs", "Console output will appear here once the server starts." }
                            }
                        } else {
                            for line in logs {
                                div {
                                    class: match line.level {
                                        LogLevel::Error => "rounded px-1.5 bg-red-500/10 text-red-300",
                                        LogLevel::Warn => "text-amber-300",
                                        LogLevel::Info => "text-zinc-300",
                                    },
                                    span { class: "mr-3 select-none text-zinc-600", "{line.timestamp}" }
                                    span { "{line.text}" }
                                }
                            }
                        }
                    }
                }
            } else {
                // Manage Tab: Database Backups + Artifacts + Profile
                Card {
                    CardHeader { class: "pb-3",
                        div { class: "flex flex-wrap items-center justify-between gap-2",
                            div {
                                CardTitle { class: "text-sm", "Database Backups (db-backups/)" }
                                CardDescription {
                                    "Compressed .sql.gz snapshots saved right inside this server's root folder."
                                }
                            }
                            div { class: "flex items-center gap-2",
                                Button {
                                    variant: ButtonVariant::Outline,
                                    size: ButtonSize::Sm,
                                    onclick: move |_| {
                                        let dir = backups_dir(&srv_path_for_open_bk);
                                        let _ = std::fs::create_dir_all(&dir);
                                        let _ = open::that(&dir);
                                    },
                                    "Open Folder"
                                }
                            }
                        }
                    }
                    CardContent {
                        if backup_list().is_empty() {
                            p { class: "rounded-lg border border-dashed border-zinc-800 py-6 text-center text-xs text-zinc-500",
                                "No database backups saved yet. Click 'Backup DB' in the top bar to create one."
                            }
                        } else {
                            div { class: "space-y-2",
                                for bk in backup_list() {
                                    {
                                        let fname_restore = bk.filename.clone();
                                        let fname_del = bk.filename.clone();
                                        let del_path = srv_path_for_del_bk.clone();
                                        let ts_str = bk.created_at.format("%Y-%m-%d %H:%M").to_string();
                                        let sz_str = format_bytes(bk.size_bytes);
                                        rsx! {
                                            div { class: "flex flex-wrap items-center justify-between gap-3 rounded-lg border border-zinc-800/80 bg-zinc-950/70 px-3.5 py-2.5",
                                                div { class: "min-w-0",
                                                    p { class: "truncate font-mono text-xs font-medium text-zinc-100 selectable", "{bk.filename}" }
                                                    div { class: "mt-1 flex items-center gap-2 text-[11px] text-zinc-500",
                                                        span { "{ts_str}" }
                                                        span { "·" }
                                                        span { "{sz_str}" }
                                                        Badge { variant: BadgeVariant::Outline, "{bk.trigger}" }
                                                    }
                                                }
                                                div { class: "flex items-center gap-1.5",
                                                    Button {
                                                        variant: ButtonVariant::Secondary,
                                                        size: ButtonSize::Sm,
                                                        disabled: is_running,
                                                        onclick: move |_| confirm_restore.set(Some(fname_restore.clone())),
                                                        "Restore"
                                                    }
                                                    Button {
                                                        variant: ButtonVariant::Ghost,
                                                        size: ButtonSize::Sm,
                                                        onclick: move |_| {
                                                            match delete_backup(&del_path, &fname_del) {
                                                                Ok(_) => {
                                                                    backup_list.set(list_backups(&del_path));
                                                                    on_message.call("Backup deleted.".to_string());
                                                                }
                                                                Err(e) => on_message.call(format!("Delete failed: {e}")),
                                                            }
                                                        },
                                                        "Delete"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Artifacts + Maintenance Row
                div { class: "grid grid-cols-1 gap-4 lg:grid-cols-2",
                    Card {
                        CardHeader { class: "pb-3",
                            CardTitle { class: "text-sm", "Maintenance" }
                            CardDescription { "Quick actions for this server workspace." }
                        }
                        CardContent { class: "flex flex-wrap gap-2",
                            Button {
                                variant: ButtonVariant::Outline,
                                size: ButtonSize::Sm,
                                disabled: is_running,
                                onclick: move |_| {
                                    match clear_server_cache(&path_cache, is_running) {
                                        Ok(n) => on_message.call(format!("Cleared {n} cache item(s).")),
                                        Err(e) => on_message.call(e.to_string()),
                                    }
                                },
                                "Clear Cache"
                            }
                            if server.use_txadmin {
                                Button {
                                    variant: ButtonVariant::Outline,
                                    size: ButtonSize::Sm,
                                    onclick: move |_| {
                                        let _ = open::that(format!("http://127.0.0.1:{}", server.txadmin_port));
                                    },
                                    "txAdmin in Browser"
                                }
                            }
                        }
                    }

                    Card {
                        CardHeader { class: "pb-3",
                            CardTitle { class: "text-sm", "FXServer Artifact & Mode" }
                            CardDescription {
                                "Pinned: {pinned_label}  ·  {server.artifact_mode.label()}"
                            }
                        }
                        CardContent { class: "space-y-3",
                            div { class: "flex flex-wrap items-center gap-1.5",
                                for b in &cached_builds {
                                    {
                                        let b_val = b.clone();
                                        let is_pinned = server.pinned_build.as_deref() == Some(b_val.as_str());
                                        let id_sw = server.id.clone();
                                        let cache_sw = cache_dir.clone();
                                        let mut reg_sig = registry;
                                        rsx! {
                                            Button {
                                                variant: if is_pinned { ButtonVariant::Default } else { ButtonVariant::Outline },
                                                size: ButtonSize::Sm,
                                                disabled: is_running || is_pinned,
                                                onclick: move |_| {
                                                    let res = {
                                                        let mut reg = reg_sig.write();
                                                        if let Some(rec) = reg.get_server_mut(&id_sw) {
                                                            switch_server_build(rec, &b_val, &cache_sw)
                                                        } else {
                                                            Ok(())
                                                        }
                                                    };
                                                    match res {
                                                        Ok(_) => {
                                                            let _ = save_registry_at(&default_registry_path(), &reg_sig.read());
                                                            on_message.call(format!("Switched artifact to build #{b_val}"));
                                                        }
                                                        Err(e) => on_message.call(e.to_string()),
                                                    }
                                                },
                                                "#{b}"
                                            }
                                        }
                                    }
                                }
                                if cached_builds.is_empty() {
                                    span { class: "text-xs text-zinc-500", "No cached builds yet." }
                                }
                            }

                            div { class: "flex flex-wrap items-center gap-2",
                                if let Some(prev) = &server.previous_build {
                                    Button {
                                        variant: ButtonVariant::Secondary,
                                        size: ButtonSize::Sm,
                                        disabled: is_running,
                                        onclick: move |_| {
                                            let res = {
                                                let mut reg = registry.write();
                                                if let Some(rec) = reg.get_server_mut(&id_rollback) {
                                                    rollback_server_build(rec, &cache_for_rb)
                                                } else {
                                                    Err(anyhow::anyhow!("Server not found"))
                                                }
                                            };
                                            match res {
                                                Ok(b) => {
                                                    let _ = save_registry_at(&default_registry_path(), &registry.read());
                                                    on_message.call(format!("Rolled back to build #{b}"));
                                                }
                                                Err(e) => on_message.call(e.to_string()),
                                            }
                                        },
                                        "Rollback to #{prev}"
                                    }
                                }
                                Button {
                                    variant: ButtonVariant::Outline,
                                    size: ButtonSize::Sm,
                                    disabled: is_running,
                                    onclick: move |_| {
                                        let res: anyhow::Result<ArtifactMode> = (|| {
                                            let mut reg = registry.write();
                                            if let Some(rec) = reg.get_server_mut(&id_mode) {
                                                let next = match rec.artifact_mode {
                                                    ArtifactMode::Shared => ArtifactMode::Isolated,
                                                    ArtifactMode::Isolated => ArtifactMode::Shared,
                                                };
                                                rec.artifact_mode = next;
                                                if next == ArtifactMode::Isolated {
                                                    if let Some(b) = rec.pinned_build.clone() {
                                                        copy_build_to_server_isolated(rec, &b, &cache_for_mode)?;
                                                    }
                                                }
                                                Ok(next)
                                            } else {
                                                Err(anyhow::anyhow!("Server not found"))
                                            }
                                        })();
                                        match res {
                                            Ok(next) => {
                                                let _ = save_registry_at(&default_registry_path(), &registry.read());
                                                on_message.call(format!("Artifact mode set to {}", next.label()));
                                            }
                                            Err(e) => on_message.call(e.to_string()),
                                        }
                                    },
                                    match server.artifact_mode {
                                        ArtifactMode::Shared => "Switch to Isolated Copy",
                                        ArtifactMode::Isolated => "Switch to Shared Cache",
                                    }
                                }
                            }
                        }
                    }
                }

                // Edit Profile & Metadata
                Card {
                    CardHeader { class: "pb-3",
                        CardTitle { class: "text-sm", "Profile & Notes" }
                    }
                    CardContent { class: "space-y-4",
                        div { class: "grid grid-cols-1 gap-4 md:grid-cols-3",
                            div { class: "space-y-1.5",
                                Label { "Display Name" }
                                Input { value: edit_name(), oninput: move |v| edit_name.set(v) }
                            }
                            div { class: "space-y-1.5",
                                Label { "Server Port" }
                                Input { value: edit_port(), oninput: move |v| edit_port.set(v) }
                            }
                            div { class: "space-y-1.5",
                                Label { "txAdmin Port" }
                                Input { value: edit_tx_port(), oninput: move |v| edit_tx_port.set(v) }
                            }
                        }
                        div { class: "space-y-1.5",
                            Label { "Tags (comma separated)" }
                            Input { value: edit_tags(), placeholder: "dev, rp, test", oninput: move |v| edit_tags.set(v) }
                        }
                        div { class: "space-y-1.5",
                            Label { "Developer Notes" }
                            Textarea { value: edit_notes(), rows: 2, oninput: move |v| edit_notes.set(v) }
                        }
                        div { class: "flex flex-wrap items-center justify-between gap-2 pt-2",
                            div { class: "flex flex-wrap gap-1.5",
                                for fw in Framework::all() {
                                    {
                                        let fw_val = *fw;
                                        let id_fw = server.id.clone();
                                        let mut reg_fw = registry;
                                        rsx! {
                                            Button {
                                                variant: if server.framework == fw_val { ButtonVariant::Secondary } else { ButtonVariant::Ghost },
                                                size: ButtonSize::Sm,
                                                onclick: move |_| {
                                                    if let Some(rec) = reg_fw.write().get_server_mut(&id_fw) {
                                                        rec.framework = fw_val;
                                                        rec.framework_override = true;
                                                    }
                                                    let _ = save_registry_at(&default_registry_path(), &reg_fw.read());
                                                },
                                                "{fw_val.label()}"
                                            }
                                        }
                                    }
                                }
                            }
                            div { class: "flex items-center gap-2",
                                Button {
                                    variant: ButtonVariant::Outline,
                                    size: ButtonSize::Sm,
                                    onclick: move |_| show_remove_confirm.set(true),
                                    "Remove Entry"
                                }
                                Button {
                                    variant: ButtonVariant::Default,
                                    size: ButtonSize::Sm,
                                    onclick: move |_| {
                                        if let Some(rec) = registry.write().get_server_mut(&id_save) {
                                            rec.name = edit_name().trim().to_string();
                                            rec.notes = edit_notes();
                                            rec.tags = edit_tags()
                                                .split(',')
                                                .map(|t| t.trim().to_string())
                                                .filter(|t| !t.is_empty())
                                                .collect();
                                            if let Ok(p) = edit_port().parse() {
                                                rec.server_port = p;
                                            }
                                            if let Ok(tp) = edit_tx_port().parse() {
                                                rec.txadmin_port = tp;
                                            }
                                        }
                                        let _ = save_registry_at(&default_registry_path(), &registry.read());
                                        on_message.call("Server profile updated.".to_string());
                                    },
                                    "Save Changes"
                                }
                            }
                        }
                    }
                }
            }

            // Confirm Restore Dialog
            Dialog {
                open: confirm_restore().is_some(),
                title: "Restore Database Backup".to_string(),
                description: Some("A safety pre-restore snapshot will be created automatically before restoring this backup into MySQL.".to_string()),
                on_close: move |_| confirm_restore.set(None),
                DialogFooter {
                    Button {
                        variant: ButtonVariant::Ghost,
                        onclick: move |_| confirm_restore.set(None),
                        "Cancel"
                    }
                    Button {
                        variant: ButtonVariant::Default,
                        onclick: move |_| {
                            if let Some(fname) = confirm_restore() {
                                confirm_restore.set(None);
                                let p = srv_path_for_restore.clone();
                                let xp = xampp_for_restore.clone();
                                on_message.call(format!("Restoring {fname}..."));
                                spawn(async move {
                                    let res = tokio::task::spawn_blocking(move || {
                                        let info = parse_server_cfg_file(&p)
                                            .and_then(|c| c.mysql)
                                            .ok_or_else(|| anyhow::anyhow!("No mysql_connection_string found"))?;
                                        restore_backup(&p, &xp, &info, &fname, is_running)
                                    })
                                    .await;
                                    match res {
                                        Ok(Ok(_)) => on_message.call("Database restored cleanly.".to_string()),
                                        Ok(Err(e)) => on_message.call(format!("Restore failed: {e}")),
                                        Err(e) => on_message.call(format!("Restore error: {e}")),
                                    }
                                });
                            }
                        },
                        "Restore Now"
                    }
                }
            }

            // Confirm Remove Dialog
            Dialog {
                open: show_remove_confirm(),
                title: "Remove Server from Registry".to_string(),
                description: Some("This removes the entry from registry.json only. All server files on disk remain completely untouched.".to_string()),
                on_close: move |_| show_remove_confirm.set(false),
                DialogFooter {
                    Button {
                        variant: ButtonVariant::Ghost,
                        onclick: move |_| show_remove_confirm.set(false),
                        "Cancel"
                    }
                    Button {
                        variant: ButtonVariant::Destructive,
                        onclick: move |_| {
                            registry.write().remove_server(&id_remove);
                            let _ = save_registry_at(&default_registry_path(), &registry.read());
                            show_remove_confirm.set(false);
                            on_message.call("Removed server from registry (files untouched).".to_string());
                            on_back.call(());
                        },
                        "Remove"
                    }
                }
            }
        }
    }
}
