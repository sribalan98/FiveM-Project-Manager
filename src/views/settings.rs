use crate::components::ui::{Badge, BadgeVariant, Button, ButtonSize, ButtonVariant, Card, CardContent, CardDescription, CardHeader, CardTitle, Input, Label};
use crate::core::ports::{fix_port, is_wmic_installed, launch_install_wmic};
use crate::core::registry::{default_registry_path, save_registry_at, Registry};
use dioxus::prelude::*;

#[component]
pub fn SettingsView(
    registry: Signal<Registry>,
    on_message: EventHandler<String>,
    on_refresh_xampp: EventHandler<()>,
) -> Element {
    let current = registry.read().settings.clone();
    let mut xampp_path = use_signal(|| current.xampp_path);
    let mut cache_dir = use_signal(|| current.artifact_cache_dir);
    let mut scan_roots = use_signal(|| current.default_scan_roots.join("\n"));
    let mut default_sp = use_signal(|| current.default_server_port.to_string());
    let mut default_tp = use_signal(|| current.default_txadmin_port.to_string());
    let mut wmic_installed = use_signal(is_wmic_installed);

    let reg_path = default_registry_path();

    rsx! {
        div { class: "max-w-2xl space-y-5",
            div {
                h1 { class: "text-xl font-semibold tracking-tight text-zinc-50", "Settings" }
                p { class: "text-xs text-zinc-400",
                    "Registry stored at: {reg_path.display()}"
                }
            }

            Card {
                CardHeader {
                    CardTitle { "Environment Paths" }
                    CardDescription { "Configure local XAMPP, shared FXServer artifact cache, and default scan roots." }
                }
                CardContent { class: "space-y-4",
                    div { class: "space-y-1.5",
                        Label { "XAMPP Installation Path" }
                        div { class: "flex gap-2",
                            Input {
                                value: xampp_path(),
                                oninput: move |v| xampp_path.set(v),
                            }
                            Button {
                                variant: ButtonVariant::Outline,
                                onclick: move |_| {
                                    spawn(async move {
                                        if let Ok(Some(dir)) = tokio::task::spawn_blocking(|| {
                                            rfd::FileDialog::new().pick_folder()
                                        })
                                        .await
                                        {
                                            xampp_path.set(dir.to_string_lossy().to_string());
                                        }
                                    });
                                },
                                "Browse"
                            }
                        }
                    }

                    div { class: "space-y-1.5",
                        Label { "Central FXServer Artifact Cache" }
                        div { class: "flex gap-2",
                            Input {
                                value: cache_dir(),
                                oninput: move |v| cache_dir.set(v),
                            }
                            Button {
                                variant: ButtonVariant::Outline,
                                onclick: move |_| {
                                    spawn(async move {
                                        if let Ok(Some(dir)) = tokio::task::spawn_blocking(|| {
                                            rfd::FileDialog::new().pick_folder()
                                        })
                                        .await
                                        {
                                            cache_dir.set(dir.to_string_lossy().to_string());
                                        }
                                    });
                                },
                                "Browse"
                            }
                        }
                    }

                    div { class: "space-y-1.5",
                        Label { "Default Scan Roots (one per line)" }
                        textarea {
                            class: "flex w-full rounded-md border border-zinc-700 bg-zinc-950 px-3 py-2 text-sm text-zinc-100 font-mono focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-orange-500",
                            rows: 3,
                            value: "{scan_roots()}",
                            oninput: move |evt| scan_roots.set(evt.value()),
                        }
                    }

                    div { class: "grid grid-cols-2 gap-4",
                        div { class: "space-y-1.5",
                            Label { "Default Server Port" }
                            Input {
                                value: default_sp(),
                                oninput: move |v| default_sp.set(v),
                            }
                        }
                        div { class: "space-y-1.5",
                            Label { "Default txAdmin Port" }
                            Input {
                                value: default_tp(),
                                oninput: move |v| default_tp.set(v),
                            }
                        }
                    }

                    div { class: "flex justify-end pt-2",
                        Button {
                            variant: ButtonVariant::Default,
                            onclick: move |_| {
                                {
                                    let mut reg = registry.write();
                                    reg.settings.xampp_path = xampp_path().trim().to_string();
                                    reg.settings.artifact_cache_dir = cache_dir().trim().to_string();
                                    reg.settings.default_scan_roots = scan_roots()
                                        .lines()
                                        .map(|l| l.trim().to_string())
                                        .filter(|l| !l.is_empty())
                                        .collect();
                                    reg.settings.default_server_port = default_sp().parse().unwrap_or(30120);
                                    reg.settings.default_txadmin_port = default_tp().parse().unwrap_or(40120);
                                }
                                match save_registry_at(&default_registry_path(), &registry.read()) {
                                    Ok(_) => {
                                        on_refresh_xampp.call(());
                                        on_message.call("Settings saved.".to_string());
                                    }
                                    Err(e) => on_message.call(format!("Failed to save settings: {e}")),
                                }
                            },
                            "Save Settings"
                        }
                    }
                }
            }

            // Windows System Utilities
            Card {
                CardHeader {
                    CardTitle { "Windows System Utilities" }
                    CardDescription { "Install the official Microsoft WMIC optional capability (required by older FXServer / txAdmin scripts on Windows 11) or deep-release port 40120." }
                }
                CardContent { class: "space-y-3",
                    div { class: "flex flex-wrap items-center justify-between gap-3 rounded-lg border border-zinc-800 bg-zinc-950/70 px-3.5 py-2.5",
                        div { class: "flex items-center gap-2.5",
                            Badge {
                                variant: if wmic_installed() { BadgeVariant::Success } else { BadgeVariant::Warning },
                                if wmic_installed() { "Installed" } else { "Missing" }
                            }
                            div {
                                p { class: "text-xs font-medium text-zinc-100", "Microsoft WMIC Capability" }
                                p { class: "text-[11px] text-zinc-500", "Runs DISM /Online /Add-Capability /CapabilityName:WMIC~~~~ as Administrator." }
                            }
                        }
                        div { class: "flex items-center gap-2",
                            Button {
                                variant: ButtonVariant::Ghost,
                                size: ButtonSize::Sm,
                                onclick: move |_| wmic_installed.set(is_wmic_installed()),
                                "Recheck"
                            }
                            Button {
                                variant: ButtonVariant::Default,
                                size: ButtonSize::Sm,
                                onclick: move |_| {
                                    match launch_install_wmic() {
                                        Ok(_) => on_message.call("Requested Administrator prompt to install WMIC via DISM.".to_string()),
                                        Err(e) => on_message.call(format!("WMIC install error: {e}")),
                                    }
                                },
                                "Install WMIC"
                            }
                        }
                    }

                    div { class: "flex flex-wrap items-center justify-between gap-3 rounded-lg border border-zinc-800 bg-zinc-950/70 px-3.5 py-2.5",
                        div {
                            p { class: "text-xs font-medium text-zinc-100", "Port 40120 Deep Cleaner" }
                            p { class: "text-[11px] text-zinc-500", "Terminates lingering FXServer.exe processes and frees port 40120." }
                        }
                        Button {
                            variant: ButtonVariant::Outline,
                            size: ButtonSize::Sm,
                            onclick: move |_| {
                                let port = registry.read().settings.default_txadmin_port;
                                on_message.call(format!("Clearing port {port}..."));
                                spawn(async move {
                                    match tokio::task::spawn_blocking(move || fix_port(port)).await {
                                        Ok(Ok(msg)) => on_message.call(msg),
                                        Ok(Err(e)) => on_message.call(format!("Fix port failed: {e}")),
                                        Err(e) => on_message.call(format!("Fix port error: {e}")),
                                    }
                                });
                            },
                            "Fix Port 40120"
                        }
                    }
                }
            }
        }
    }
}
