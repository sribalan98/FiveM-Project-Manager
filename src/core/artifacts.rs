use crate::core::registry::{ArtifactMode, ServerRecord};
use anyhow::{anyhow, Context, Result};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const CFX_VERSIONS_API: &str =
    "https://changelogs-live.fivem.net/api/changelog/versions/win32/server";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArtifactBuild {
    pub build_id: String,
    pub label: String,
    pub txadmin_version: Option<String>,
    pub download_url: Option<String>,
    pub is_recommended: bool,
    pub is_latest: bool,
    pub is_cached: bool,
}

#[derive(Debug, Deserialize)]
struct CfxVersionsResponse {
    recommended: Option<String>,
    recommended_txadmin: Option<String>,
    recommended_download: Option<String>,
    optional: Option<String>,
    optional_txadmin: Option<String>,
    optional_download: Option<String>,
    latest: Option<String>,
    latest_txadmin: Option<String>,
    latest_download: Option<String>,
    critical: Option<String>,
    critical_txadmin: Option<String>,
    critical_download: Option<String>,
}

pub fn build_dir(cache_root: &Path, build_id: &str) -> PathBuf {
    cache_root.join(format!("build-{}", sanitize_build_id(build_id)))
}

pub fn sanitize_build_id(build_id: &str) -> String {
    build_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect()
}

