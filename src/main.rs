#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod components;
mod core;
mod views;

use crate::core::ports::fix_port;
use crate::core::process::ProcessManager;
use crate::core::registry::{
    default_registry_path, load_registry_at, portable_data_dir, save_registry_at, Registry,
};
use crate::core::scanner::sync_server_from_txdata;
use crate::core::xampp::check_xampp_status;
use crate::views::artifacts::ArtifactsView;
use crate::views::create_server::CreateServerView;
use crate::views::dashboard::DashboardView;
use crate::views::server_detail::{DetailTab, ServerDetailView};
use crate::views::settings::SettingsView;
use crate::views::txadmin::TxAdminView;
use dioxus::desktop::{Config, WindowBuilder};
use dioxus::prelude::*;
use std::time::Duration;

const APP_CSS: &str = include_str!("../assets/tailwind.css");

#[derive(Clone, PartialEq)]
enum Route {
    Dashboard,
    CreateServer,
    ServerDetail { id: String, tab: DetailTab },
    Artifacts,
    TxAdmin(Option<String>),
    Settings,
}

fn main() {
    let window = WindowBuilder::new()
        .with_title("FiveM Project Manager")
        .with_decorations(false)
        .with_inner_size(dioxus::desktop::LogicalSize::new(1280.0, 820.0));

    let mut cfg = Config::new().with_window(window).with_menu(None);
    if let Some(data_dir) = portable_data_dir() {
        let wv2_dir = data_dir.join("webview2");
        let _ = std::fs::create_dir_all(&wv2_dir);
        cfg = cfg.with_data_directory(wv2_dir);
    }
    dioxus::LaunchBuilder::desktop().with_cfg(cfg).launch(App);
}

