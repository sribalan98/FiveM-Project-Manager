use crate::components::ui::{Badge, BadgeVariant, Button, ButtonSize, ButtonVariant};
use crate::core::xampp::{start_apache, start_mysql, stop_apache, stop_mysql, XamppStatus};
use dioxus::prelude::*;

#[component]
pub fn XamppBar(
    status: XamppStatus,
    on_refresh: EventHandler<()>,
    on_message: EventHandler<String>,
    on_open_settings: EventHandler<()>,
) -> Element {
    let mut apache_busy = use_signal(|| false);
    let mut mysql_busy = use_signal(|| false);

    let xampp_path = status.path.clone();

    if !status.installed {
        return rsx! {
            div { class: "flex items-center justify-between gap-3 rounded-lg border border-amber-500/30 bg-amber-500/10 px-4 py-2.5",
                div { class: "flex items-center gap-2 text-xs text-amber-200",
                    span { class: "h-2 w-2 rounded-full bg-amber-400" }
                    span { "XAMPP not found at '{status.path}'" }
                }
                Button {
                    variant: ButtonVariant::Outline,
                    size: ButtonSize::Sm,
                    onclick: move |_| on_open_settings.call(()),
                    "Configure Path"
                }
            }
        };
    }

    let apache_running = status.apache.running;
    let mysql_running = status.mysql.running;
    let path_a = xampp_path.clone();
    let path_m = xampp_path.clone();

    rsx! {
        div { class: "flex flex-wrap items-center justify-between gap-3 rounded-xl border border-zinc-800 bg-zinc-900/60 px-4 py-2.5",
            div { class: "flex flex-wrap items-center gap-4",
                div { class: "flex items-center gap-2",
                    span { class: "text-xs font-semibold uppercase tracking-wider text-zinc-400", "XAMPP" }
                }

                // Apache indicator + independent async Start/Stop
                div { class: "flex items-center gap-2",
                    Badge {
                        variant: if apache_running { BadgeVariant::Success } else { BadgeVariant::Secondary },
                        span {
                            class: if apache_running { "h-1.5 w-1.5 rounded-full bg-emerald-400" } else { "h-1.5 w-1.5 rounded-full bg-zinc-500" }
                        }
                        if apache_running {
                            if let Some(pid) = status.apache.pid {
                                "Apache :80 (PID {pid})"
                            } else {
                                "Apache :80"
                            }
                        } else {
                            "Apache stopped"
                        }
                    }
                    Button {
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Sm,
                        disabled: apache_busy(),
                        onclick: move |_| {
                            let stopping = apache_running;
                            let path_c = path_a.clone();
                            apache_busy.set(true);
                            on_message.call(if stopping {
                                "Stopping Apache...".to_string()
                            } else {
                                "Starting Apache...".to_string()
                            });
                            spawn(async move {
                                let res = tokio::task::spawn_blocking(move || {
                                    if stopping {
                                        stop_apache(&path_c)
                                    } else {
                                        start_apache(&path_c)
                                    }
                                })
                                .await;
                                apache_busy.set(false);
                                match res {
                                    Ok(Ok(_)) => on_message.call(if stopping {
                                        "Apache stopped.".to_string()
                                    } else {
                                        "Apache started.".to_string()
                                    }),
                                    Ok(Err(e)) => on_message.call(format!("Apache error: {e}")),
                                    Err(e) => on_message.call(format!("Apache task error: {e}")),
                                }
                                on_refresh.call(());
                            });
                        },
                        if apache_busy() {
                            if apache_running { "Stopping..." } else { "Starting..." }
                        } else if apache_running {
                            "Stop"
                        } else {
                            "Start"
                        }
                    }
                }

                // MySQL indicator + independent async Start/Stop
                div { class: "flex items-center gap-2",
                    Badge {
                        variant: if mysql_running { BadgeVariant::Success } else { BadgeVariant::Warning },
                        span {
                            class: if mysql_running { "h-1.5 w-1.5 rounded-full bg-emerald-400" } else { "h-1.5 w-1.5 rounded-full bg-amber-400" }
                        }
                        if mysql_running {
                            if let Some(pid) = status.mysql.pid {
                                "MySQL :3306 (PID {pid})"
                            } else {
                                "MySQL :3306"
                            }
                        } else {
                            "MySQL stopped"
                        }
                    }
                    Button {
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Sm,
                        disabled: mysql_busy(),
                        onclick: move |_| {
                            let stopping = mysql_running;
                            let path_c = path_m.clone();
                            mysql_busy.set(true);
                            on_message.call(if stopping {
                                "Stopping MySQL...".to_string()
                            } else {
                                "Starting MySQL...".to_string()
                            });
                            spawn(async move {
                                let res = tokio::task::spawn_blocking(move || {
                                    if stopping {
                                        stop_mysql(&path_c)
                                    } else {
                                        start_mysql(&path_c)
                                    }
                                })
                                .await;
                                mysql_busy.set(false);
                                match res {
                                    Ok(Ok(_)) => on_message.call(if stopping {
                                        "MySQL stopped.".to_string()
                                    } else {
                                        "MySQL started.".to_string()
                                    }),
                                    Ok(Err(e)) => on_message.call(format!("MySQL error: {e}")),
                                    Err(e) => on_message.call(format!("MySQL task error: {e}")),
                                }
                                on_refresh.call(());
                            });
                        },
                        if mysql_busy() {
                            if mysql_running { "Stopping..." } else { "Starting..." }
                        } else if mysql_running {
                            "Stop"
                        } else {
                            "Start"
                        }
                    }
                }
            }

            div { class: "flex items-center gap-2",
                Button {
                    variant: ButtonVariant::Outline,
                    size: ButtonSize::Sm,
                    onclick: move |_| {
                        let _ = open::that("http://localhost/phpmyadmin");
                    },
                    "phpMyAdmin"
                }
                Button {
                    variant: ButtonVariant::Ghost,
                    size: ButtonSize::Sm,
                    onclick: move |_| on_refresh.call(()),
                    "Refresh"
                }
            }
        }
    }
}
