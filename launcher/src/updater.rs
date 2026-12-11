use crate::hardware;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::fs::{self, File};
use std::io::{self, Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub const REPO_SLUG: &str = "Ryannzadas/larpandoLOQ";
pub const RELEASES_URL: &str = "https://github.com/Ryannzadas/larpandoLOQ/releases";
pub const LAUNCHER_EXE_NAME: &str = "larpandoLOQ-launcher.exe";
pub const LAUNCHER_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const LAUNCHER_TAG: &str = concat!("v", env!("CARGO_PKG_VERSION"), "-loq");

const VERSION_FILE: &str = "VERSION.txt";
const UPDATE_NOTICE_FILE: &str = ".update-applied.json";
const MAX_DOWNLOAD_BYTES: usize = 256 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub name: String,
    pub body: String,
    pub published_at: Option<String>,
    pub html_url: String,
    pub zip_url: Option<String>,
    pub zip_name: Option<String>,
    pub zip_size: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InstalledVersion {
    pub tag: String,
    pub commit: Option<String>,
}

impl InstalledVersion {
    pub fn short_commit(&self) -> Option<&str> {
        self.commit
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|s| if s.len() >= 8 { &s[..8] } else { s })
    }

    pub fn display_label(&self) -> String {
        match self.short_commit() {
            Some(sha) => format!("{} · {}", self.tag, sha),
            None => self.tag.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateAvailability {
    Available,
    UpToDate,
    Ahead,
}

#[derive(Debug, Clone)]
pub enum UpdateProgress {
    Downloading {
        downloaded: u64,
        total: Option<u64>,
    },
    Extracting {
        current: usize,
        total: usize,
        file_name: String,
    },
    Restarting {
        to_tag: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppliedUpdateNotice {
    pub from_version: String,
    pub to_tag: String,
    pub to_name: String,
    pub commit: Option<String>,
    pub files_updated: usize,
    pub launcher_updated: bool,
    pub release_notes: String,
    pub was_reinstall: bool,
}

#[derive(Debug, Clone)]
pub struct InstallOutcome {
    pub relaunch_exe: PathBuf,
}

#[derive(Debug, Deserialize)]
struct GhWebLatest {
    tag_name: String,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    published_at: Option<String>,
    html_url: String,
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    size: Option<u64>,
}

/// Reads the currently installed version tag (`VERSION.txt`, `BUILD.txt` `Release:`, or compiled fallback)
/// and short commit SHA from `BUILD.txt`.
pub fn read_installed_version(root: &Path) -> InstalledVersion {
    let build_txt = fs::read_to_string(root.join("BUILD.txt")).ok();
    let commit = build_txt.as_deref().and_then(parse_build_commit);
    let build_release = build_txt.as_deref().and_then(parse_build_release);
    let version_file = fs::read_to_string(root.join(VERSION_FILE))
        .ok()
        .and_then(|raw| {
            raw.trim_start_matches('\u{feff}')
                .lines()
                .next()
                .map(|l| l.trim().to_string())
        })
        .filter(|s| !s.is_empty());

    // Pick the newest known tag across VERSION.txt, BUILD.txt Release:, and the compiled launcher tag
    // so both in-app updates and manual zip extractions always show the accurate version.
    let mut best = LAUNCHER_TAG.to_string();
    for candidate in [version_file, build_release].into_iter().flatten() {
        if compare_tag_semver(&candidate, &best) == Ordering::Greater {
            best = candidate;
        }
    }

    InstalledVersion { tag: best, commit }
}

/// Compares the locally installed tag against the latest GitHub release tag.
pub fn check_availability(installed: &InstalledVersion, remote: &ReleaseInfo) -> UpdateAvailability {
    if installed.tag.eq_ignore_ascii_case(remote.tag_name.trim()) {
        return UpdateAvailability::UpToDate;
    }
    match compare_tag_semver(&remote.tag_name, &installed.tag) {
        Ordering::Greater => UpdateAvailability::Available,
        Ordering::Less => UpdateAvailability::Ahead,
        Ordering::Equal => {
            if installed.tag.eq_ignore_ascii_case(remote.tag_name.trim()) {
                UpdateAvailability::UpToDate
            } else {
                UpdateAvailability::Available
            }
        }
    }
}

fn parse_build_commit(raw: &str) -> Option<String> {
    for line in raw.lines() {
        if let Some(rest) = line.trim().strip_prefix("Commit:") {
            let sha = rest.trim();
            if !sha.is_empty() {
                return Some(sha.to_string());
            }
        }
    }
    None
}

fn parse_build_release(raw: &str) -> Option<String> {
    for line in raw.lines() {
        if let Some(rest) = line.trim().strip_prefix("Release:") {
            let tag = rest.trim();
            if !tag.is_empty() {
                return Some(tag.to_string());
            }
        }
    }
    None
}

fn parse_semver_tuple(tag: &str) -> Option<(u32, u32, u32)> {
    let trimmed = tag.trim().trim_start_matches(['v', 'V']);
    let numeric = trimmed.split(['-', '+', ' ']).next()?;
    let mut parts = numeric.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next().and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
    Some((major, minor, patch))
}

fn compare_tag_semver(a: &str, b: &str) -> Ordering {
    match (parse_semver_tuple(a), parse_semver_tuple(b)) {
        (Some(va), Some(vb)) => va.cmp(&vb),
        _ => a.trim().cmp(b.trim()),
    }
}

/// Queries GitHub for the latest `larpandoLOQ` release.
///
/// Uses GitHub's public web JSON (`releases/latest` with `Accept: application/json`) and Atom feed
/// (`releases.atom`) FIRST so users behind shared ISP CGNAT IPs never hit the 60 req/hr
/// unauthenticated `api.github.com` 403 rate limit, falling back to the REST API only if needed.
pub fn check_latest_release() -> Result<Option<ReleaseInfo>, String> {
    match check_latest_via_web_and_atom() {
        Ok(Some(rel)) => return Ok(Some(rel)),
        Ok(None) => return Ok(None),
        Err(web_err) => match check_latest_via_rest_api() {
            Ok(res) => return Ok(res),
            Err(_) => return Err(web_err),
        },
    }
}

fn check_latest_via_web_and_atom() -> Result<Option<ReleaseInfo>, String> {
    let ua = format!("larpandoLOQ-launcher/{LAUNCHER_VERSION}");

    // 1. Authoritative latest release tag via github.com (no API rate limit).
    let latest_url = format!("https://github.com/{REPO_SLUG}/releases/latest");
    let web_tag = match ureq::get(&latest_url)
        .set("User-Agent", &ua)
        .set("Accept", "application/json")
        .timeout(Duration::from_secs(12))
        .call()
    {
        Ok(r) => r
            .into_json::<GhWebLatest>()
            .ok()
            .map(|j| j.tag_name.trim().to_string())
            .filter(|s| !s.is_empty()),
        Err(ureq::Error::Status(404, _)) => return Ok(None),
        Err(e) => return Err(format!("Não foi possível consultar o GitHub: {e}")),
    };

    // 2. Fetch public Atom feed for title, publish date, and release notes (also no API rate limit).
    let atom_url = format!("https://github.com/{REPO_SLUG}/releases.atom");
    let atom_xml = ureq::get(&atom_url)
        .set("User-Agent", &ua)
        .timeout(Duration::from_secs(12))
        .call()
        .ok()
        .and_then(|r| r.into_string().ok());

    let parsed_atom = atom_xml
        .as_deref()
        .and_then(|xml| parse_atom_release(xml, web_tag.as_deref()));

    let tag_name = match web_tag.or_else(|| parsed_atom.as_ref().map(|a| a.tag_name.clone())) {
        Some(t) => t,
        None => return Ok(None),
    };

    let zip_name = "larpandoLOQ-pack.zip".to_string();
    let zip_url = format!("https://github.com/{REPO_SLUG}/releases/download/{tag_name}/{zip_name}");
    let zip_size = probe_remote_content_length(&zip_url, &ua);
    let html_url = format!("https://github.com/{REPO_SLUG}/releases/tag/{tag_name}");

    let (name, published_at, body) = match parsed_atom {
        Some(a) => (a.title, a.updated, a.body),
        None => (format!("larpandoLOQ {tag_name}"), None, String::new()),
    };

    Ok(Some(ReleaseInfo {
        tag_name,
        name,
        body,
        published_at,
        html_url,
        zip_url: Some(zip_url),
        zip_name: Some(zip_name),
        zip_size,
    }))
}

fn check_latest_via_rest_api() -> Result<Option<ReleaseInfo>, String> {
    let url = format!("https://api.github.com/repos/{REPO_SLUG}/releases/latest");
    let resp = ureq::get(&url)
        .set("User-Agent", &format!("larpandoLOQ-launcher/{LAUNCHER_VERSION}"))
        .set("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(12))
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
                body: rel.body.unwrap_or_default(),
                published_at: rel.published_at,
                html_url: rel.html_url,
                zip_url: asset.map(|a| a.browser_download_url.clone()),
                zip_name: asset.map(|a| a.name.clone()),
                zip_size: asset.and_then(|a| a.size),
            }))
        }
        Err(ureq::Error::Status(404, _)) => Ok(None),
        Err(e) => Err(format!("Não foi possível consultar o GitHub: {e}")),
    }
}

fn probe_remote_content_length(url: &str, ua: &str) -> Option<u64> {
    let resp = ureq::head(url)
        .set("User-Agent", ua)
        .timeout(Duration::from_secs(5))
        .call()
        .ok()?;
    resp.header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok())
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AtomReleaseEntry {
    tag_name: String,
    title: String,
    updated: Option<String>,
    body: String,
}

fn parse_atom_release(xml: &str, wanted_tag: Option<&str>) -> Option<AtomReleaseEntry> {
    let mut first: Option<AtomReleaseEntry> = None;
    let mut rest = xml;
    while let Some(start) = rest.find("<entry>") {
        let after_start = &rest[start + "<entry>".len()..];
        let Some(end) = after_start.find("</entry>") else {
            break;
        };
        let entry_xml = &after_start[..end];
        rest = &after_start[end + "</entry>".len()..];

        let tag_name = extract_tag_from_atom_entry(entry_xml)?;
        let title = extract_xml_tag_text(entry_xml, "title")
            .map(|s| decode_html_entities(&s))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("larpandoLOQ {tag_name}"));
        let updated = extract_xml_tag_text(entry_xml, "updated").filter(|s| !s.is_empty());
        let body = extract_xml_tag_text(entry_xml, "content")
            .map(|s| decode_html_entities(&html_to_plain_notes(&decode_html_entities(&s))))
            .unwrap_or_default();

        let parsed = AtomReleaseEntry {
            tag_name,
            title,
            updated,
            body,
        };
        if let Some(target) = wanted_tag {
            if parsed.tag_name.eq_ignore_ascii_case(target) {
                return Some(parsed);
            }
        }
        if first.is_none() {
            first = Some(parsed);
        }
    }
    first
}

