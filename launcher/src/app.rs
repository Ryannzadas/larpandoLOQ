//! Tauri shell: shared launcher state, the commands the web UI calls, and the `state` / `toast`
//! events the backend pushes back. All game, config, hardware and update logic lives in the
//! existing modules; this file only wires them to the window.

use crate::config::{LauncherConfig, TITLE_DATA_DIR};
use crate::hardware::{self, SystemSnapshot};
use crate::profiles::HardwarePreset;
use crate::runner;
use crate::updater::{
    self, AppliedUpdateNotice, InstalledVersion, ReleaseInfo, UpdateAvailability, UpdateProgress,
};
use serde::Serialize;
use std::path::PathBuf;
use std::process::Child;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

const HYDRA_LABS_URL: &str = "https://hydra-labs-studio.vercel.app";
const REPO_URL: &str = "https://github.com/Ryannzadas/larpandoLOQ";

struct Core {
    root: PathBuf,
    cfg: LauncherConfig,
    snap: Option<SystemSnapshot>,
    installed: InstalledVersion,
    notice: Option<AppliedUpdateNotice>,
    log_tail: String,
    probing: bool,
    child: Option<Child>,
    release: Option<ReleaseInfo>,
    release_err: Option<String>,
    checking: bool,
    installing: bool,
    progress: Option<ProgressView>,
}

type Shared = Arc<Mutex<Core>>;

fn lock(shared: &Shared) -> MutexGuard<'_, Core> {
    shared.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

