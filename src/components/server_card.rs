use crate::components::ui::{Badge, BadgeVariant, Button, ButtonSize, ButtonVariant, Card, CardContent, CardFooter, CardHeader, CardTitle};
use crate::core::process::ServerState;
use crate::core::registry::{Framework, ServerRecord};
use crate::core::xampp::DbCheckStatus;
use dioxus::prelude::*;

fn framework_badge_variant(fw: Framework) -> BadgeVariant {
    match fw {
        Framework::QBCore => BadgeVariant::Info,
        Framework::Qbox => BadgeVariant::Default,
        Framework::ESX => BadgeVariant::Warning,
        Framework::OxCore => BadgeVariant::Success,
        Framework::Standalone => BadgeVariant::Secondary,
    }
}

#[component]
pub fn ServerCard(
    server: ServerRecord,
    state: ServerState,
    pid: Option<u32>,
    port_conflict_label: Option<String>,
    conflict_server_id: Option<String>,
    db_name: Option<String>,
    db_status: DbCheckStatus,
    on_start: EventHandler<String>,
    on_stop: EventHandler<String>,
    on_switch: EventHandler<(String, String)>, // (stop_id, start_id)
    on_open_overview: EventHandler<String>,
    on_open_manage: EventHandler<String>,
    on_open_txadmin: EventHandler<String>,
) -> Element {
    let is_running = state.is_active();
    let id_start = server.id.clone();
    let id_stop = server.id.clone();
    let id_overview = server.id.clone();
    let id_manage = server.id.clone();
    let id_tx = server.id.clone();
    let id_switch_target = server.id.clone();

    let state_variant = match state {
        ServerState::Running => BadgeVariant::Success,
        ServerState::Starting | ServerState::Stopping => BadgeVariant::Warning,
        ServerState::Crashed => BadgeVariant::Destructive,
        ServerState::Stopped => BadgeVariant::Secondary,
    };

    rsx! {
        Card { class: "flex flex-col justify-between transition-colors hover:border-orange-500/50 cursor-pointer",
            div {
                class: "flex-1",
                onclick: move |_| on_open_overview.call(id_overview.clone()),
                CardHeader { class: "pb-3",
                div { class: "flex items-start justify-between gap-2",
                    div { class: "min-w-0",
                        CardTitle { class: "truncate text-base", "{server.name}" }
                        p { class: "mt-1 truncate text-[11px] font-mono text-zinc-500", "{server.path}" }
                    }
                    Badge { variant: state_variant,
                        span {
                            class: match state {
                                ServerState::Running => "h-1.5 w-1.5 rounded-full bg-emerald-400",
                                ServerState::Starting | ServerState::Stopping => "h-1.5 w-1.5 rounded-full bg-amber-400",
                                ServerState::Crashed => "h-1.5 w-1.5 rounded-full bg-red-400",
                                ServerState::Stopped => "h-1.5 w-1.5 rounded-full bg-zinc-500",
                            }
                        }
                        if let Some(p) = pid {
                            "{state.label()} ({p})"
                        } else {
                            "{state.label()}"
                        }
                    }
                }

                div { class: "mt-2.5 flex flex-wrap items-center gap-1.5",
                    Badge { variant: framework_badge_variant(server.framework), "{server.framework.label()}" }
                    Badge { variant: BadgeVariant::Outline, ":{server.server_port}" }
                    if server.use_txadmin {
                        Badge { variant: BadgeVariant::Outline, "tx :{server.txadmin_port}" }
                    }
                    if let Some(build) = &server.pinned_build {
                        Badge { variant: BadgeVariant::Secondary, "FX #{build}" }
                    } else if crate::core::artifacts::detect_local_fxserver_exe(std::path::Path::new(&server.path)).is_some() {
                        Badge { variant: BadgeVariant::Info, "Local FX" }
                    } else {
                        Badge { variant: BadgeVariant::Warning, "No build" }
                    }
                    Badge { variant: BadgeVariant::Outline, "{server.artifact_mode.label()}" }
                }
            }

            CardContent { class: "space-y-2 pb-3",
                if let Some(conflict) = &port_conflict_label {
                    div { class: "rounded-md border border-amber-500/30 bg-amber-500/10 px-2.5 py-1.5 text-[11px] text-amber-300",
                        "{conflict}"
                    }
                }

                match &db_status {
                    DbCheckStatus::Missing => rsx! {
                        div { class: "flex items-center justify-between rounded-md border border-red-500/30 bg-red-500/10 px-2.5 py-1.5 text-[11px] text-red-300",
                            span {
                                if let Some(name) = &db_name {
                                    "DB '{name}' missing in MySQL"
                                } else {
                                    "Database missing in MySQL"
                                }
                            }
                            button {
                                r#type: "button",
                                class: "underline hover:text-red-200 cursor-pointer",
                                onclick: move |evt| {
                                    evt.stop_propagation();
                                    let _ = open::that("http://localhost/phpmyadmin");
                                },
                                "phpMyAdmin"
                            }
                        }
                    },
                    DbCheckStatus::MysqlStopped => rsx! {
                        div { class: "rounded-md border border-zinc-700 bg-zinc-900 px-2.5 py-1 text-[11px] text-zinc-400",
                            if let Some(name) = &db_name {
                                "DB: {name} (MySQL stopped)"
                            } else {
                                "MySQL stopped - DB check paused"
                            }
                        }
                    },
                    DbCheckStatus::Exists => rsx! {
                        div { class: "text-[11px] font-mono text-emerald-400/90",
                            if let Some(name) = &db_name {
                                "DB: {name} (verified)"
                            } else {
                                "Database verified in MySQL"
                            }
                        }
                    },
                    _ => rsx! {},
                }

                if !server.tags.is_empty() {
                    div { class: "flex flex-wrap gap-1",
                        for tag in &server.tags {
                            span { class: "rounded bg-zinc-800/80 px-1.5 py-0.5 text-[10px] text-zinc-400", "#{tag}" }
                        }
                    }
                }
            }
            }

            CardFooter { class: "flex flex-wrap items-center justify-between gap-2 border-t border-zinc-800/80 pt-3",
                div {
                    class: "flex items-center gap-1.5",
                    onclick: move |evt| evt.stop_propagation(),
                    if is_running {
                        Button {
                            variant: ButtonVariant::Destructive,
                            size: ButtonSize::Sm,
                            onclick: move |_| on_stop.call(id_stop.clone()),
                            "Stop"
                        }
                        if server.use_txadmin {
                            Button {
                                variant: ButtonVariant::Secondary,
                                size: ButtonSize::Sm,
                                onclick: move |_| on_open_txadmin.call(id_tx.clone()),
                                "txAdmin"
                            }
                        }
                    } else if let Some(stop_id) = conflict_server_id.clone() {
                        Button {
                            variant: ButtonVariant::Default,
                            size: ButtonSize::Sm,
                            onclick: move |_| on_switch.call((stop_id.clone(), id_switch_target.clone())),
                            "Switch"
                        }
                    } else {
                        Button {
                            variant: ButtonVariant::Default,
                            size: ButtonSize::Sm,
                            onclick: move |_| on_start.call(id_start.clone()),
                            "Start"
                        }
                    }
                }
                div {
                    onclick: move |evt| evt.stop_propagation(),
                    Button {
                        variant: ButtonVariant::Outline,
                        size: ButtonSize::Sm,
                        onclick: move |_| on_open_manage.call(id_manage.clone()),
                        "Manage"
                    }
                }
            }
        }
    }
}
