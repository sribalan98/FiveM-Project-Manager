use crate::components::ui::{
    Badge, BadgeVariant, Button, ButtonSize, ButtonVariant, Card, CardContent, CardDescription,
    CardHeader, CardTitle, Input, Label, TabsList, TabsTrigger,
};
use crate::core::artifacts::{
    build_dir, copy_build_to_server_isolated, download_and_cache_build, fetch_available_builds,
    find_fxserver_exe, ArtifactBuild,
};
use crate::core::process::ProcessManager;
use crate::core::registry::{default_registry_path, save_registry_at, Registry, ServerRecord};
use crate::core::scanner::{scan_directory, ScannedServer};
use dioxus::prelude::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Clone, Copy, PartialEq)]
enum ModeTab {
    Create,
    Scan,
}

#[component]
pub fn CreateServerView(
    registry: Signal<Registry>,
    process_mgr: ProcessManager,
    on_done: EventHandler<()>,
    on_open_txadmin: EventHandler<String>,
    on_message: EventHandler<String>,
) -> Element {
    let mut tab = use_signal(|| ModeTab::Create);

    let mut target_dir = use_signal(|| {
        registry
            .read()
            .settings
            .default_scan_roots
            .first()
            .cloned()
            .unwrap_or_else(|| "F:\\Gaming-FiveM".to_string())
    });
    let mut available_builds = use_signal(Vec::<ArtifactBuild>::new);
    let mut selected_build_id = use_signal(String::new);
    let mut custom_url = use_signal(String::new);
    let mut loading_builds = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut status_text = use_signal(String::new);

    let cache_dir = PathBuf::from(&registry.read().settings.artifact_cache_dir);

    // Fetch live Cfx.re + cached artifact versions on mount
    let cache_on_mount = cache_dir.clone();
    use_effect(move || {
        let c = cache_on_mount.clone();
        loading_builds.set(true);
        spawn(async move {
            let (list, _) = fetch_available_builds(&c).await;
            if selected_build_id().is_empty() {
                if let Some(first) = list.iter().find(|b| b.is_recommended).or_else(|| list.first()) {
                    selected_build_id.set(first.build_id.clone());
                }
            }
            available_builds.set(list);
            loading_builds.set(false);
        });
    });

    // Scan state
    let mut scan_root = use_signal(|| {
        registry
            .read()
            .settings
            .default_scan_roots
            .first()
            .cloned()
            .unwrap_or_else(|| "F:\\Gaming-FiveM".to_string())
    });
    let mut scanned = use_signal(Vec::<ScannedServer>::new);

    rsx! {
        div { class: "max-w-3xl space-y-5",
            div { class: "flex items-center justify-between gap-3",
                div {
                    h1 { class: "text-xl font-semibold tracking-tight text-zinc-50", "Add FiveM Server" }
                    p { class: "text-xs text-zinc-400", "Choose folder & artifact version, deploy FXServer straight into it, and finish setup in your browser." }
                }
                TabsList {
                    TabsTrigger {
                        active: tab() == ModeTab::Create,
                        onclick: move |_| tab.set(ModeTab::Create),
                        "Create New"
                    }
                    TabsTrigger {
                        active: tab() == ModeTab::Scan,
                        onclick: move |_| tab.set(ModeTab::Scan),
                        "Scan Existing"
                    }
                }
            }

            if !status_text().is_empty() {
                div { class: "rounded-lg border border-orange-500/30 bg-orange-500/10 px-4 py-2 text-xs text-orange-200",
                    "{status_text()}"
                }
            }

            if tab() == ModeTab::Create {
                Card {
                    CardHeader {
                        CardTitle { "Setup New Server in Browser" }
                        CardDescription {
                            "Pick the destination folder and FXServer artifact version. We download & extract it into <folder>\\server\\, create <folder>\\txData\\, launch FXServer, and open txAdmin right in your browser."
                        }
                    }
                    CardContent { class: "space-y-4",
                        div { class: "space-y-1.5",
                            Label { "Destination Folder" }
                            div { class: "flex gap-2",
                                Input {
                                    value: target_dir(),
                                    placeholder: "D:\\MyFiveMServer",
                                    oninput: move |v| target_dir.set(v),
                                }
                                Button {
                                    variant: ButtonVariant::Outline,
                                    onclick: move |_| {
                                        spawn(async move {
                                            if let Ok(Some(folder)) = tokio::task::spawn_blocking(|| {
                                                rfd::FileDialog::new().pick_folder()
                                            })
                                            .await
                                            {
                                                target_dir.set(folder.to_string_lossy().to_string());
                                            }
                                        });
                                    },
                                    "Browse"
                                }
                            }
                        }

                        div { class: "space-y-2",
                            Label { "FXServer Artifact Version" }
                            if loading_builds() && available_builds().is_empty() {
                                p { class: "text-xs text-zinc-500", "Loading available FXServer builds..." }
                            } else if available_builds().is_empty() {
                                p { class: "text-xs text-amber-300", "No builds found. Check connection or import one in FXServer Artifacts." }
                            } else {
                                div { class: "flex flex-wrap gap-2",
                                    for b in available_builds() {
                                        {
                                            let bid = b.build_id.clone();
                                            let active = selected_build_id() == bid;
                                            let tag = if b.is_recommended {
                                                "Recommended"
                                            } else if b.is_latest {
                                                "Latest"
                                            } else if b.is_cached {
                                                "Cached"
                                            } else {
                                                &b.label
                                            };
                                            let tx_info = b
                                                .txadmin_version
                                                .as_deref()
                                                .map(|v| format!(" · tx v{v}"))
                                                .unwrap_or_default();
                                            rsx! {
                                                Button {
                                                    variant: if active { ButtonVariant::Default } else { ButtonVariant::Outline },
                                                    size: ButtonSize::Sm,
                                                    onclick: move |_| selected_build_id.set(bid.clone()),
                                                    "#{b.build_id} ({tag}{tx_info})"
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        div { class: "space-y-1.5",
                            Label { "Custom Artifact URL (optional — overrides version chip above)" }
                            Input {
                                value: custom_url(),
                                placeholder: "https://cfx-downloads.akamaized.net/.../server.zip or .7z",
                                oninput: move |v| custom_url.set(v),
                            }
                        }

                        div { class: "flex justify-end gap-2 pt-2",
                            Button {
                                variant: ButtonVariant::Ghost,
                                disabled: busy(),
                                onclick: move |_| on_done.call(()),
                                "Cancel"
                            }
                            Button {
                                variant: ButtonVariant::Outline,
                                onclick: move |_| {
                                    scan_root.set(target_dir());
                                    tab.set(ModeTab::Scan);
                                },
                                "Go to Scan Existing"
                            }
                            Button {
                                variant: ButtonVariant::Default,
                                disabled: busy() || (selected_build_id().is_empty() && custom_url().trim().is_empty()),
                                onclick: move |_| {
                                    let _ = &on_open_txadmin;
                                    let dest_str = target_dir().trim().to_string();
                                    if dest_str.is_empty() {
                                        on_message.call("Select a destination folder first.".to_string());
                                        return;
                                    }

                                    let custom_url_val = custom_url().trim().to_string();
                                    let using_custom = !custom_url_val.is_empty();
                                    let chosen_id = if using_custom {
                                        let ts = chrono::Utc::now().format("%Y%m%d-%H%M%S").to_string();
                                        format!("custom-{ts}")
                                    } else {
                                        selected_build_id()
                                    };
                                    let chosen_meta = if using_custom {
                                        None
                                    } else {
                                        available_builds()
                                            .into_iter()
                                            .find(|b| b.build_id == chosen_id)
                                    };

                                    let reg_snap = registry.read().clone();
                                    let mut tp = reg_snap.settings.default_txadmin_port;
                                    while crate::core::ports::is_tcp_port_open(tp) {
                                        tp += 1;
                                    }
                                    let cache_c = cache_dir.clone();
                                    let pm = process_mgr.clone();

                                    busy.set(true);
                                    status_text.set(format!("Preparing FXServer #{chosen_id}..."));

                                    spawn(async move {
                                        // 1. Download into central cache if not already cached
                                        let cached_path = build_dir(&cache_c, &chosen_id);
                                        if find_fxserver_exe(&cached_path).is_none() {
                                            let url_opt = if using_custom {
                                                Some(custom_url_val)
                                            } else {
                                                chosen_meta.and_then(|m| m.download_url)
                                            };
                                            let Some(url) = url_opt else {
                                                busy.set(false);
                                                status_text.set("Selected build has no download URL.".to_string());
                                                return;
                                            };
                                            let bid_dl = chosen_id.clone();
                                            let cache_dl = cache_c.clone();
                                            let dl_res = download_and_cache_build(
                                                &bid_dl,
                                                &url,
                                                &cache_dl,
                                                |done, total| {
                                                    let mb = done as f64 / (1024.0 * 1024.0);
                                                    if let Some(tot) = total {
                                                        let tmb = tot as f64 / (1024.0 * 1024.0);
                                                        status_text.set(format!("Downloading FXServer #{bid_dl}: {mb:.1} / {tmb:.1} MB"));
                                                    } else {
                                                        status_text.set(format!("Downloading FXServer #{bid_dl}: {mb:.1} MB"));
                                                    }
                                                },
                                            )
                                            .await;
                                            if let Err(e) = dl_res {
                                                busy.set(false);
                                                status_text.set(format!("Download failed: {e}"));
                                                return;
                                            }
                                        }

                                        // 2. Copy FXServer into `<dest_folder>\server\` and create `<dest_folder>\txData\`
                                        let dest_root = PathBuf::from(&dest_str);
                                        let server_dir = dest_root.join("server");
                                        let txdata_dir = dest_root.join("txData");
                                        if let Err(e) = fs::create_dir_all(&txdata_dir) {
                                            busy.set(false);
                                            status_text.set(format!("Failed creating txData folder: {e}"));
                                            return;
                                        }

                                        status_text.set(format!("Installing FXServer #{chosen_id} into {}...", server_dir.display()));
                                        let copy_src = cached_path.clone();
                                        let copy_dst = server_dir.clone();
                                        let copy_res = tokio::task::spawn_blocking(move || {
                                            if copy_dst.exists() {
                                                let _ = fs::remove_dir_all(&copy_dst);
                                            }
                                            let tmp_rec = ServerRecord::new(
                                                "tmp",
                                                copy_dst.parent().unwrap_or(&copy_dst).to_string_lossy().to_string(),
                                                crate::core::registry::Framework::Standalone,
                                                30120,
                                                40120,
                                                None,
                                            );
                                            // Copy cached build directly into <dest>/server
                                            fn cp_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
                                                fs::create_dir_all(dst)?;
                                                for entry in fs::read_dir(src)? {
                                                    let entry = entry?;
                                                    let target = dst.join(entry.file_name());
                                                    if entry.file_type()?.is_dir() {
                                                        cp_dir(&entry.path(), &target)?;
                                                    } else {
                                                        fs::copy(entry.path(), target)?;
                                                    }
                                                }
                                                Ok(())
                                            }
                                            let _ = (copy_build_to_server_isolated as fn(&_, &_, &_) -> _, tmp_rec);
                                            cp_dir(&copy_src, &copy_dst)
                                        })
                                        .await;

                                        if let Ok(Err(e)) = copy_res {
                                            busy.set(false);
                                            status_text.set(format!("Failed copying artifact: {e}"));
                                            return;
                                        }

                                        let Some(exe) = find_fxserver_exe(&server_dir) else {
                                            busy.set(false);
                                            status_text.set("FXServer.exe not found after extracting into server/.".to_string());
                                            return;
                                        };

                                        // 3. Launch FXServer straight into txAdmin in default browser
                                        let mut cmd = Command::new(&exe);
                                        cmd.current_dir(&dest_root)
                                            .env("TXHOST_DATA_PATH", txdata_dir.to_string_lossy().to_string())
                                            .env("TXHOST_TXA_PORT", tp.to_string())
                                            .stdout(Stdio::piped())
                                            .stderr(Stdio::piped());
                                        #[cfg(target_os = "windows")]
                                        cmd.creation_flags(CREATE_NO_WINDOW);

                                        match pm.spawn_command("txadmin-setup", cmd) {
                                            Ok(_) => {
                                                let _ = open::that(format!("http://localhost:{tp}"));
                                                busy.set(false);
                                                status_text.set(format!(
                                                    "FXServer #{chosen_id} installed and opened at http://localhost:{tp}. Complete setup in your browser, then use 'Scan Existing' to add the card."
                                                ));
                                                scan_root.set(dest_str);
                                                on_message.call(format!("Opened txAdmin setup on http://localhost:{tp}"));
                                            }
                                            Err(e) => {
                                                busy.set(false);
                                                status_text.set(format!("Failed starting FXServer: {e}"));
                                            }
                                        }
                                    });
                                },
                                if busy() {
                                    "Setting up..."
                                } else {
                                    "Install & Open in Browser"
                                }
                            }
                        }
                    }
                }
            } else {
                Card {
                    CardHeader {
                        CardTitle { "Scan Existing Server Folders" }
                        CardDescription { "Pick a parent folder or a single FiveM server directory to auto-detect frameworks and ports." }
                    }
                    CardContent { class: "space-y-4",
                        div { class: "flex gap-2",
                            Input {
                                value: scan_root(),
                                placeholder: "F:\\Gaming-FiveM",
                                oninput: move |v| scan_root.set(v),
                            }
                            Button {
                                variant: ButtonVariant::Outline,
                                onclick: move |_| {
                                    spawn(async move {
                                        if let Ok(Some(folder)) = tokio::task::spawn_blocking(|| {
                                            rfd::FileDialog::new().pick_folder()
                                        })
                                        .await
                                        {
                                            scan_root.set(folder.to_string_lossy().to_string());
                                        }
                                    });
                                },
                                "Browse"
                            }
                            Button {
                                variant: ButtonVariant::Default,
                                onclick: move |_| {
                                    let root = PathBuf::from(scan_root().trim());
                                    let reg_snapshot = registry.read().clone();
                                    on_message.call(format!("Scanning {}...", root.display()));
                                    spawn(async move {
                                        if let Ok(found) = tokio::task::spawn_blocking(move || {
                                            scan_directory(&root, &reg_snapshot)
                                        })
                                        .await
                                        {
                                            on_message.call(format!("Found {} server folder(s).", found.len()));
                                            scanned.set(found);
                                        }
                                    });
                                },
                                "Scan"
                            }
                        }

                        if scanned().is_empty() {
                            p { class: "text-xs text-zinc-500", "Click Scan to discover FiveM servers containing server.cfg or resources/." }
                        } else {
                            div { class: "space-y-2",
                                for item in scanned() {
                                    {
                                        let it = item.clone();
                                        let mut reg_sig = registry;
                                        let mut scan_sig = scanned;
                                        let tx_default = reg_sig.read().settings.default_txadmin_port;
                                        rsx! {
                                            div { class: "flex items-center justify-between gap-3 rounded-lg border border-zinc-800 bg-zinc-950 p-3",
                                                div { class: "min-w-0",
                                                    div { class: "flex items-center gap-2",
                                                        span { class: "text-sm font-medium text-zinc-100", "{item.name}" }
                                                        Badge { variant: BadgeVariant::Info, "{item.framework.label()}" }
                                                        Badge { variant: BadgeVariant::Outline, ":{item.server_port}" }
                                                    }
                                                    p { class: "mt-0.5 truncate font-mono text-[11px] text-zinc-500", "{item.path}" }
                                                }
                                                if item.already_registered {
                                                    Badge { variant: BadgeVariant::Secondary, "Registered" }
                                                } else {
                                                    Button {
                                                        variant: ButtonVariant::Default,
                                                        size: ButtonSize::Sm,
                                                        onclick: move |_| {
                                                            let rec = ServerRecord::new(
                                                                it.name.clone(),
                                                                it.path.clone(),
                                                                it.framework,
                                                                it.server_port,
                                                                tx_default,
                                                                None,
                                                            );
                                                            let add_res = reg_sig.write().add_server(rec);
                                                            match add_res {
                                                                Ok(_) => {
                                                                    let _ = save_registry_at(&default_registry_path(), &reg_sig.read());
                                                                    let updated = scan_directory(Path::new(scan_root().trim()), &reg_sig.read());
                                                                    scan_sig.set(updated);
                                                                    on_message.call(format!("Imported '{}'", it.name));
                                                                }
                                                                Err(e) => on_message.call(e.to_string()),
                                                            }
                                                        },
                                                        "Import"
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
            }
        }
    }
}
