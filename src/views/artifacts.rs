use crate::components::ui::{Badge, BadgeVariant, Button, ButtonSize, ButtonVariant, Card, CardContent, CardDescription, CardHeader, CardTitle, Input, Label, Table, TableBody, TableCell, TableHead, TableHeader, TableRow};
use crate::core::artifacts::{delete_cached_build, download_and_cache_build, fetch_available_builds, import_local_build, ArtifactBuild};
use crate::core::registry::Registry;
use dioxus::prelude::*;
use std::path::PathBuf;

#[component]
pub fn ArtifactsView(
    registry: Signal<Registry>,
    on_message: EventHandler<String>,
) -> Element {
    let mut builds = use_signal(Vec::<ArtifactBuild>::new);
    let mut is_offline = use_signal(|| false);
    let mut loading = use_signal(|| false);
    let mut downloading_id = use_signal(|| Option::<String>::None);
    let mut download_status = use_signal(String::new);

    // Custom build import (from local FXServer folder or direct URL)
    let mut import_label = use_signal(String::new);
    let mut custom_url = use_signal(String::new);

    let cache_dir = PathBuf::from(&registry.read().settings.artifact_cache_dir);

    let refresh = {
        let cache = cache_dir.clone();
        move || {
            let cache_c = cache.clone();
            loading.set(true);
            spawn(async move {
                let (list, offline) = fetch_available_builds(&cache_c).await;
                builds.set(list);
                is_offline.set(offline);
                loading.set(false);
            });
        }
    };

    let mut refresh_on_mount = refresh.clone();
    use_effect(move || {
        refresh_on_mount();
    });

    let cache_open = cache_dir.clone();
    let cache_import = cache_dir.clone();
    let cache_url = cache_dir.clone();
    let r_after_import = refresh.clone();
    let r_after_url = refresh.clone();

    rsx! {
        div { class: "space-y-5",
            div { class: "flex flex-wrap items-center justify-between gap-3",
                div {
                    h1 { class: "text-xl font-semibold tracking-tight text-zinc-50", "FXServer Artifacts" }
                    p { class: "font-mono text-[11px] text-zinc-400",
                        "Central cache: {cache_dir.display()}"
                    }
                }
                div { class: "flex items-center gap-2",
                    if is_offline() {
                        Badge { variant: BadgeVariant::Warning, "Offline - Showing Cached Builds" }
                    }
                    Button {
                        variant: ButtonVariant::Outline,
                        size: ButtonSize::Sm,
                        onclick: move |_| {
                            let _ = std::fs::create_dir_all(&cache_open);
                            let _ = open::that(&cache_open);
                        },
                        "Open Cache"
                    }
                    Button {
                        variant: ButtonVariant::Outline,
                        size: ButtonSize::Sm,
                        onclick: move |_| {
                            let _ = open::that("https://runtime.fivem.net/artifacts/fivem/build_server_windows/master/");
                        },
                        "Cfx.re Archive"
                    }
                    Button {
                        variant: ButtonVariant::Outline,
                        size: ButtonSize::Sm,
                        onclick: {
                            let mut r = refresh.clone();
                            move |_| r()
                        },
                        if loading() { "Refreshing..." } else { "Refresh" }
                    }
                }
            }

            if !download_status().is_empty() {
                div { class: "rounded-lg border border-orange-500/30 bg-orange-500/10 px-4 py-2 text-xs text-orange-200",
                    "{download_status()}"
                }
            }

            // Import existing local build or download any custom build URL
            Card {
                CardHeader { class: "pb-3",
                    CardTitle { class: "text-sm", "Add Existing or Custom Build" }
                    CardDescription {
                        "txAdmin is bundled inside each FXServer artifact — upgrading or downgrading a build updates txAdmin automatically."
                    }
                }
                CardContent { class: "space-y-3",
                    div { class: "grid grid-cols-1 gap-3 md:grid-cols-3",
                        div { class: "space-y-1.5",
                            Label { "Build Label / Number" }
                            Input {
                                value: import_label(),
                                placeholder: "e.g. 38435 or custom-esx",
                                oninput: move |v| import_label.set(v),
                            }
                        }
                        div { class: "space-y-1.5 md:col-span-2",
                            Label { "Custom Archive URL (optional .zip / .7z)" }
                            div { class: "flex gap-2",
                                Input {
                                    value: custom_url(),
                                    placeholder: "https://cfx-downloads.akamaized.net/.../server.zip",
                                    oninput: move |v| custom_url.set(v),
                                }
                                Button {
                                    variant: ButtonVariant::Default,
                                    size: ButtonSize::Sm,
                                    disabled: downloading_id().is_some(),
                                    onclick: move |_| {
                                        let id_c = import_label().trim().to_string();
                                        let url_c = custom_url().trim().to_string();
                                        if id_c.is_empty() || url_c.is_empty() {
                                            on_message.call("Enter both build label and download URL.".to_string());
                                            return;
                                        }
                                        let cache_c = cache_url.clone();
                                        let mut refresh_cb = r_after_url.clone();
                                        downloading_id.set(Some(id_c.clone()));
                                        download_status.set(format!("Downloading build #{id_c}..."));
                                        spawn(async move {
                                            let res = download_and_cache_build(
                                                &id_c,
                                                &url_c,
                                                &cache_c,
                                                |done, total| {
                                                    let mb = done as f64 / (1024.0 * 1024.0);
                                                    let msg = if let Some(t) = total {
                                                        let tmb = t as f64 / (1024.0 * 1024.0);
                                                        format!("Downloading build #{id_c}: {mb:.1} / {tmb:.1} MB")
                                                    } else {
                                                        format!("Downloading build #{id_c}: {mb:.1} MB")
                                                    };
                                                    download_status.set(msg);
                                                },
                                            )
                                            .await;
                                            downloading_id.set(None);
                                            match res {
                                                Ok(_) => {
                                                    download_status.set(String::new());
                                                    custom_url.set(String::new());
                                                    on_message.call(format!("Build #{id_c} cached and ready."));
                                                    refresh_cb();
                                                }
                                                Err(e) => {
                                                    download_status.set(format!("Download failed: {e}"));
                                                    on_message.call(format!("Artifact error: {e}"));
                                                }
                                            }
                                        });
                                    },
                                    "Download URL"
                                }
                            }
                        }
                    }

                    div { class: "flex items-center justify-between border-t border-zinc-800/80 pt-3",
                        p { class: "text-[11px] text-zinc-400",
                            "Already have an FXServer folder (e.g. D:\\FivemESX\\server)? Copy it into your shared cache:"
                        }
                        Button {
                            variant: ButtonVariant::Secondary,
                            size: ButtonSize::Sm,
                            disabled: downloading_id().is_some(),
                            onclick: move |_| {
                                let label = import_label().trim().to_string();
                                let cache_c = cache_import.clone();
                                let mut refresh_cb = r_after_import.clone();
                                spawn(async move {
                                    if let Ok(Some(folder)) = tokio::task::spawn_blocking(|| {
                                        rfd::FileDialog::new().pick_folder()
                                    })
                                    .await
                                    {
                                        let id_final = if label.is_empty() {
                                            "local-imported".to_string()
                                        } else {
                                            label
                                        };
                                        download_status.set(format!("Importing {} as #{id_final}...", folder.display()));
                                        let res = tokio::task::spawn_blocking(move || {
                                            import_local_build(&folder, &id_final, &cache_c)
                                        })
                                        .await;
                                        download_status.set(String::new());
                                        match res {
                                            Ok(Ok(_)) => {
                                                on_message.call("Local FXServer build imported into central cache.".to_string());
                                                refresh_cb();
                                            }
                                            Ok(Err(e)) => on_message.call(format!("Import failed: {e}")),
                                            Err(e) => on_message.call(format!("Import task error: {e}")),
                                        }
                                    }
                                });
                            },
                            "Import Local FXServer Folder"
                        }
                    }
                }
            }

            // Builds Table
            Card {
                CardHeader { class: "pb-3",
                    CardTitle { class: "text-sm", "Available & Cached Builds" }
                    CardDescription { "Official Cfx.re channels plus all builds stored in your central cache. Change cache folder in Settings." }
                }
                CardContent {
                    if builds().is_empty() && !loading() {
                        p { class: "py-6 text-center text-xs text-zinc-500",
                            "No builds loaded yet. Check your connection or click Refresh."
                        }
                    } else {
                        Table {
                            TableHeader {
                                TableRow {
                                    TableHead { "Build" }
                                    TableHead { "Channel" }
                                    TableHead { "txAdmin" }
                                    TableHead { "Status" }
                                    TableHead { class: "text-right", "Action" }
                                }
                            }
                            TableBody {
                                for b in builds() {
                                    {
                                        let build_id = b.build_id.clone();
                                        let build_id_del = b.build_id.clone();
                                        let url_opt = b.download_url.clone();
                                        let cache_dl = cache_dir.clone();
                                        let cache_del = cache_dir.clone();
                                        let r_after = refresh.clone();
                                        let r_after_del = refresh.clone();
                                        let is_dl = downloading_id().as_deref() == Some(build_id.as_str());
                                        rsx! {
                                            TableRow {
                                                TableCell { class: "font-mono font-medium text-zinc-100", "#{b.build_id}" }
                                                TableCell {
                                                    if b.is_recommended {
                                                        Badge { variant: BadgeVariant::Success, "Recommended" }
                                                    } else if b.is_latest {
                                                        Badge { variant: BadgeVariant::Info, "Latest" }
                                                    } else {
                                                        Badge { variant: BadgeVariant::Secondary, "{b.label}" }
                                                    }
                                                }
                                                TableCell { class: "font-mono text-zinc-400",
                                                    if let Some(tx) = &b.txadmin_version {
                                                        "v{tx}"
                                                    } else {
                                                        "-"
                                                    }
                                                }
                                                TableCell {
                                                    if b.is_cached {
                                                        Badge { variant: BadgeVariant::Success, "Cached" }
                                                    } else {
                                                        Badge { variant: BadgeVariant::Outline, "Not downloaded" }
                                                    }
                                                }
                                                TableCell { class: "text-right",
                                                    div { class: "flex justify-end gap-2",
                                                        if b.is_cached {
                                                            Button {
                                                                variant: ButtonVariant::Ghost,
                                                                size: ButtonSize::Sm,
                                                                onclick: move |_| {
                                                                    let mut refresh_cb = r_after_del.clone();
                                                                    match delete_cached_build(&build_id_del, &cache_del) {
                                                                        Ok(_) => {
                                                                            on_message.call(format!("Removed cached build #{build_id_del}"));
                                                                            refresh_cb();
                                                                        }
                                                                        Err(e) => on_message.call(format!("Delete failed: {e}")),
                                                                    }
                                                                },
                                                                "Delete"
                                                            }
                                                        } else if let Some(url) = url_opt {
                                                            Button {
                                                                variant: ButtonVariant::Default,
                                                                size: ButtonSize::Sm,
                                                                disabled: downloading_id().is_some(),
                                                                onclick: move |_| {
                                                                    let id_c = build_id.clone();
                                                                    let url_c = url.clone();
                                                                    let cache_c = cache_dl.clone();
                                                                    let mut refresh_cb = r_after.clone();
                                                                    downloading_id.set(Some(id_c.clone()));
                                                                    download_status.set(format!("Downloading build #{id_c}..."));
                                                                    spawn(async move {
                                                                        let res = download_and_cache_build(
                                                                            &id_c,
                                                                            &url_c,
                                                                            &cache_c,
                                                                            |done, total| {
                                                                                let mb = done as f64 / (1024.0 * 1024.0);
                                                                                let msg = if let Some(t) = total {
                                                                                    let tmb = t as f64 / (1024.0 * 1024.0);
                                                                                    format!("Downloading build #{id_c}: {mb:.1} / {tmb:.1} MB")
                                                                                } else {
                                                                                    format!("Downloading build #{id_c}: {mb:.1} MB")
                                                                                };
                                                                                download_status.set(msg);
                                                                            },
                                                                        )
                                                                        .await;
                                                                        downloading_id.set(None);
                                                                        match res {
                                                                            Ok(_) => {
                                                                                download_status.set(String::new());
                                                                                on_message.call(format!("Build #{id_c} cached and verified."));
                                                                                refresh_cb();
                                                                            }
                                                                            Err(e) => {
                                                                                download_status.set(format!("Download failed: {e}"));
                                                                                on_message.call(format!("Artifact error: {e}"));
                                                                            }
                                                                        }
                                                                    });
                                                                },
                                                                if is_dl { "Downloading..." } else { "Download" }
                                                            }
                                                        } else {
                                                            span { class: "text-xs text-zinc-500", "No URL" }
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
}