/// Initiates native Win32 caption dragging with properly packed screen coordinates.
/// Bypasses tao 0.34.8's `drag_window()` bug that passes a stack pointer to `PostMessageW`.
#[cfg(target_os = "windows")]
fn begin_window_drag() {
    use dioxus::desktop::tao::platform::windows::WindowExtWindows;

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetCursorPos(lp_point: *mut Point) -> i32;
        fn ReleaseCapture() -> i32;
        fn PostMessageW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> i32;
    }

    const WM_NCLBUTTONDOWN: u32 = 0x00A1;
    const HTCAPTION: usize = 2;

    let win = dioxus::desktop::window();
    if win.window.fullscreen().is_some() {
        return;
    }
    let hwnd = win.window.hwnd();
    if hwnd == 0 {
        return;
    }
    let mut pos = Point { x: 0, y: 0 };
    unsafe {
        if GetCursorPos(&mut pos) != 0 {
            let packed = ((pos.y as i16 as u16 as u32) << 16) | (pos.x as i16 as u16 as u32);
            ReleaseCapture();
            PostMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION, packed as isize);
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn begin_window_drag() {
    dioxus::desktop::window().drag();
}

#[component]
fn App() -> Element {
    let reg_outcome = use_hook(|| match load_registry_at(&default_registry_path()) {
        Ok(o) => (o.registry, o.recovered_from_backup),
        Err(_) => (Registry::default(), false),
    });

    let mut registry = use_signal(move || reg_outcome.0.clone());
    let process_mgr = use_hook(ProcessManager::new);
    let initial_xampp = use_hook(|| check_xampp_status(&registry.read().settings.xampp_path));
    let mut xampp_status = use_signal(move || initial_xampp.clone());
    let mut route = use_signal(|| Route::Dashboard);
    let mut tx_fullscreen = use_signal(|| false);
    let mut toast = use_signal(|| {
        if reg_outcome.1 {
            Some("Recovered registry.json from backup.".to_string())
        } else {
            None
        }
    });
    let mut tick = use_signal(|| 0u64);

    // Background polling loop for process, XAMPP status & txAdmin browser deployment auto-sync
    use_effect(move || {
        spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(2)).await;
                let t = tick() + 1;
                tick.set(t);

                // Every 4s, watch txData folders off the UI thread so window dragging never stalls
                if t % 2 == 0 {
                    let snapshot = registry.read().servers.clone();
                    if let Ok((updated, msgs)) = tokio::task::spawn_blocking(move || {
                        let mut changed = Vec::new();
                        let mut messages = Vec::new();
                        for mut srv in snapshot {
                            if srv.use_txadmin {
                                if let Some(msg) = sync_server_from_txdata(&mut srv) {
                                    changed.push(srv);
                                    messages.push(msg);
                                }
                            }
                        }
                        (changed, messages)
                    })
                    .await
                    {
                        if !updated.is_empty() {
                            let reg_to_save = {
                                let mut reg = registry.write();
                                for srv in updated {
                                    if let Some(existing) =
                                        reg.servers.iter_mut().find(|s| s.id == srv.id)
                                    {
                                        *existing = srv;
                                    }
                                }
                                reg.clone()
                            };
                            let _ = tokio::task::spawn_blocking(move || {
                                save_registry_at(&default_registry_path(), &reg_to_save)
                            })
                            .await;
                            if let Some(m) = msgs.into_iter().last() {
                                toast.set(Some(m));
                            }
                        }
                    }
                }

                let x_path = registry.read().settings.xampp_path.clone();
                if t % 3 == 0 {
                    let status = tokio::task::spawn_blocking(move || check_xampp_status(&x_path))
                        .await
                        .ok();
                    if let Some(s) = status {
                        xampp_status.set(s);
                    }
                }
            }
        });
    });

    let refresh_xampp = move |_| {
        let x_path = registry.read().settings.xampp_path.clone();
        spawn(async move {
            if let Ok(s) = tokio::task::spawn_blocking(move || check_xampp_status(&x_path)).await {
                xampp_status.set(s);
            }
        });
    };

    let show_message = move |msg: String| {
        toast.set(Some(msg));
    };

    let active_route = route();
    let is_tx_fullscreen = matches!(active_route, Route::TxAdmin(_)) && tx_fullscreen();

    rsx! {
        style { "{APP_CSS}" }

        div { class: "flex h-screen w-screen flex-col overflow-hidden bg-zinc-950 text-zinc-100",
            // macOS-style top header bar (draggable, traffic-light window controls)
            header {
                style: "height: 36px; background: #0c0c0f;",
                class: "flex shrink-0 select-none items-center justify-between border-b border-zinc-800/80 px-3",
                onmousedown: move |evt| {
                    if evt.trigger_button() == Some(dioxus::html::input_data::MouseButton::Primary) {
                        evt.prevent_default();
                        begin_window_drag();
                    }
                },
                ondoubleclick: move |_| {
                    dioxus::desktop::window().toggle_maximized();
                },
                // Traffic light buttons (Close / Minimize / Maximize)
                div {
                    class: "flex items-center gap-2",
                    onmousedown: move |evt| evt.stop_propagation(),
                    button {
                        r#type: "button",
                        title: "Close",
                        style: "width: 12px; height: 12px; background-color: #ff5f57; border-radius: 9999px; border: 1px solid rgba(0,0,0,0.2);",
                        class: "hover:brightness-110 transition-all cursor-pointer",
                        onclick: move |_| dioxus::desktop::window().close(),
                    }
                    button {
                        r#type: "button",
                        title: "Minimize",
                        style: "width: 12px; height: 12px; background-color: #febc2e; border-radius: 9999px; border: 1px solid rgba(0,0,0,0.2);",
                        class: "hover:brightness-110 transition-all cursor-pointer",
                        onclick: move |_| dioxus::desktop::window().set_minimized(true),
                    }
                    button {
                        r#type: "button",
                        title: "Maximize / Restore",
                        style: "width: 12px; height: 12px; background-color: #28c840; border-radius: 9999px; border: 1px solid rgba(0,0,0,0.2);",
                        class: "hover:brightness-110 transition-all cursor-pointer",
                        onclick: move |_| {
                            let win = dioxus::desktop::window();
                            win.set_maximized(!win.is_maximized());
                        },
                    }
                }

                // Centered title
                div { class: "pointer-events-none flex items-center gap-2 text-xs font-medium text-zinc-300",
                    span {
                        style: "width: 7px; height: 7px; background-color: #f97316; border-radius: 9999px;",
                    }
                    span { "FiveM Project Manager" }
                }

                // Right spacer keeps title dead-center
                div { style: "width: 52px;" }
            }

            div { class: "flex flex-1 overflow-hidden",
            // Sidebar (hidden in txAdmin Fullscreen mode)
            if !is_tx_fullscreen {
                aside { class: "flex w-56 shrink-0 flex-col border-r border-zinc-800/90 bg-zinc-950 p-3",
                    div { class: "mb-6 px-2 pt-1",
                        p { class: "truncate text-sm font-semibold text-zinc-100", "FiveM Manager" }
                        p { class: "text-[10px] text-zinc-500", "Rust Desktop Edition" }
                    }

                    nav { class: "flex-1 space-y-1",
                        SidebarItem {
                            label: "Servers",
                            active: matches!(active_route, Route::Dashboard | Route::ServerDetail { .. }),
                            onclick: move |_| route.set(Route::Dashboard),
                        }
                        SidebarItem {
                            label: "New / Scan",
                            active: matches!(active_route, Route::CreateServer),
                            onclick: move |_| route.set(Route::CreateServer),
                        }
                        SidebarItem {
                            label: "FXServer Artifacts",
                            active: matches!(active_route, Route::Artifacts),
                            onclick: move |_| route.set(Route::Artifacts),
                        }
                        SidebarItem {
                            label: "txAdmin Web",
                            active: matches!(active_route, Route::TxAdmin(_)),
                            onclick: move |_| route.set(Route::TxAdmin(None)),
                        }
                        SidebarItem {
                            label: "Settings",
                            active: matches!(active_route, Route::Settings),
                            onclick: move |_| route.set(Route::Settings),
                        }
                    }

                    // Bottom utilities + XAMPP summary
                    div { class: "space-y-2",
                        button {
                            r#type: "button",
                            class: "flex w-full items-center justify-center rounded-md border border-amber-500/30 bg-amber-500/10 px-3 py-1.5 text-[11px] font-medium text-amber-300 hover:bg-amber-500/20 cursor-pointer",
                            onclick: move |_| {
                                let port = registry.read().settings.default_txadmin_port;
                                toast.set(Some(format!("Clearing port {port} and lingering FXServer processes...")));
                                spawn(async move {
                                    match tokio::task::spawn_blocking(move || fix_port(port)).await {
                                        Ok(Ok(msg)) => toast.set(Some(msg)),
                                        Ok(Err(e)) => toast.set(Some(format!("Fix port failed: {e}"))),
                                        Err(e) => toast.set(Some(format!("Fix port error: {e}"))),
                                    }
                                });
                            },
                            "Fix Port 40120"
                        }

                        div { class: "rounded-lg border border-zinc-800/80 bg-zinc-900/50 p-2.5 text-[11px] text-zinc-400",
                            div { class: "flex items-center justify-between",
                                span { "Apache" }
                                span {
                                    class: if xampp_status.read().apache.running { "text-emerald-400" } else { "text-zinc-500" },
                                    if xampp_status.read().apache.running { "ON" } else { "OFF" }
                                }
                            }
                            div { class: "mt-1 flex items-center justify-between",
                                span { "MySQL" }
                                span {
                                    class: if xampp_status.read().mysql.running { "text-emerald-400" } else { "text-amber-400" },
                                    if xampp_status.read().mysql.running { "ON" } else { "OFF" }
                                }
                            }
                        }
                    }
                }
            }

            // Main content area
            main {
                class: if is_tx_fullscreen { "relative flex-1 overflow-hidden p-0" } else { "relative flex-1 overflow-y-auto p-6" },
                if !is_tx_fullscreen {
                    if let Some(msg) = toast() {
                        div { class: "mb-4 flex items-center justify-between rounded-lg border border-zinc-700 bg-zinc-900 px-4 py-2 text-xs text-zinc-100 shadow-lg",
                            span { "{msg}" }
                            button {
                                r#type: "button",
                                class: "ml-4 text-zinc-400 hover:text-zinc-100 cursor-pointer",
                                onclick: move |_| toast.set(None),
                                "x"
                            }
                        }
                    }
                }

                match active_route {
                    Route::Dashboard => rsx! {
                        DashboardView {
                            registry,
                            process_mgr: process_mgr.clone(),
                            xampp_status,
                            tick,
                            on_refresh_xampp: refresh_xampp,
                            on_message: show_message,
                            on_open_create: move |_| route.set(Route::CreateServer),
                            on_open_overview: move |id| route.set(Route::ServerDetail { id, tab: DetailTab::Overview }),
                            on_open_manage: move |id| route.set(Route::ServerDetail { id, tab: DetailTab::Manage }),
                            on_open_txadmin: move |id| route.set(Route::TxAdmin(Some(id))),
                            on_open_settings: move |_| route.set(Route::Settings),
                        }
                    },
                    Route::CreateServer => rsx! {
                        CreateServerView {
                            registry,
                            process_mgr: process_mgr.clone(),
                            on_done: move |_| route.set(Route::Dashboard),
                            on_open_txadmin: move |id| route.set(Route::TxAdmin(Some(id))),
                            on_message: show_message,
                        }
                    },
                    Route::ServerDetail { id, tab } => rsx! {
                        ServerDetailView {
                            server_id: id,
                            initial_tab: tab,
                            registry,
                            process_mgr: process_mgr.clone(),
                            xampp_status,
                            tick,
                            on_back: move |_| route.set(Route::Dashboard),
                            on_open_txadmin: move |id| route.set(Route::TxAdmin(Some(id))),
                            on_message: show_message,
                        }
                    },
                    Route::Artifacts => rsx! {
                        ArtifactsView {
                            registry,
                            on_message: show_message,
                        }
                    },
                    Route::TxAdmin(selected) => rsx! {
                        TxAdminView {
                            selected_server_id: selected,
                            fullscreen: tx_fullscreen(),
                            on_toggle_fullscreen: move |_| tx_fullscreen.set(!tx_fullscreen()),
                            registry,
                            process_mgr: process_mgr.clone(),
                            tick,
                            on_message: show_message,
                        }
                    },
                    Route::Settings => rsx! {
                        SettingsView {
                            registry,
                            on_message: show_message,
                            on_refresh_xampp: refresh_xampp,
                        }
                    },
                }
            }
            }
        }
    }
}

#[component]
fn SidebarItem(
    label: String,
    active: bool,
    onclick: EventHandler<MouseEvent>,
) -> Element {
    let cls = if active {
        "flex w-full items-center rounded-md bg-zinc-800 px-3 py-2 text-xs font-medium text-zinc-50 cursor-pointer"
    } else {
        "flex w-full items-center rounded-md px-3 py-2 text-xs font-medium text-zinc-400 hover:bg-zinc-900 hover:text-zinc-200 cursor-pointer"
    };
    rsx! {
        button {
            r#type: "button",
            class: "{cls}",
            onclick: move |evt| onclick.call(evt),
            "{label}"
        }
    }
}