// ---------------------------------------------------------------------------------------------
// View model sent to the UI
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgressView {
    stage: u8,
    target_tag: String,
    headline: String,
    detail: String,
    fraction: f32,
    bar_text: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PresetView {
    index: usize,
    name: &'static str,
    summary: &'static str,
    active: bool,
    recommended: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ReleaseView {
    tag: String,
    name: String,
    date: Option<String>,
    package: Option<String>,
    size: Option<String>,
    has_zip: bool,
    notes: Vec<String>,
    url: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct NoticeView {
    title: String,
    badge: String,
    detail: String,
    notes: Vec<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct View {
    root: String,
    cfg: LauncherConfig,
    snap: Option<SystemSnapshot>,
    power_balanced: bool,
    missing: Vec<&'static str>,
    runtime_ok: usize,
    runtime_total: usize,
    warnings: usize,
    game_dir_valid: bool,
    can_launch: bool,
    running: bool,
    probing: bool,
    installed_tag: String,
    installed_commit: Option<String>,
    launcher_version: &'static str,
    availability: Option<&'static str>,
    release: Option<ReleaseView>,
    release_err: Option<String>,
    checking: bool,
    installing: bool,
    progress: Option<ProgressView>,
    notice: Option<NoticeView>,
    log_tail: String,
    presets: Vec<PresetView>,
}

impl Core {
    fn availability(&self) -> Option<UpdateAvailability> {
        self.release
            .as_ref()
            .map(|rel| updater::check_availability(&self.installed, rel))
    }

    fn missing(&self) -> Vec<&'static str> {
        self.snap
            .as_ref()
            .map(SystemSnapshot::missing_runtime_parts)
            .unwrap_or_default()
    }

    fn can_launch(&self) -> bool {
        !self.installing && self.child.is_none() && self.cfg.game_dir_valid() && self.missing().is_empty()
    }

    fn view(&self) -> View {
        let snap = self.snap.as_ref();
        let missing = self.missing();
        let runtime_ok = snap.map_or(0, |s| {
            [s.has_larp_exe, s.has_d3d12_agility, s.has_dlss, s.has_fsr, s.has_shader_replace]
                .iter()
                .filter(|ok| **ok)
                .count()
        });
        let power_balanced = snap.is_some_and(SystemSnapshot::power_plan_is_balanced);
        let warnings = snap.map_or(0, |s| {
            [
                s.in_onedrive,
                s.nvidia_overlay_running,
                power_balanced,
                s.nv_profile_ok == Some(false),
                !missing.is_empty() || !self.cfg.game_dir_valid(),
            ]
            .iter()
            .filter(|w| **w)
            .count()
        });
        let recommended = snap.map(|s| HardwarePreset::recommend(s.gpu_vram_mb));

        View {
            root: self.root.display().to_string(),
            cfg: self.cfg.clone(),
            snap: self.snap.clone(),
            power_balanced,
            missing: missing.clone(),
            runtime_ok,
            runtime_total: 5,
            warnings,
            game_dir_valid: self.cfg.game_dir_valid(),
            can_launch: self.can_launch(),
            running: self.child.is_some(),
            probing: self.probing,
            installed_tag: self.installed.tag.clone(),
            installed_commit: self.installed.short_commit().map(str::to_string),
            launcher_version: updater::LAUNCHER_VERSION,
            availability: self.availability().map(|a| match a {
                UpdateAvailability::Available => "available",
                UpdateAvailability::UpToDate => "uptodate",
                UpdateAvailability::Ahead => "ahead",
            }),
            release: self.release.as_ref().map(release_view),
            release_err: self.release_err.clone(),
            checking: self.checking,
            installing: self.installing,
            progress: self.progress.clone(),
            notice: self.notice.as_ref().map(notice_view),
            log_tail: self.log_tail.clone(),
            presets: HardwarePreset::ALL
                .iter()
                .enumerate()
                .map(|(index, &p)| PresetView {
                    index,
                    name: p.name(),
                    summary: p.summary(),
                    active: self.cfg.active_profile == p.name(),
                    recommended: recommended == Some(p),
                })
                .collect(),
        }
    }
}

fn release_view(rel: &ReleaseInfo) -> ReleaseView {
    ReleaseView {
        tag: rel.tag_name.clone(),
        name: rel.name.clone(),
        date: rel.published_at.as_deref().and_then(updater::format_release_date),
        package: rel.zip_name.clone(),
        size: rel.zip_size.map(updater::format_mb),
        has_zip: rel.zip_url.is_some(),
        notes: updater::summarize_release_notes(&rel.body, 8),
        url: rel.html_url.clone(),
    }
}

fn notice_view(n: &AppliedUpdateNotice) -> NoticeView {
    let sha = n
        .commit
        .as_deref()
        .map(|s| if s.len() >= 8 { &s[..8] } else { s })
        .unwrap_or("rtx2050");
    let scope = if n.launcher_updated {
        "launcher + bin\\larp.exe"
    } else {
        "bin\\larp.exe"
    };
    NoticeView {
        title: if n.was_reinstall {
            "Reinstalação aplicada".into()
        } else {
            "Atualização aplicada".into()
        },
        badge: if n.was_reinstall {
            n.to_tag.clone()
        } else {
            format!("{} → {}", n.from_version, n.to_tag)
        },
        detail: format!(
            "{} · build {} · {} arquivos ({}) · saves, cache e configs intactos.",
            n.to_name, sha, n.files_updated, scope
        ),
        notes: updater::summarize_release_notes(&n.release_notes, 3),
    }
}

fn progress_view(target_tag: &str, p: &UpdateProgress) -> ProgressView {
    match p {
        UpdateProgress::Downloading { downloaded, total } => {
            let total = total.filter(|&t| t > 0);
            let fraction = total.map_or(0.12, |t| (*downloaded as f32 / t as f32).clamp(0.0, 1.0));
            let bar_text = match total {
                Some(t) => format!(
                    "{} / {}",
                    updater::format_mb(*downloaded),
                    updater::format_mb(t)
                ),
                None => updater::format_mb(*downloaded),
            };
            ProgressView {
                stage: 1,
                target_tag: target_tag.into(),
                headline: format!("Baixando {target_tag}"),
                detail: "Conectado ao GitHub Releases (Ryannzadas/larpandoLOQ).".into(),
                fraction,
                bar_text,
            }
        }
        UpdateProgress::Extracting { current, total, file_name } => ProgressView {
            stage: 2,
            target_tag: target_tag.into(),
            headline: format!("Instalando {target_tag}"),
            detail: format!("Atualizando {file_name}"),
            fraction: if *total > 0 {
                (*current as f32 / *total as f32).clamp(0.0, 1.0)
            } else {
                0.5
            },
            bar_text: format!("{current} / {total} arquivos"),
        },
        UpdateProgress::Restarting { to_tag } => ProgressView {
            stage: 3,
            target_tag: target_tag.into(),
            headline: format!("{to_tag} instalado"),
            detail: "Reiniciando o launcher automaticamente…".into(),
            fraction: 1.0,
            bar_text: "Reiniciando…".into(),
        },
    }
}

// ---------------------------------------------------------------------------------------------
// Events
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Serialize)]
struct Toast {
    kind: &'static str,
    msg: String,
}

fn emit_state(app: &AppHandle) {
    let shared = app.state::<Shared>();
    let view = lock(&shared).view();
    let _ = app.emit("state", view);
}

fn toast(app: &AppHandle, kind: &'static str, msg: impl Into<String>) {
    let _ = app.emit("toast", Toast { kind, msg: msg.into() });
}

// ---------------------------------------------------------------------------------------------
// Background jobs
// ---------------------------------------------------------------------------------------------

fn spawn_probe(app: &AppHandle) {
    let shared = app.state::<Shared>().inner().clone();
    let root = {
        let mut core = lock(&shared);
        if core.probing {
            return;
        }
        core.probing = true;
        core.root.clone()
    };
    emit_state(app);
    let app = app.clone();
    std::thread::spawn(move || {
        let snap = SystemSnapshot::probe(&root);
        let tail = hardware::tail_latest_play_log(&root, 80);
        let installed = updater::read_installed_version(&root);
        {
            let mut core = lock(&shared);
            core.snap = Some(snap);
            core.log_tail = tail;
            core.installed = installed;
            core.probing = false;
        }
        emit_state(&app);
    });
}

fn spawn_release_check(app: &AppHandle, silent: bool) {
    let shared = app.state::<Shared>().inner().clone();
    {
        let mut core = lock(&shared);
        if core.checking {
            return;
        }
        core.checking = true;
        if !silent {
            core.release_err = None;
        }
    }
    emit_state(app);
    let app = app.clone();
    std::thread::spawn(move || {
        let result = updater::check_latest_release();
        let message = {
            let mut core = lock(&shared);
            core.checking = false;
            match result {
                Ok(Some(rel)) => {
                    core.release_err = None;
                    let avail = updater::check_availability(&core.installed, &rel);
                    let msg = if avail == UpdateAvailability::Available {
                        ("info", format!("Nova versão disponível: {} (você está na {}).", rel.tag_name, core.installed.tag))
                    } else {
                        ("ok", format!("Tudo atualizado: você já está na {}.", core.installed.display_label()))
                    };
                    core.release = Some(rel);
                    Some(msg)
                }
                Ok(None) => {
                    core.release_err = None;
                    Some(("info", "Nenhuma release encontrada no GitHub.".to_string()))
                }
                Err(e) => {
                    core.release_err = Some(e.clone());
                    Some(("warn", e))
                }
            }
        };
        emit_state(&app);
        if let Some((kind, msg)) = message.filter(|_| !silent) {
            toast(&app, kind, msg);
        }
    });
}

fn spawn_game_watcher(app: &AppHandle) {
    let shared = app.state::<Shared>().inner().clone();
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(750));
            let exited = {
                let mut core = lock(&shared);
                let Some(child) = core.child.as_mut() else {
                    return;
                };
                match child.try_wait() {
                    Ok(Some(status)) => {
                        core.child = None;
                        runner::finalize_logs(&core.root);
                        Some(status.code().unwrap_or(0))
                    }
                    Ok(None) => None,
                    Err(_) => {
                        core.child = None;
                        Some(-1)
                    }
                }
            };
            if let Some(code) = exited {
                toast(
                    &app,
                    "info",
                    format!("Jogo encerrado (código {code}). Telemetria de FPS e VRAM atualizada."),
                );
                spawn_probe(&app);
                return;
            }
        }
    });
}

