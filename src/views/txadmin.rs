use crate::components::ui::{Badge, BadgeVariant, Button, ButtonSize, ButtonVariant};
use crate::core::ports::is_tcp_port_open;
use crate::core::process::ProcessManager;
use crate::core::registry::Registry;
use dioxus::prelude::*;
use regex::Regex;
use std::path::PathBuf;
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Opens txAdmin in a standalone first-party app window (no address bar/tabs)
/// so SameSite=Lax session cookies and Cfx.re OAuth login work seamlessly.
fn open_native_txadmin_window(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let candidates = [
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
        ];
        for exe in candidates {
            if std::path::Path::new(exe).is_file() {
                let mut cmd = Command::new(exe);
                cmd.arg(format!("--app={url}"))
                    .arg("--window-size=1280,840");
                cmd.creation_flags(CREATE_NO_WINDOW);
                if cmd.spawn().is_ok() {
                    return;
                }
            }
        }
    }
    let _ = open::that(url);
}

fn extract_txadmin_pin(logs: &[crate::core::process::LogLine]) -> Option<String> {
    let re = Regex::new(r"(?i)\b(\d{4})\b").ok()?;
    for line in logs.iter().rev() {
        let lower = line.text.to_lowercase();
        if lower.contains("pin") || line.text.contains("┃") {
            if let Some(cap) = re.captures(&line.text) {
                if let Some(m) = cap.get(1) {
                    return Some(m.as_str().to_string());
                }
            }
        }
    }
    None
}

#[component]
pub fn TxAdminView(
    selected_server_id: Option<String>,
    fullscreen: bool,
    on_toggle_fullscreen: EventHandler<()>,
    registry: Signal<Registry>,
    process_mgr: ProcessManager,
    tick: Signal<u64>,
    on_message: EventHandler<String>,
) -> Element {
    let _ = tick();
    let mut reload_nonce = use_signal(|| 0u64);

    let reg = registry.read().clone();
    let target = selected_server_id
        .as_deref()
        .and_then(|id| reg.get_server(id))
        .or_else(|| {
            reg.servers
                .iter()
                .find(|s| s.use_txadmin && process_mgr.get_state(&s.id).is_active())
        })
        .or_else(|| reg.servers.iter().find(|s| s.use_txadmin))
        .cloned();

    let port = target
        .as_ref()
        .map(|s| s.txadmin_port)
        .unwrap_or(reg.settings.default_txadmin_port);
    let url = format!("http://localhost:{port}");
    let url_open = url.clone();
    let url_native = url.clone();
    let mut reachable_sig = use_signal(|| false);
    use_effect(move || {
        let _ = tick();
        spawn(async move {
            let ok = tokio::task::spawn_blocking(move || is_tcp_port_open(port))
                .await
                .unwrap_or(false);
            if reachable_sig() != ok {
                reachable_sig.set(ok);
            }
        });
    });
    let reachable = reachable_sig();
    let cache_dir = PathBuf::from(&reg.settings.artifact_cache_dir);
    let detected_pin = target
        .as_ref()
        .and_then(|s| extract_txadmin_pin(&process_mgr.get_logs(&s.id)));

    let height_cls = if fullscreen {
        "flex h-screen flex-col gap-2 p-2"
    } else {
        "flex h-[calc(100vh-4rem)] flex-col gap-3"
    };

    rsx! {
        div { class: "{height_cls}",
            div { class: "flex flex-wrap items-center justify-between gap-2 rounded-xl border border-zinc-800 bg-zinc-900/70 px-4 py-2.5",
                div { class: "flex items-center gap-3",
                    span { class: "text-sm font-semibold text-zinc-100", "txAdmin Web" }
                    Badge {
                        variant: if reachable { BadgeVariant::Success } else { BadgeVariant::Secondary },
                        if reachable { "Online ({url})" } else { "Waiting on :{port}" }
                    }
                    if let Some(srv) = &target {
                        Badge { variant: BadgeVariant::Outline, "{srv.name}" }
                    }
                    if let Some(pin) = &detected_pin {
                        Badge { variant: BadgeVariant::Warning, class: "font-mono selectable", "PIN: {pin}" }
                    }
                }
                div { class: "flex items-center gap-2",
                    Button {
                        variant: ButtonVariant::Default,
                        size: ButtonSize::Sm,
                        onclick: move |_| open_native_txadmin_window(&url_native),
                        "Native Window"
                    }
                    Button {
                        variant: ButtonVariant::Outline,
                        size: ButtonSize::Sm,
                        onclick: move |_| on_toggle_fullscreen.call(()),
                        if fullscreen { "Exit Fullscreen" } else { "Fullscreen" }
                    }
                    Button {
                        variant: ButtonVariant::Outline,
                        size: ButtonSize::Sm,
                        onclick: move |_| reload_nonce.set(reload_nonce() + 1),
                        "Reload"
                    }
                    Button {
                        variant: ButtonVariant::Secondary,
                        size: ButtonSize::Sm,
                        onclick: move |_| {
                            let _ = open::that(&url_open);
                        },
                        "Open in Browser"
                    }
                }
            }

            if reachable {
                iframe {
                    key: "{url}-{reload_nonce()}",
                    src: "http://localhost:{port}",
                    class: "flex-1 w-full rounded-xl border border-zinc-800 bg-zinc-950",
                }
            } else {
                div { class: "flex flex-1 flex-col items-center justify-center rounded-xl border border-dashed border-zinc-800 bg-zinc-900/30 p-8 text-center",
                    p { class: "text-sm font-medium text-zinc-200",
                        "txAdmin is not listening on port :{port}"
                    }
                    p { class: "mt-1 max-w-md text-xs text-zinc-500",
                        "Start a server with txAdmin enabled and its web interface will load right here inside the app."
                    }
                    if let Some(srv) = target {
                        {
                            let srv_start = srv.clone();
                            rsx! {
                                div { class: "mt-4",
                                    Button {
                                        variant: ButtonVariant::Default,
                                        onclick: move |_| {
                                            match process_mgr.start_server(&srv_start, &cache_dir) {
                                                Ok(p) => on_message.call(format!("Starting '{}' (PID {p})...", srv_start.name)),
                                                Err(e) => on_message.call(format!("Start failed: {e}")),
                                            }
                                        },
                                        "Start {srv.name}"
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