fn extract_tag_from_atom_entry(entry_xml: &str) -> Option<String> {
    if let Some(idx) = entry_xml.find("/releases/tag/") {
        let tail = &entry_xml[idx + "/releases/tag/".len()..];
        let end = tail.find(['"', '\'', '<', ' ', '&']).unwrap_or(tail.len());
        let tag = tail[..end].trim();
        if !tag.is_empty() {
            return Some(tag.to_string());
        }
    }
    if let Some(id_text) = extract_xml_tag_text(entry_xml, "id")
        && let Some(tag) = id_text.rsplit('/').next()
        && !tag.is_empty()
    {
        return Some(tag.trim().to_string());
    }
    None
}

fn extract_xml_tag_text(xml: &str, tag: &str) -> Option<String> {
    let open_prefix = format!("<{tag}");
    let close_tag = format!("</{tag}>");
    let start_idx = xml.find(&open_prefix)?;
    let after_open = &xml[start_idx + open_prefix.len()..];
    let gt_idx = after_open.find('>')?;
    let content_start = &after_open[gt_idx + 1..];
    let end_idx = content_start.find(&close_tag)?;
    Some(content_start[..end_idx].trim().to_string())
}

fn decode_html_entities(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
}

fn html_to_plain_notes(html: &str) -> String {
    // Preserve readable structure from GitHub's Atom HTML release notes before stripping tags.
    let structured = html
        .replace("<li", "\n- <li")
        .replace("</li>", "\n")
        .replace("</p>", "\n")
        .replace("</h3>", "\n")
        .replace("</h2>", "\n")
        .replace("</h1>", "\n")
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n");

    let mut out = String::with_capacity(structured.len());
    let mut in_tag = false;
    for ch in structured.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

/// Downloads a release `.zip` from GitHub with live progress reporting, safely extracts runtime
/// files + swaps `larpandoLOQ-launcher.exe` in place, writes `VERSION.txt` and the post-update
/// confirmation notice, and prepares the launcher for an automatic restart.
pub fn download_and_install_release<F>(
    rel: &ReleaseInfo,
    installed: &InstalledVersion,
    root: &Path,
    mut on_progress: F,
) -> Result<InstallOutcome, String>
where
    F: FnMut(UpdateProgress),
{
    if hardware::is_process_running("larp.exe") {
        return Err(
            "O jogo (larp.exe) ainda está aberto! Feche o jogo antes de instalar a atualização."
                .into(),
        );
    }

    let Some(zip_url) = rel.zip_url.as_deref() else {
        return Err("Esta release no GitHub não possui pacote .zip anexado.".into());
    };
    if !is_allowed_download_url(zip_url) {
        return Err("URL de download fora do repositório oficial Ryannzadas/larpandoLOQ.".into());
    }

    let resp = ureq::get(zip_url)
        .set("User-Agent", &format!("larpandoLOQ-launcher/{LAUNCHER_VERSION}"))
        .timeout(Duration::from_secs(120))
        .call()
        .map_err(|e| format!("Falha no download da release: {e}"))?;

    let total_bytes = resp
        .header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok())
        .or(rel.zip_size);

    on_progress(UpdateProgress::Downloading {
        downloaded: 0,
        total: total_bytes,
    });

    let mut reader = resp.into_reader();
    let mut bytes = Vec::with_capacity(total_bytes.unwrap_or(0).min(64 * 1024 * 1024) as usize);
    let mut buf = [0u8; 64 * 1024];
    let mut last_reported: u64 = 0;

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Falha ao baixar pacote .zip: {e}"))?;
        if n == 0 {
            break;
        }
        if bytes.len().saturating_add(n) > MAX_DOWNLOAD_BYTES {
            return Err("Pacote .zip excede o limite máximo de segurança (256 MB).".into());
        }
        bytes.extend_from_slice(&buf[..n]);
        let downloaded = bytes.len() as u64;
        if downloaded.saturating_sub(last_reported) >= 128 * 1024 {
            last_reported = downloaded;
            on_progress(UpdateProgress::Downloading {
                downloaded,
                total: total_bytes,
            });
        }
    }
    on_progress(UpdateProgress::Downloading {
        downloaded: bytes.len() as u64,
        total: total_bytes.or(Some(bytes.len() as u64)),
    });

    let current_exe = std::env::current_exe().ok();
    let summary = extract_safe_update_with_self_swap(
        &bytes,
        root,
        current_exe.as_deref(),
        &mut on_progress,
    )?;

    // Record installed tag cleanly so even older zips without `Release:` in BUILD.txt know their exact tag.
    fs::write(root.join(VERSION_FILE), format!("{}\r\n", rel.tag_name.trim()))
        .map_err(|e| format!("Falha ao gravar {VERSION_FILE}: {e}"))?;

    let updated_commit = fs::read_to_string(root.join("BUILD.txt"))
        .ok()
        .as_deref()
        .and_then(parse_build_commit);

    let was_reinstall = installed.tag.eq_ignore_ascii_case(rel.tag_name.trim());
    let notice = AppliedUpdateNotice {
        from_version: installed.tag.clone(),
        to_tag: rel.tag_name.clone(),
        to_name: rel.name.clone(),
        commit: updated_commit,
        files_updated: summary.files_updated,
        launcher_updated: summary.launcher_updated,
        release_notes: rel.body.clone(),
        was_reinstall,
    };
    write_post_update_notice(root, &notice)?;

    on_progress(UpdateProgress::Restarting {
        to_tag: rel.tag_name.clone(),
    });

    let relaunch_exe = if root.join(LAUNCHER_EXE_NAME).is_file() {
        root.join(LAUNCHER_EXE_NAME)
    } else if let Some(exe) = current_exe {
        exe
    } else {
        root.join(LAUNCHER_EXE_NAME)
    };

    Ok(InstallOutcome { relaunch_exe })
}