pub fn find_fxserver_exe(dir: &Path) -> Option<PathBuf> {
    let direct = dir.join("FXServer.exe");
    if direct.is_file() {
        return Some(direct);
    }
    let nested = dir.join("server").join("FXServer.exe");
    if nested.is_file() {
        return Some(nested);
    }
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path().join("FXServer.exe");
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

pub fn list_cached_builds(cache_root: &Path) -> Vec<String> {
    let mut builds = Vec::new();
    let Ok(entries) = fs::read_dir(cache_root) else {
        return builds;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        if let Some(id) = name.strip_prefix("build-") {
            if find_fxserver_exe(&path).is_some() {
                builds.push(id.to_string());
            }
        }
    }
    // Sort numerically descending when possible
    builds.sort_by(|a, b| {
        let an = a.parse::<u64>().unwrap_or(0);
        let bn = b.parse::<u64>().unwrap_or(0);
        bn.cmp(&an).then_with(|| b.cmp(a))
    });
    builds
}

/// Walks up to 3 parent directories from `server_root` to locate an existing
/// `FXServer.exe` (e.g., `D:\FivemESX\server\FXServer.exe` for `D:\FivemESX\txData\ESXLegacy.base`).
pub fn detect_local_fxserver_exe(server_root: &Path) -> Option<PathBuf> {
    let mut cur = Some(server_root);
    for _ in 0..=3 {
        let dir = cur?;
        for candidate in [
            dir.join("FXServer.exe"),
            dir.join("server").join("FXServer.exe"),
            dir.join("bin").join("FXServer.exe"),
            dir.join("artifacts").join("FXServer.exe"),
        ] {
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        cur = dir.parent();
    }
    None
}

pub fn resolve_fxserver_exe(server: &ServerRecord, cache_root: &Path) -> Result<PathBuf> {
    let server_root = Path::new(&server.path);
    match server.artifact_mode {
        ArtifactMode::Isolated => {
            let bin_dir = server_root.join("server-bin");
            find_fxserver_exe(&bin_dir)
                .or_else(|| detect_local_fxserver_exe(server_root))
                .ok_or_else(|| {
                    anyhow!(
                        "FXServer.exe not found in isolated directory '{}'. Copy or switch an artifact build first.",
                        bin_dir.display()
                    )
                })
        }
        ArtifactMode::Shared => {
            if let Some(build_id) = server.pinned_build.as_deref() {
                let dir = build_dir(cache_root, build_id);
                if let Some(exe) = find_fxserver_exe(&dir) {
                    return Ok(exe);
                }
            }
            // Fallback to an existing local FXServer.exe near the server folder (e.g. txAdmin layout)
            if let Some(local) = detect_local_fxserver_exe(server_root) {
                return Ok(local);
            }
            Err(anyhow!(
                "Server '{}' has no pinned FXServer build and no local FXServer.exe was found nearby. Download a build in Artifacts first.",
                server.name
            ))
        }
    }
}

/// Returns (builds, is_offline). Falls back cleanly to cached builds on network error.
pub async fn fetch_available_builds(cache_root: &Path) -> (Vec<ArtifactBuild>, bool) {
    let cached = list_cached_builds(cache_root);
    let mut map: BTreeMap<String, ArtifactBuild> = BTreeMap::new();

    for c in &cached {
        map.insert(
            c.clone(),
            ArtifactBuild {
                build_id: c.clone(),
                label: "Cached".to_string(),
                txadmin_version: None,
                download_url: None,
                is_recommended: false,
                is_latest: false,
                is_cached: true,
            },
        );
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .unwrap_or_default();

    let resp = match client.get(CFX_VERSIONS_API).send().await {
        Ok(r) if r.status().is_success() => r.json::<CfxVersionsResponse>().await.ok(),
        _ => None,
    };

    let Some(data) = resp else {
        let list = sort_builds(map.into_values().collect());
        return (list, true);
    };

    let entries = [
        (
            data.latest,
            data.latest_txadmin,
            data.latest_download,
            "Latest",
            false,
            true,
        ),
        (
            data.recommended,
            data.recommended_txadmin,
            data.recommended_download,
            "Recommended",
            true,
            false,
        ),
        (
            data.optional,
            data.optional_txadmin,
            data.optional_download,
            "Optional",
            false,
            false,
        ),
        (
            data.critical,
            data.critical_txadmin,
            data.critical_download,
            "Critical",
            false,
            false,
        ),
    ];

    for (id_opt, tx_opt, url_opt, label, is_rec, is_lat) in entries {
        if let Some(id) = id_opt {
            let entry = map.entry(id.clone()).or_insert_with(|| ArtifactBuild {
                build_id: id.clone(),
                label: label.to_string(),
                txadmin_version: tx_opt.clone(),
                download_url: url_opt.clone(),
                is_recommended: is_rec,
                is_latest: is_lat,
                is_cached: cached.contains(&id),
            });
            if entry.download_url.is_none() {
                entry.download_url = url_opt;
            }
            if entry.txadmin_version.is_none() {
                entry.txadmin_version = tx_opt;
            }
            if is_rec {
                entry.is_recommended = true;
                entry.label = "Recommended".to_string();
            } else if is_lat && !entry.is_recommended {
                entry.is_latest = true;
                entry.label = "Latest".to_string();
            } else if entry.label == "Cached" {
                entry.label = label.to_string();
            }
        }
    }

    (sort_builds(map.into_values().collect()), false)
}

fn sort_builds(mut list: Vec<ArtifactBuild>) -> Vec<ArtifactBuild> {
    list.sort_by(|a, b| {
        b.is_recommended
            .cmp(&a.is_recommended)
            .then_with(|| b.is_latest.cmp(&a.is_latest))
            .then_with(|| {
                let an = a.build_id.parse::<u64>().unwrap_or(0);
                let bn = b.build_id.parse::<u64>().unwrap_or(0);
                bn.cmp(&an)
            })
    });
    list
}

pub async fn download_and_cache_build(
    build_id: &str,
    url: &str,
    cache_root: &Path,
    mut on_progress: impl FnMut(u64, Option<u64>),
) -> Result<PathBuf> {
    fs::create_dir_all(cache_root)?;
    let target_dir = build_dir(cache_root, build_id);
    if find_fxserver_exe(&target_dir).is_some() {
        return Ok(target_dir);
    }

    let ext = if url.to_lowercase().ends_with(".zip") {
        "zip"
    } else {
        "7z"
    };
    let archive_path = cache_root.join(format!("download-{}.{}", sanitize_build_id(build_id), ext));

    let client = reqwest::Client::new();
    let resp = client
        .get(url)
        .send()
        .await
        .with_context(|| format!("Failed to download artifact from {url}"))?;
    if !resp.status().is_success() {
        return Err(anyhow!("Download returned HTTP {}", resp.status()));
    }

    let total = resp.content_length();
    let mut downloaded: u64 = 0;
    let mut file = fs::File::create(&archive_path)?;
    let mut stream = resp.bytes_stream();

    while let Some(chunk) = stream.next().await {
        let bytes = chunk?;
        file.write_all(&bytes)?;
        downloaded += bytes.len() as u64;
        on_progress(downloaded, total);
    }
    file.flush()?;
    drop(file);

    let staging = cache_root.join(format!("staging-{}", sanitize_build_id(build_id)));
    if staging.exists() {
        let _ = fs::remove_dir_all(&staging);
    }
    fs::create_dir_all(&staging)?;

    let extract_res = if ext == "zip" {
        extract_zip(&archive_path, &staging)
    } else {
        sevenz_rust2::decompress_file(&archive_path, &staging)
            .map_err(|e| anyhow!("7z extraction failed: {e}"))
    };
    let _ = fs::remove_file(&archive_path);
    extract_res?;

    if find_fxserver_exe(&staging).is_none() {
        let _ = fs::remove_dir_all(&staging);
        return Err(anyhow!(
            "Extracted build '{}' does not contain FXServer.exe",
            build_id
        ));
    }

    if target_dir.exists() {
        let _ = fs::remove_dir_all(&target_dir);
    }
    fs::rename(&staging, &target_dir)?;

    Ok(target_dir)
}

fn extract_zip(archive: &Path, dest: &Path) -> Result<()> {
    let f = fs::File::open(archive)?;
    let mut zip = zip::ZipArchive::new(f)?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        let Some(rel) = entry.enclosed_name() else {
            continue;
        };
        let out_path = dest.join(rel);
        if entry.name().ends_with('/') {
            fs::create_dir_all(&out_path)?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut out = fs::File::create(&out_path)?;
            std::io::copy(&mut entry, &mut out)?;
        }
    }
    Ok(())
}

/// Pin/upgrade/downgrade a server to a target cached build without touching resources/, server.cfg, or txData/.
pub fn switch_server_build(
    server: &mut ServerRecord,
    new_build_id: &str,
    cache_root: &Path,
) -> Result<()> {
    let cached_dir = build_dir(cache_root, new_build_id);
    if find_fxserver_exe(&cached_dir).is_none() {
        return Err(anyhow!(
            "Build '{}' is not cached at '{}'. Download it first.",
            new_build_id,
            cached_dir.display()
        ));
    }

    if server.pinned_build.as_deref() != Some(new_build_id) {
        server.previous_build = server.pinned_build.clone();
        server.pinned_build = Some(new_build_id.to_string());
    }

    if server.artifact_mode == ArtifactMode::Isolated {
        copy_build_to_server_isolated(server, new_build_id, cache_root)?;
    }

    Ok(())
}

pub fn rollback_server_build(server: &mut ServerRecord, cache_root: &Path) -> Result<String> {
    let prev = server
        .previous_build
        .clone()
        .ok_or_else(|| anyhow!("No previous build recorded for rollback."))?;
    switch_server_build(server, &prev, cache_root)?;
    Ok(prev)
}

/// Import an existing local FXServer folder (e.g. `D:\FivemESX\server`) into the central cache.
pub fn import_local_build(src_dir: &Path, build_id: &str, cache_root: &Path) -> Result<PathBuf> {
    let clean_id = sanitize_build_id(build_id);
    if clean_id.is_empty() {
        return Err(anyhow!("Please enter a valid build name/number."));
    }
    if find_fxserver_exe(src_dir).is_none() {
        return Err(anyhow!(
            "No FXServer.exe found in '{}'. Select the folder containing FXServer.exe.",
            src_dir.display()
        ));
    }
    let target = build_dir(cache_root, &clean_id);
    if target.exists() {
        fs::remove_dir_all(&target)?;
    }
    copy_dir_recursive(src_dir, &target)?;
    Ok(target)
}

pub fn delete_cached_build(build_id: &str, cache_root: &Path) -> Result<()> {
    let target = build_dir(cache_root, build_id);
    if target.exists() {
        fs::remove_dir_all(&target)?;
    }
    Ok(())
}

pub fn copy_build_to_server_isolated(
    server: &ServerRecord,
    build_id: &str,
    cache_root: &Path,
) -> Result<PathBuf> {
    let src = build_dir(cache_root, build_id);
    if find_fxserver_exe(&src).is_none() {
        return Err(anyhow!("Cached build '{}' missing FXServer.exe", build_id));
    }
    let dst = Path::new(&server.path).join("server-bin");
    if dst.exists() {
        fs::remove_dir_all(&dst)?;
    }
    copy_dir_recursive(&src, &dst)?;
    Ok(dst)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let target = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::registry::Framework;
    use tempfile::tempdir;

    fn make_fake_cached_build(cache_root: &Path, id: &str) {
        let d = build_dir(cache_root, id);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("FXServer.exe"), format!("fake-fxserver-{id}")).unwrap();
    }

    #[test]
    fn lists_cached_builds_descending() {
        let dir = tempdir().unwrap();
        make_fake_cached_build(dir.path(), "7290");
        make_fake_cached_build(dir.path(), "10241");
        make_fake_cached_build(dir.path(), "9981");
        let list = list_cached_builds(dir.path());
        assert_eq!(list, vec!["10241", "9981", "7290"]);
    }

    #[test]
    fn upgrade_downgrade_rollback_preserves_server_data() {
        let tmp = tempdir().unwrap();
        let cache = tmp.path().join("cache");
        let srv_dir = tmp.path().join("my-server");
        fs::create_dir_all(srv_dir.join("resources")).unwrap();
        fs::create_dir_all(srv_dir.join("txData")).unwrap();
        fs::write(srv_dir.join("server.cfg"), "sv_hostname \"Keep Me\"\n").unwrap();
        fs::write(srv_dir.join("resources/marker.txt"), "intact").unwrap();

        make_fake_cached_build(&cache, "9981");
        make_fake_cached_build(&cache, "10241");

        let mut server = ServerRecord::new(
            "Test",
            srv_dir.to_string_lossy().to_string(),
            Framework::QBCore,
            30120,
            40120,
            Some("9981".to_string()),
        );

        switch_server_build(&mut server, "10241", &cache).unwrap();
        assert_eq!(server.pinned_build.as_deref(), Some("10241"));
        assert_eq!(server.previous_build.as_deref(), Some("9981"));

        let reverted = rollback_server_build(&mut server, &cache).unwrap();
        assert_eq!(reverted, "9981");
        assert_eq!(server.pinned_build.as_deref(), Some("9981"));
        assert_eq!(
            fs::read_to_string(srv_dir.join("server.cfg")).unwrap(),
            "sv_hostname \"Keep Me\"\n"
        );
        assert_eq!(
            fs::read_to_string(srv_dir.join("resources/marker.txt")).unwrap(),
            "intact"
        );
    }

    #[test]
    fn isolated_copy_populates_server_bin() {
        let tmp = tempdir().unwrap();
        let cache = tmp.path().join("cache");
        let srv_dir = tmp.path().join("srv");
        fs::create_dir_all(&srv_dir).unwrap();
        make_fake_cached_build(&cache, "10241");

        let mut server = ServerRecord::new(
            "Portable",
            srv_dir.to_string_lossy().to_string(),
            Framework::Standalone,
            30120,
            40120,
            Some("10241".to_string()),
        );
        server.artifact_mode = ArtifactMode::Isolated;
        switch_server_build(&mut server, "10241", &cache).unwrap();
        let exe = resolve_fxserver_exe(&server, &cache).unwrap();
        assert!(exe.starts_with(srv_dir.join("server-bin")));
    }
}
