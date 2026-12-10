use serde::Deserialize;
use std::fs::{self, File};
use std::io::{self, Cursor, Read};
use std::path::Path;

pub const REPO_SLUG: &str = "Ryannzadas/larpandoLOQ";
pub const RELEASES_URL: &str = "https://github.com/Ryannzadas/larpandoLOQ/releases";

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub name: String,
    pub html_url: String,
    pub zip_url: Option<String>,
    pub zip_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    name: Option<String>,
    html_url: String,
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

/// Queries GitHub's public Releases API for the latest `larpandoLOQ` release.
pub fn check_latest_release() -> Result<Option<ReleaseInfo>, String> {
    let url = format!("https://api.github.com/repos/{REPO_SLUG}/releases/latest");
    let resp = ureq::get(&url)
        .set("User-Agent", "larpandoLOQ-launcher/0.1")
        .set("Accept", "application/vnd.github+json")
        .call();

    match resp {
        Ok(r) => {
            let rel: GhRelease = r
                .into_json()
                .map_err(|e| format!("Resposta inválida do GitHub: {e}"))?;
            let asset = rel
                .assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".zip"));
            Ok(Some(ReleaseInfo {
                tag_name: rel.tag_name.clone(),
                name: rel.name.unwrap_or(rel.tag_name),
                html_url: rel.html_url,
                zip_url: asset.map(|a| a.browser_download_url.clone()),
                zip_name: asset.map(|a| a.name.clone()),
            }))
        }
        Err(ureq::Error::Status(404, _)) => Ok(None),
        Err(e) => Err(format!("Não foi possível consultar o GitHub: {e}")),
    }
}

/// Downloads a release `.zip` from GitHub and safely updates ONLY `bin/larp.exe`,
/// `bin/shader-replace/*`, and `BUILD.txt`, leaving saves, cache, and user configs untouched.
pub fn install_release_zip(zip_url: &str, root: &Path) -> Result<String, String> {
    if !zip_url.starts_with("https://github.com/Ryannzadas/larpandoLOQ/")
        && !zip_url.starts_with("https://objects.githubusercontent.com/")
    {
        return Err("URL de download fora do repositório oficial Ryannzadas/larpandoLOQ.".into());
    }

    let resp = ureq::get(zip_url)
        .set("User-Agent", "larpandoLOQ-launcher/0.1")
        .call()
        .map_err(|e| format!("Falha no download da release: {e}"))?;

    let mut bytes = Vec::new();
    resp.into_reader()
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Falha ao ler zip: {e}"))?;

    extract_safe_update(&bytes, root)
}

/// Extracts only whitelisted runtime files (`bin/larp.exe`, `bin/shader-replace/*`, `BUILD.txt`)
/// from an in-memory zip archive, rejecting path traversal.
pub fn extract_safe_update(zip_bytes: &[u8], root: &Path) -> Result<String, String> {
    let reader = Cursor::new(zip_bytes);
    let mut archive = zip::ZipArchive::new(reader).map_err(|e| format!("Zip inválido: {e}"))?;
    let mut updated = 0usize;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let Some(rel) = entry.enclosed_name() else {
            continue;
        };
        let norm = rel.to_string_lossy().replace('\\', "/");
        let target_rel = map_whitelisted_entry(&norm);
        let Some(target_rel) = target_rel else {
            continue;
        };
        let dest = root.join(target_rel);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = File::create(&dest)
            .map_err(|e| format!("Falha ao atualizar {}: {e}", dest.display()))?;
        io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        updated += 1;
    }

    if updated == 0 {
        return Err("O arquivo zip não continha bin/larp.exe ou shader-replace/.".into());
    }
    Ok(format!("Atualização aplicada ({updated} arquivos atualizados; saves e cache intactos)."))
}

fn map_whitelisted_entry(norm_path: &str) -> Option<&str> {
    // Support zips with either root layout (`bin/larp.exe`) or single top-level folder (`larpandoLOQ/bin/larp.exe`).
    let candidates = [
        norm_path,
        norm_path.split_once('/').map_or(norm_path, |(_, rest)| rest),
    ];
    for c in candidates {
        if c == "bin/larp.exe" || c == "BUILD.txt" || c.starts_with("bin/shader-replace/") {
            return Some(c);
        }
        if c == "larp.exe" {
            return Some("bin/larp.exe");
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whitelist_allows_runtime_only_and_rejects_saves_and_configs() {
        assert_eq!(map_whitelisted_entry("bin/larp.exe"), Some("bin/larp.exe"));
        assert_eq!(
            map_whitelisted_entry("larpandoLOQ-v1/bin/shader-replace/no-rt/a.dxil"),
            Some("bin/shader-replace/no-rt/a.dxil")
        );
        assert_eq!(map_whitelisted_entry("larpandoLOQ-v1/BUILD.txt"), Some("BUILD.txt"));
        assert_eq!(map_whitelisted_entry("options.ini"), None);
        assert_eq!(map_whitelisted_entry("user.env"), None);
        assert_eq!(map_whitelisted_entry("data/7952987A/saves/slot1.sav"), None);
    }
}