/// Spawns the newly installed launcher executable so this older instance can close cleanly.
pub fn spawn_relaunch(relaunch_exe: &Path, root: &Path) -> Result<(), String> {
    Command::new(relaunch_exe)
        .current_dir(root)
        .arg("--post-update")
        .spawn()
        .map(|_| ())
        .map_err(|e| {
            format!(
                "Arquivos atualizados, mas não consegui reiniciar {} automaticamente: {e}",
                relaunch_exe.display()
            )
        })
}

/// Removes leftover `larpandoLOQ-launcher.exe.old` / `.new` files on startup in a background thread
/// (with brief retries while the previous launcher instance finishes closing).
pub fn cleanup_old_launcher_binary_async(root: PathBuf) {
    std::thread::spawn(move || {
        let stale_files = [
            root.join(format!("{LAUNCHER_EXE_NAME}.old")),
            root.join(format!("{LAUNCHER_EXE_NAME}.new")),
        ];
        for attempt in 0..16 {
            let mut any_remaining = false;
            for path in &stale_files {
                if path.exists() && fs::remove_file(path).is_err() {
                    any_remaining = true;
                }
            }
            if !any_remaining {
                break;
            }
            if attempt < 15 {
                std::thread::sleep(Duration::from_millis(250));
            }
        }
    });
}