/// Runs a blocking admin/system action off the UI thread, then reports the result as a toast.
fn spawn_action<F>(app: &AppHandle, ok_msg: &'static str, job: F)
where
    F: FnOnce(PathBuf) -> Result<(), String> + Send + 'static,
{
    let root = lock(&app.state::<Shared>()).root.clone();
    let app = app.clone();
    std::thread::spawn(move || match job(root) {
        Ok(()) => {
            toast(&app, "ok", ok_msg);
            spawn_probe(&app);
        }
        Err(e) => toast(&app, "warn", e),
    });
}

// ---------------------------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------------------------

#[tauri::command]
fn get_view(state: State<'_, Shared>) -> View {
    lock(&state).view()
}

#[tauri::command]
fn save_config(app: AppHandle, state: State<'_, Shared>, cfg: LauncherConfig) -> Result<(), String> {
    {
        let mut core = lock(&state);
        // The game folder is only changed through `set_game_dir` / `pick_game_dir`.
        let game_dir = core.cfg.game_dir.clone();
        core.cfg = LauncherConfig { game_dir, ..cfg };
        core.cfg.save(&core.root)?;
    }
    emit_state(&app);
    Ok(())
}

#[tauri::command]
fn apply_preset(app: AppHandle, state: State<'_, Shared>, index: usize) -> Result<(), String> {
    let preset = *HardwarePreset::ALL.get(index).ok_or("Perfil desconhecido")?;
    {
        let mut core = lock(&state);
        preset.apply(&mut core.cfg);
        core.cfg.save(&core.root)?;
    }
    emit_state(&app);
    toast(&app, "ok", format!("Perfil \"{}\" aplicado e salvo.", preset.name()));
    Ok(())
}

#[tauri::command]
fn set_game_dir(app: AppHandle, state: State<'_, Shared>, dir: String) -> Result<(), String> {
    {
        let mut core = lock(&state);
        core.cfg.game_dir = dir.trim().to_string();
        core.cfg.save(&core.root)?;
    }
    emit_state(&app);
    Ok(())
}

#[tauri::command]
async fn pick_game_dir(app: AppHandle, state: State<'_, Shared>) -> Result<(), String> {
    let Some(folder) = rfd::FileDialog::new()
        .set_title("Selecione a pasta do jogo")
        .pick_folder()
    else {
        return Ok(());
    };
    {
        let mut core = lock(&state);
        core.cfg.game_dir = folder.to_string_lossy().to_string();
        core.cfg.save(&core.root)?;
    }
    emit_state(&app);
    toast(&app, "ok", "Pasta do jogo vinculada e salva.");
    Ok(())
}

#[tauri::command]
async fn import_dlls(app: AppHandle, state: State<'_, Shared>, with_saves: bool) -> Result<(), String> {
    let Some(src) = rfd::FileDialog::new()
        .set_title("Selecione a pasta de um Larp existente")
        .pick_folder()
    else {
        return Ok(());
    };
    let root = lock(&state).root.clone();
    let msg = runner::import_runtime_dlls(&src, &root, with_saves)?;
    toast(&app, "ok", msg);
    spawn_probe(&app);
    Ok(())
}

#[tauri::command]
fn refresh(app: AppHandle) {
    spawn_probe(&app);
}

#[tauri::command]
fn check_release(app: AppHandle, silent: bool) {
    spawn_release_check(&app, silent);
}

#[tauri::command]
fn launch_game(app: AppHandle, state: State<'_, Shared>) -> Result<(), String> {
    {
        let mut core = lock(&state);
        if core.child.is_some() || core.installing {
            return Ok(());
        }
        core.cfg.save(&core.root)?;
        let child = runner::start_game(&core.root, &core.cfg)?;
        core.child = Some(child);
    }
    emit_state(&app);
    toast(&app, "ok", "Jogo iniciado! Logs ao vivo em logs\\play.log.");
    spawn_game_watcher(&app);
    Ok(())
}

#[tauri::command]
fn install_update(app: AppHandle, state: State<'_, Shared>) -> Result<(), String> {
    let shared = state.inner().clone();
    let (rel, installed, root) = {
        let mut core = lock(&shared);
        if core.installing || core.child.is_some() {
            return Err("Feche o jogo antes de atualizar.".into());
        }
        let rel = core.release.clone().ok_or("Nenhuma versão carregada ainda.")?;
        core.installing = true;
        core.notice = None;
        core.progress = Some(progress_view(
            &rel.tag_name,
            &UpdateProgress::Downloading { downloaded: 0, total: rel.zip_size },
        ));
        (rel, core.installed.clone(), core.root.clone())
    };
    emit_state(&app);

    std::thread::spawn(move || {
        let tag = rel.tag_name.clone();
        let res = updater::download_and_install_release(&rel, &installed, &root, |p| {
            lock(&shared).progress = Some(progress_view(&tag, &p));
            emit_state(&app);
        });
        let res = res.and_then(|outcome| {
            // Short pause so the "Reiniciando" step is visible before the window swaps.
            std::thread::sleep(Duration::from_millis(450));
            updater::spawn_relaunch(&outcome.relaunch_exe, &root)
        });
        match res {
            Ok(()) => {
                std::thread::sleep(Duration::from_millis(500));
                app.exit(0);
            }
            Err(e) => {
                {
                    let mut core = lock(&shared);
                    core.installing = false;
                    core.progress = None;
                }
                emit_state(&app);
                toast(&app, "error", e);
                spawn_probe(&app);
            }
        }
    });
    Ok(())
}

#[tauri::command]
fn dismiss_notice(app: AppHandle, state: State<'_, Shared>) {
    lock(&state).notice = None;
    emit_state(&app);
}

#[tauri::command]
fn nv_profile(app: AppHandle) {
    spawn_action(&app, "Perfil NVIDIA Shader Heap (1024 MiB) aplicado!", |root| {
        runner::apply_nv_profile_admin(&root)
    });
}

#[tauri::command]
fn defender_exclusion(app: AppHandle) {
    spawn_action(&app, "Exclusão do Windows Defender aplicada em cache\\.", |root| {
        runner::add_defender_exclusion_admin(&root)
    });
}

#[tauri::command]
fn open_virtual_memory() {
    runner::open_virtual_memory_settings();
}

/// Opens a fixed, known location. The UI never passes free-form paths or URLs.
#[tauri::command]
fn open_target(state: State<'_, Shared>, target: String) -> Result<(), String> {
    let core = lock(&state);
    let root = core.root.clone();
    let path_or_url = match target.as_str() {
        "saves" => {
            let p = root.join("data").join(TITLE_DATA_DIR).join("saves");
            let _ = std::fs::create_dir_all(&p);
            p.to_string_lossy().to_string()
        }
        "logs" => {
            let p = root.join("logs");
            let _ = std::fs::create_dir_all(&p);
            p.to_string_lossy().to_string()
        }
        "playlog" => root.join("logs").join("play.log").to_string_lossy().to_string(),
        "root" => root.to_string_lossy().to_string(),
        "releases" => updater::RELEASES_URL.to_string(),
        "release" => core
            .release
            .as_ref()
            .map_or_else(|| updater::RELEASES_URL.to_string(), |r| r.html_url.clone()),
        "repo" => REPO_URL.to_string(),
        "hydra" => HYDRA_LABS_URL.to_string(),
        _ => return Err("Destino desconhecido".into()),
    };
    drop(core);
    runner::open_path_or_url(&path_or_url);
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------------------------

pub fn run() {
    let root = runner::runtime_root();
    updater::cleanup_old_launcher_binary_async(root.clone());
    let notice = updater::take_post_update_notice(&root);
    let installed = updater::read_installed_version(&root);
    let cfg = LauncherConfig::load(&root);

    let shared: Shared = Arc::new(Mutex::new(Core {
        root,
        cfg,
        snap: None,
        installed,
        notice,
        log_tail: "Carregando logs…".into(),
        probing: false,
        child: None,
        release: None,
        release_err: None,
        checking: false,
        installing: false,
        progress: None,
    }));

    tauri::Builder::default()
        .manage(shared)
        .setup(|app| {
            let handle = app.handle().clone();
            spawn_probe(&handle);
            spawn_release_check(&handle, true);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_view,
            save_config,
            apply_preset,
            set_game_dir,
            pick_game_dir,
            import_dlls,
            refresh,
            check_release,
            launch_game,
            install_update,
            dismiss_notice,
            nv_profile,
            defender_exclusion,
            open_virtual_memory,
            open_target,
        ])
        .run(tauri::generate_context!())
        .expect("falha ao iniciar o larpandoLOQ Launcher");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_progress_without_total_shows_indeterminate_fraction() {
        let v = progress_view("v1", &UpdateProgress::Downloading { downloaded: 1024, total: None });
        assert_eq!(v.stage, 1);
        assert!(v.fraction > 0.0 && v.fraction < 1.0);
    }

    #[test]
    fn extracting_progress_is_clamped_and_counts_files() {
        let v = progress_view(
            "v1",
            &UpdateProgress::Extracting { current: 12, total: 10, file_name: "bin/larp.exe".into() },
        );
        assert_eq!(v.stage, 2);
        assert!((v.fraction - 1.0).abs() < f32::EPSILON);
        assert_eq!(v.bar_text, "12 / 10 arquivos");
    }
}
