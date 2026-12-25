use crate::components::server_card::ServerCard;
use crate::components::ui::{Button, ButtonSize, ButtonVariant, Input};
use crate::components::xampp_bar::XamppBar;
use crate::core::config::parse_server_cfg_file;
use crate::core::ports::{detect_conflicts, PortConflict};
use crate::core::process::ProcessManager;
use crate::core::registry::{Framework, Registry};
use crate::core::xampp::{check_database_exists, DbCheckStatus, XamppStatus};
use dioxus::prelude::*;
use std::collections::HashMap;
use std::path::Path;

#[component]
pub fn DashboardView(
    registry: Signal<Registry>,
    process_mgr: ProcessManager,
    xampp_status: Signal<XamppStatus>,
    tick: Signal<u64>,
    on_refresh_xampp: EventHandler<()>,
    on_message: EventHandler<String>,
    on_open_create: EventHandler<()>,
    on_open_overview: EventHandler<String>,
    on_open_manage: EventHandler<String>,
    on_open_txadmin: EventHandler<String>,
    on_open_settings: EventHandler<()>,
) -> Element {
    let mut search = use_signal(String::new);
    let mut fw_filter = use_signal(|| Option::<Framework>::None);
    let mut db_statuses = use_signal(HashMap::<String, (Option<String>, DbCheckStatus)>::new);
    let mut port_conflicts = use_signal(HashMap::<String, Vec<PortConflict>>::new);

    // Subscribe to polling tick for live status
    let current_tick = tick();
    let reg = registry.read().clone();
    let xampp = xampp_status.read().clone();

    let running_meta: Vec<(String, String, u16, u16, bool)> = reg
        .servers
        .iter()
        .filter(|s| process_mgr.get_state(&s.id).is_active())
        .map(|s| {
            (
                s.id.clone(),
                s.name.clone(),
                s.server_port,
                s.txadmin_port,
                s.use_txadmin,
            )
        })
        .collect();

    // Refresh port conflicts OFF the UI thread (avoids 120ms TCP timeout stalls during drag)
    let pm_for_conflicts = process_mgr.clone();
    let running_for_conflicts = running_meta.clone();
    use_effect(move || {
        let t = tick();
        let should_run = t == 0 || t % 2 == 0;
        if !should_run {
            return;
        }
        let servers = registry.read().servers.clone();
        let active_ids: Vec<String> = servers
            .iter()
            .filter(|s| pm_for_conflicts.get_state(&s.id).is_active())
            .map(|s| s.id.clone())
            .collect();
        let meta = running_for_conflicts.clone();
        spawn(async move {
            let map = tokio::task::spawn_blocking(move || {
                let mut out = HashMap::new();
                for srv in &servers {
                    if active_ids.contains(&srv.id) {
                        continue;
                    }
                    let conflicts = detect_conflicts(
                        &srv.id,
                        srv.server_port,
                        srv.txadmin_port,
                        srv.use_txadmin,
                        &meta,
                    );
                    if !conflicts.is_empty() {
                        out.insert(srv.id.clone(), conflicts);
                    }
                }
                out
            })
            .await
            .unwrap_or_default();
            port_conflicts.set(map);
        });
    });

    // Refresh DB name + existence checks OFF the UI thread (every ~10s, never blocking window drag)
    use_effect(move || {
        let should_run = current_tick == 0 || current_tick % 5 == 0;
        if !should_run {
            return;
        }
        let servers = registry.read().servers.clone();
        let x_snap = xampp_status.read().clone();
        spawn(async move {
            let map = tokio::task::spawn_blocking(move || {
                let mut out = HashMap::new();
                for srv in &servers {
                    let entry = match parse_server_cfg_file(Path::new(&srv.path))
                        .and_then(|c| c.mysql)
                    {
                        Some(mysql_info) if x_snap.mysql.running => {
                            let name = Some(mysql_info.database.clone());
                            let st = check_database_exists(&x_snap.path, &mysql_info);
                            (name, st)
                        }
                        Some(mysql_info) => {
                            (Some(mysql_info.database), DbCheckStatus::MysqlStopped)
                        }
                        None => (None, DbCheckStatus::NoConfig),
                    };
                    out.insert(srv.id.clone(), entry);
                }
                out
            })
            .await
            .unwrap_or_default();
            db_statuses.set(map);
        });
    });

    let query = search().trim().to_lowercase();
    let selected_fw = fw_filter();

    let filtered: Vec<_> = reg
        .servers
        .iter()
        .filter(|s| {
            if let Some(fw) = selected_fw {
                if s.framework != fw {
                    return false;
                }
            }
            if query.is_empty() {
                return true;
            }
            s.name.to_lowercase().contains(&query)
                || s.path.to_lowercase().contains(&query)
                || s.framework.label().to_lowercase().contains(&query)
                || s.tags.iter().any(|t| t.to_lowercase().contains(&query))
        })
        .cloned()
        .collect();

    let running_count = running_meta.len();
    let total_count = reg.servers.len();
    let cache_dir = std::path::PathBuf::from(&reg.settings.artifact_cache_dir);

    let pm_start = process_mgr.clone();
    let pm_stop = process_mgr.clone();
    let pm_switch = process_mgr.clone();

    rsx! {
        div { class: "space-y-5",
            // Header
            div { class: "flex flex-wrap items-center justify-between gap-3",
                div {
                    h1 { class: "text-xl font-semibold tracking-tight text-zinc-50", "Servers" }
                    p { class: "text-xs text-zinc-400",
                        "{total_count} registered  |  {running_count} running"
                    }
                }
                div { class: "flex items-center gap-2",
                    Button {
                        variant: ButtonVariant::Default,
                        size: ButtonSize::Default,
                        onclick: move |_| on_open_create.call(()),
                        "+ New / Scan Server"
                    }
                }
            }

            // XAMPP bar
            XamppBar {
                status: xampp.clone(),
                on_refresh: on_refresh_xampp,
                on_message,
                on_open_settings,
            }

            // Filter bar
            div { class: "flex flex-wrap items-center gap-2",
                div { class: "w-64",
                    Input {
                        value: search(),
                        placeholder: "Filter by name, path, tag...",
                        oninput: move |v| search.set(v),
                    }
                }
                Button {
                    variant: if selected_fw.is_none() { ButtonVariant::Secondary } else { ButtonVariant::Ghost },
                    size: ButtonSize::Sm,
                    onclick: move |_| fw_filter.set(None),
                    "All"
                }
                for fw in Framework::all() {
                    {
                        let fw_val = *fw;
                        rsx! {
                            Button {
                                variant: if selected_fw == Some(fw_val) { ButtonVariant::Secondary } else { ButtonVariant::Ghost },
                                size: ButtonSize::Sm,
                                onclick: move |_| fw_filter.set(Some(fw_val)),
                                "{fw_val.label()}"
                            }
                        }
                    }
                }
            }

            // Empty state or server grid
            if filtered.is_empty() {
                div { class: "flex flex-col items-center justify-center rounded-xl border border-dashed border-zinc-800 bg-zinc-900/30 py-14 text-center",
                    p { class: "text-sm font-medium text-zinc-300",
                        if total_count == 0 {
                            "No FiveM servers registered yet"
                        } else {
                            "No servers match your filter"
                        }
                    }
                    p { class: "mt-1 max-w-md text-xs text-zinc-500",
                        if total_count == 0 {
                            "Scan your existing server folders or create a brand-new server with your preferred framework and FXServer build."
                        } else {
                            "Try clearing the search query or framework filter."
                        }
                    }
                    if total_count == 0 {
                        div { class: "mt-4",
                            Button {
                                variant: ButtonVariant::Default,
                                onclick: move |_| on_open_create.call(()),
                                "Add Your First Server"
                            }
                        }
                    }
                }
            } else {
                div { class: "grid grid-cols-1 gap-4 lg:grid-cols-2 xl:grid-cols-3",
                    for srv in filtered {
                        {
                            let state = process_mgr.get_state(&srv.id);
                            let pid = process_mgr.get_pid(&srv.id);
                            let conflicts = if state.is_active() {
                                Vec::new()
                            } else {
                                port_conflicts
                                    .read()
                                    .get(&srv.id)
                                    .cloned()
                                    .unwrap_or_default()
                            };
                            let conflict_label = conflicts.first().map(|c| c.label.clone());
                            let conflict_server_id = conflicts
                                .first()
                                .and_then(|c| c.occupied_by_server_id.clone());

                            let (db_name, db_status) = db_statuses
                                .read()
                                .get(&srv.id)
                                .cloned()
                                .unwrap_or((None, DbCheckStatus::NoConfig));

                            let cache_for_start = cache_dir.clone();
                            let cache_for_switch = cache_dir.clone();
                            let pm_s = pm_start.clone();
                            let pm_st = pm_stop.clone();
                            let pm_sw = pm_switch.clone();
                            let mut reg_for_start = registry;
                            let mut reg_for_switch = registry;

                            rsx! {
                                ServerCard {
                                    key: "{srv.id}",
                                    server: srv,
                                    state,
                                    pid,
                                    port_conflict_label: conflict_label,
                                    conflict_server_id,
                                    db_name,
                                    db_status,
                                    on_start: move |id: String| {
                                        let target = reg_for_start.read().get_server(&id).cloned();
                                        if let Some(s) = target {
                                            match pm_s.start_server(&s, &cache_for_start) {
                                                Ok(p) => {
                                                    if let Some(rec) = reg_for_start.write().get_server_mut(&id) {
                                                        rec.last_started_at = Some(chrono::Utc::now());
                                                    }
                                                    let _ = crate::core::registry::save_registry_at(
                                                        &crate::core::registry::default_registry_path(),
                                                        &reg_for_start.read(),
                                                    );
                                                    on_message.call(format!("Started '{}' (PID {p})", s.name));
                                                }
                                                Err(e) => on_message.call(format!("Start failed: {e}")),
                                            }
                                        }
                                    },
                                    on_stop: move |id: String| {
                                        match pm_st.stop_server(&id) {
                                            Ok(_) => on_message.call("Server stopped.".to_string()),
                                            Err(e) => on_message.call(format!("Stop failed: {e}")),
                                        }
                                    },
                                    on_switch: move |(stop_id, start_id): (String, String)| {
                                        let reg_snap = reg_for_switch.read().clone();
                                        let stop_srv = reg_snap.get_server(&stop_id).cloned();
                                        let start_srv = reg_snap.get_server(&start_id).cloned();
                                        if let (Some(a), Some(b)) = (stop_srv, start_srv) {
                                            match pm_sw.switch_server(&a, &b, &cache_for_switch) {
                                                Ok(p) => {
                                                    if let Some(rec) = reg_for_switch.write().get_server_mut(&start_id) {
                                                        rec.last_started_at = Some(chrono::Utc::now());
                                                    }
                                                    let _ = crate::core::registry::save_registry_at(
                                                        &crate::core::registry::default_registry_path(),
                                                        &reg_for_switch.read(),
                                                    );
                                                    on_message.call(format!("Switched from '{}' to '{}' (PID {p})", a.name, b.name));
                                                }
                                                Err(e) => on_message.call(format!("Switch failed: {e}")),
                                            }
                                        }
                                    },
                                    on_open_overview,
                                    on_open_manage,
                                    on_open_txadmin,
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