/// Reads and consumes the one-shot post-update confirmation notice left by the previous launcher.
pub fn take_post_update_notice(root: &Path) -> Option<AppliedUpdateNotice> {
    let path = root.join(UPDATE_NOTICE_FILE);
    let raw = fs::read_to_string(&path).ok()?;
    let _ = fs::remove_file(&path);
    serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()
}

fn write_post_update_notice(root: &Path, notice: &AppliedUpdateNotice) -> Result<(), String> {
    let json = serde_json::to_string_pretty(notice).map_err(|e| e.to_string())?;
    fs::write(root.join(UPDATE_NOTICE_FILE), json)
        .map_err(|e| format!("Falha ao salvar registro da atualização: {e}"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ExtractSummary {
    files_updated: usize,
    launcher_updated: bool,
}

/// Extracts only whitelisted runtime files (`bin/larp.exe`, `bin/shader-replace/*`, `BUILD.txt`,
/// `VERSION.txt`, `README-AMIGOS.txt`, and `larpandoLOQ-launcher.exe`) from an in-memory zip archive,
/// rejecting path traversal and safely swapping the running launcher executable on Windows.
fn extract_safe_update_with_self_swap<F>(
    zip_bytes: &[u8],
    root: &Path,
    current_exe: Option<&Path>,
    on_progress: &mut F,
) -> Result<ExtractSummary, String>
where
    F: FnMut(UpdateProgress),
{
    let reader = Cursor::new(zip_bytes);
    let mut archive = zip::ZipArchive::new(reader).map_err(|e| format!("Zip inválido: {e}"))?;

    // First pass: collect whitelisted entries so we know the exact count and validate before writing.
    let mut plan: Vec<(usize, String)> = Vec::new();
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let Some(rel) = entry.enclosed_name() else {
            continue;
        };
        let norm = rel.to_string_lossy().replace('\\', "/");
        if let Some(target_rel) = map_whitelisted_entry(&norm) {
            plan.push((i, target_rel.to_string()));
        }
    }

    if plan.is_empty() {
        return Err("O arquivo zip não continha arquivos válidos do larpandoLOQ.".into());
    }

    let total = plan.len();
    let mut updated = 0usize;
    let mut launcher_updated = false;

    for (step, (index, target_rel)) in plan.into_iter().enumerate() {
        on_progress(UpdateProgress::Extracting {
            current: step + 1,
            total,
            file_name: target_rel.clone(),
        });

        let mut entry = archive.by_index(index).map_err(|e| e.to_string())?;
        let dest = root.join(&target_rel);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }

        if target_rel.eq_ignore_ascii_case(LAUNCHER_EXE_NAME) {
            swap_running_executable(&mut entry, &dest, current_exe)?;
            launcher_updated = true;
        } else {
            write_file_atomically(&mut entry, &dest)?;
        }
        updated += 1;
    }

    Ok(ExtractSummary {
        files_updated: updated,
        launcher_updated,
    })
}

/// Writes an entry to a sibling `.new` temp file and renames it into place so interrupted writes
/// or locked binaries (`bin/larp.exe`) never leave half-written files behind.
fn write_file_atomically(reader: &mut dyn Read, dest: &Path) -> Result<(), String> {
    let tmp = sibling_with_suffix(dest, ".new");
    {
        let mut out = File::create(&tmp)
            .map_err(|e| format!("Falha ao preparar {}: {e}", dest.display()))?;
        io::copy(reader, &mut out)
            .map_err(|e| format!("Falha ao extrair {}: {e}", dest.display()))?;
        out.flush().map_err(|e| e.to_string())?;
    }

    match fs::rename(&tmp, dest) {
        Ok(()) => Ok(()),
        Err(rename_err) => {
            // Fallback for filesystems where rename over existing fails; clean up temp file on error.
            let _ = fs::remove_file(dest);
            if let Err(retry_err) = fs::rename(&tmp, dest) {
                let _ = fs::remove_file(&tmp);
                return Err(format!(
                    "Falha ao substituir {} (arquivo em uso?): {rename_err} / {retry_err}",
                    dest.display()
                ));
            }
            Ok(())
        }
    }
}

/// Safely replaces `larpandoLOQ-launcher.exe` even while it is currently executing on Windows:
/// stages `.new`, renames live `.exe` → `.old` (allowed on NTFS for running images), then moves
/// `.new` → `.exe`, rolling back `.old` → `.exe` if anything goes wrong.
fn swap_running_executable(
    reader: &mut dyn Read,
    dest: &Path,
    current_exe: Option<&Path>,
) -> Result<(), String> {
    let staged = sibling_with_suffix(dest, ".new");
    {
        let mut out = File::create(&staged)
            .map_err(|e| format!("Falha ao preparar novo launcher: {e}"))?;
        io::copy(reader, &mut out)
            .map_err(|e| format!("Falha ao extrair novo launcher: {e}"))?;
        out.flush().map_err(|e| e.to_string())?;
    }

    let is_replacing_self = current_exe.is_some_and(|cur| paths_same_file(cur, dest));
    if !dest.exists() || !is_replacing_self {
        return match fs::rename(&staged, dest) {
            Ok(()) => Ok(()),
            Err(e) => {
                let _ = fs::remove_file(&staged);
                Err(format!("Falha ao atualizar {}: {e}", dest.display()))
            }
        };
    }

    let backup = sibling_with_suffix(dest, ".old");
    if backup.exists() {
        let _ = fs::remove_file(&backup);
    }

    if let Err(e) = fs::rename(dest, &backup) {
        let _ = fs::remove_file(&staged);
        return Err(format!(
            "Não foi possível preparar a troca do launcher em execução ({e}). Feche e extraia manualmente."
        ));
    }

    if let Err(e) = fs::rename(&staged, dest) {
        // Roll back immediately so the user is never left without `larpandoLOQ-launcher.exe`.
        let _ = fs::rename(&backup, dest);
        let _ = fs::remove_file(&staged);
        return Err(format!(
            "Falha ao colocar o novo launcher no lugar ({e}); versão anterior restaurada."
        ));
    }

    Ok(())
}

fn sibling_with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

fn paths_same_file(a: &Path, b: &Path) -> bool {
    if let (Ok(ca), Ok(cb)) = (fs::canonicalize(a), fs::canonicalize(b)) {
        return ca == cb;
    }
    a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())
}

fn is_allowed_download_url(url: &str) -> bool {
    url.starts_with("https://github.com/Ryannzadas/larpandoLOQ/")
        || url.starts_with("https://objects.githubusercontent.com/")
        || url.starts_with("https://release-assets.githubusercontent.com/")
}

fn map_whitelisted_entry(norm_path: &str) -> Option<&str> {
    // Support zips with either root layout (`bin/larp.exe`) or single top-level folder (`larpandoLOQ/bin/larp.exe`).
    let candidates = [
        norm_path,
        norm_path.split_once('/').map_or(norm_path, |(_, rest)| rest),
    ];
    for c in candidates {
        if c == "bin/larp.exe"
            || c == "BUILD.txt"
            || c == VERSION_FILE
            || c == "README-AMIGOS.txt"
            || c.eq_ignore_ascii_case(LAUNCHER_EXE_NAME)
            || c.starts_with("bin/shader-replace/")
        {
            return Some(if c.eq_ignore_ascii_case(LAUNCHER_EXE_NAME) {
                LAUNCHER_EXE_NAME
            } else {
                c
            });
        }
        if c == "larp.exe" {
            return Some("bin/larp.exe");
        }
    }
    None
}

/// Cleans GitHub Markdown release notes into concise plain-text bullet lines for the launcher UI.
pub fn summarize_release_notes(body: &str, max_lines: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for raw in body.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("---")
            || trimmed.starts_with("```")
            || trimmed.starts_with('|')
        {
            continue;
        }
        let cleaned = trimmed
            .trim_start_matches('#')
            .trim()
            .replace("**", "")
            .replace('`', "");
        if cleaned.is_empty() {
            continue;
        }
        lines.push(cleaned);
        if lines.len() >= max_lines {
            break;
        }
    }
    lines
}

/// Formats a byte count cleanly in MB for progress indicators.
pub fn format_mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
}

/// Converts a GitHub ISO-8601 timestamp (`2026-12-11T...`) to `DD/MM/YYYY`.
pub fn format_release_date(iso: &str) -> Option<String> {
    let date = iso.split('T').next()?;
    let mut parts = date.split('-');
    let y = parts.next()?;
    let m = parts.next()?;
    let d = parts.next()?;
    if y.len() == 4 && m.len() == 2 && d.len() == 2 {
        Some(format!("{d}/{m}/{y}"))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::write::SimpleFileOptions;

    #[test]
    fn whitelist_allows_runtime_and_launcher_and_rejects_saves_and_configs() {
        assert_eq!(map_whitelisted_entry("bin/larp.exe"), Some("bin/larp.exe"));
        assert_eq!(
            map_whitelisted_entry("larpandoLOQ-launcher.exe"),
            Some("larpandoLOQ-launcher.exe")
        );
        assert_eq!(
            map_whitelisted_entry("larpandoLOQ-v1/larpandoLOQ-launcher.exe"),
            Some("larpandoLOQ-launcher.exe")
        );
        assert_eq!(
            map_whitelisted_entry("larpandoLOQ-v1/README-AMIGOS.txt"),
            Some("README-AMIGOS.txt")
        );
        assert_eq!(
            map_whitelisted_entry("larpandoLOQ-v1/bin/shader-replace/no-rt/a.dxil"),
            Some("bin/shader-replace/no-rt/a.dxil")
        );
        assert_eq!(map_whitelisted_entry("larpandoLOQ-v1/BUILD.txt"), Some("BUILD.txt"));
        assert_eq!(map_whitelisted_entry("VERSION.txt"), Some("VERSION.txt"));
        assert_eq!(map_whitelisted_entry("options.ini"), None);
        assert_eq!(map_whitelisted_entry("user.env"), None);
        assert_eq!(map_whitelisted_entry("launcher.json"), None);
        assert_eq!(map_whitelisted_entry("game-dir.txt"), None);
        assert_eq!(map_whitelisted_entry("data/7952987A/saves/slot1.sav"), None);
        assert_eq!(map_whitelisted_entry("cache/pso.bin"), None);
    }

    #[test]
    fn semver_tag_comparison_detects_newer_same_and_ahead() {
        let installed = InstalledVersion {
            tag: "v0.1.3-loq".into(),
            commit: Some("4b799720".into()),
        };
        let make_rel = |tag: &str| ReleaseInfo {
            tag_name: tag.into(),
            name: tag.into(),
            body: String::new(),
            published_at: None,
            html_url: String::new(),
            zip_url: None,
            zip_name: None,
            zip_size: None,
        };
        assert_eq!(
            check_availability(&installed, &make_rel("v0.1.4-loq")),
            UpdateAvailability::Available
        );
        assert_eq!(
            check_availability(&installed, &make_rel("v0.2.0-loq")),
            UpdateAvailability::Available
        );
        assert_eq!(
            check_availability(&installed, &make_rel("v0.1.3-loq")),
            UpdateAvailability::UpToDate
        );
        assert_eq!(
            check_availability(&installed, &make_rel("v0.1.2-loq")),
            UpdateAvailability::Ahead
        );
    }

    #[test]
    fn extract_swaps_running_launcher_and_preserves_user_files() {
        let dir = std::env::temp_dir().join(format!(
            "larpando-updater-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bin")).unwrap();
        fs::write(dir.join("options.ini"), "stream_budget = 3200\n").unwrap();
        let launcher_path = dir.join(LAUNCHER_EXE_NAME);
        fs::write(&launcher_path, b"OLD_LAUNCHER_BYTES").unwrap();

        // Build an in-memory release zip containing launcher, larp.exe, BUILD.txt, and a disallowed options.ini.
        let mut zip_buf = Cursor::new(Vec::new());
        {
            let mut zw = zip::ZipWriter::new(&mut zip_buf);
            let opts = SimpleFileOptions::default();
            zw.start_file("larpandoLOQ-launcher.exe", opts).unwrap();
            zw.write_all(b"NEW_LAUNCHER_BYTES").unwrap();
            zw.start_file("bin/larp.exe", opts).unwrap();
            zw.write_all(b"NEW_LARP_EXE").unwrap();
            zw.start_file("BUILD.txt", opts).unwrap();
            zw.write_all(b"Release: v9.9.9-loq\nCommit: deadbeef1234\n").unwrap();
            zw.start_file("options.ini", opts).unwrap();
            zw.write_all(b"SHOULD_NOT_OVERWRITE").unwrap();
            zw.finish().unwrap();
        }

        let mut progress_steps = 0usize;
        let summary = extract_safe_update_with_self_swap(
            zip_buf.get_ref(),
            &dir,
            Some(&launcher_path),
            &mut |_| progress_steps += 1,
        )
        .expect("extract succeeded");

        assert_eq!(summary.files_updated, 3);
        assert!(summary.launcher_updated);
        assert_eq!(progress_steps, 3);
        assert_eq!(fs::read(&launcher_path).unwrap(), b"NEW_LAUNCHER_BYTES");
        assert_eq!(
            fs::read(dir.join(format!("{LAUNCHER_EXE_NAME}.old"))).unwrap(),
            b"OLD_LAUNCHER_BYTES"
        );
        assert_eq!(fs::read(dir.join("bin/larp.exe")).unwrap(), b"NEW_LARP_EXE");
        // User config must remain completely untouched.
        assert_eq!(
            fs::read_to_string(dir.join("options.ini")).unwrap(),
            "stream_budget = 3200\n"
        );

        let installed = read_installed_version(&dir);
        assert_eq!(installed.tag, "v9.9.9-loq");
        assert_eq!(installed.short_commit(), Some("deadbeef"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn post_update_notice_is_consumed_once() {
        let dir = std::env::temp_dir().join(format!("larpando-notice-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let notice = AppliedUpdateNotice {
            from_version: "v0.1.3-loq".into(),
            to_tag: "v0.1.4-loq".into(),
            to_name: "larpandoLOQ v0.1.4-loq".into(),
            commit: Some("4b799720".into()),
            files_updated: 6,
            launcher_updated: true,
            release_notes: "### O que mudou\n- Auto-update com reinício".into(),
            was_reinstall: false,
        };
        write_post_update_notice(&dir, &notice).unwrap();

        assert_eq!(take_post_update_notice(&dir), Some(notice));
        assert_eq!(take_post_update_notice(&dir), None);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn summarize_release_notes_strips_markdown_cleanly() {
        let md = "### Novidades\n- **Auto-update** com `reinício`\n---\n| Col |\n|---|\n- Fix 2";
        let out = summarize_release_notes(md, 4);
        assert_eq!(out, vec!["Novidades", "- Auto-update com reinício", "- Fix 2"]);
    }

    #[test]
    fn atom_feed_parser_extracts_tag_title_date_and_clean_notes() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <entry>
    <id>tag:github.com,2008:Repository/1491573214/v0.1.5-loq</id>
    <updated>2026-12-11T18:50:00Z</updated>
    <link rel="alternate" type="text/html" href="https://github.com/Ryannzadas/larpandoLOQ/releases/tag/v0.1.5-loq"/>
    <title>larpandoLOQ v0.1.5-loq (Sem limite 403)</title>
    <content type="html">&lt;h3&gt;Novidades&lt;/h3&gt;&lt;ul&gt;&lt;li&gt;&lt;strong&gt;Sem erro 403:&lt;/strong&gt; checa via Atom &amp;amp; Web.&lt;/li&gt;&lt;/ul&gt;</content>
  </entry>
</feed>"#;
        let parsed = parse_atom_release(xml, Some("v0.1.5-loq")).expect("atom entry");
        assert_eq!(parsed.tag_name, "v0.1.5-loq");
        assert_eq!(parsed.title, "larpandoLOQ v0.1.5-loq (Sem limite 403)");
        assert_eq!(parsed.updated.as_deref(), Some("2026-12-11T18:50:00Z"));
        let notes = summarize_release_notes(&parsed.body, 4);
        assert_eq!(notes, vec!["Novidades", "- Sem erro 403: checa via Atom & Web."]);
    }
}
