use crate::config::{LauncherConfig, TITLE_DATA_DIR, parse_env};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Launches `bin\larp.exe` directly with the exact environment variables matching `bin\launch.ps1`.
pub fn start_game(root: &Path, cfg: &LauncherConfig) -> Result<Child, String> {
    let larp_exe = root.join("bin").join("larp.exe");
    if !larp_exe.is_file() {
        return Err(format!("Executável não encontrado: {}", larp_exe.display()));
    }
    let title_exe = cfg.game_exe_path();
    if !title_exe.is_file() {
        return Err(format!(
            "Pasta do jogo inválida (não encontrei {} em {})",
            crate::config::TITLE_EXE_NAME,
            cfg.game_dir
        ));
    }

    let cache_dir = root.join("cache");
    let data_dir = root.join("data");
    let logs_dir = root.join("logs");
    let bin_dir = root.join("bin");
    fs::create_dir_all(&cache_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&data_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&logs_dir).map_err(|e| e.to_string())?;

    let log_out = File::create(logs_dir.join("play.log"))
        .map_err(|e| format!("Falha ao abrir logs\\play.log: {e}"))?;
    let log_err = File::create(logs_dir.join("play.log.err"))
        .map_err(|e| format!("Falha ao abrir logs\\play.log.err: {e}"))?;

    let mut cmd = Command::new(&larp_exe);
    cmd.current_dir(root)
        .stdout(Stdio::from(log_out))
        .stderr(Stdio::from(log_err));

    // Clear inherited LARP_* variables to keep launches deterministic (same as launch.ps1).
    for (k, _) in std::env::vars() {
        if k.starts_with("LARP_") {
            cmd.env_remove(k);
        }
    }

    cmd.env("LARP_CACHE_DIR", &cache_dir)
        .env("LARP_DATA_DIR", &data_dir)
        .env("LARP_FRAME_RATE", cfg.frame_rate.to_string())
        .env("LARP_DLSS_PATH", bin_dir.join("dlss"))
        .env("LARP_FSR_PATH", bin_dir.join("fsr"))
        .env("LARP_DS_TRIGGERS", "1")
        .env("LARP_PROMPTS", "auto")
        .env("LARP_TRAINER", "1");

    // Apply saved user.env overrides (LARP_RT, LARP_LOW_VRAM_COPIES_IN_RAM, etc.).
    if let Ok(raw) = fs::read_to_string(root.join("user.env")) {
        for (k, v) in parse_env(&raw) {
            if v.is_empty() {
                cmd.env_remove(&k);
            } else {
                cmd.env(&k, &v);
            }
        }
    }

    cmd.arg("run")
        .arg(&title_exe)
        .arg("--execute")
        .arg("--console")
        .arg(cfg.console.cli_arg());

    if cfg.stream_budget_mb > 0 {
        cmd.arg("--stream-budget").arg(cfg.stream_budget_mb.to_string());
    }

    cmd.arg("--");
    if cfg.skip_intro {
        cmd.arg("-skipToIIS");
    }

    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    cmd.spawn()
        .map_err(|e| format!("Falha ao iniciar bin\\larp.exe: {e}"))
}

/// Appends `logs/play.log.err` onto `logs/play.log` after the game closes (matching `launch.ps1`).
pub fn finalize_logs(root: &Path) {
    let logs = root.join("logs");
    let main_log = logs.join("play.log");
    let err_log = logs.join("play.log.err");
    if let Ok(err_bytes) = fs::read(&err_log)
        && !err_bytes.is_empty()
        && let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(&main_log)
    {
        use std::io::Write;
        let _ = file.write_all(&err_bytes);
    }
    let _ = fs::remove_file(&err_log);
}

/// Copies third-party runtime DLL folders (`D3D12`, `dlss`, `fsr`, MSVC runtime DLLs)
/// from an existing Larp folder (`src_root` or `src_root/bin`) into `dest_root/bin`.
pub fn import_runtime_dlls(src_folder: &Path, dest_root: &Path, also_copy_saves: bool) -> Result<String, String> {
    let src_bin = if src_folder.join("bin").is_dir() {
        src_folder.join("bin")
    } else {
        src_folder.to_path_buf()
    };
    let dest_bin = dest_root.join("bin");
    fs::create_dir_all(&dest_bin).map_err(|e| e.to_string())?;

    let mut copied_items: Vec<String> = Vec::new();
    for dir_name in ["D3D12", "dlss", "fsr"] {
        let from = src_bin.join(dir_name);
        if from.is_dir() {
            let count = copy_dir_recursive(&from, &dest_bin.join(dir_name))?;
            copied_items.push(format!("{dir_name}/ ({count} arquivos)"));
        }
    }
    for dll in ["msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll"] {
        let from = src_bin.join(dll);
        if from.is_file() {
            fs::copy(&from, dest_bin.join(dll))
                .map_err(|e| format!("Falha ao copiar {dll}: {e}"))?;
            copied_items.push(dll.to_string());
        }
    }

    if also_copy_saves {
        let src_saves = src_folder.join("data").join(TITLE_DATA_DIR).join("saves");
        let src_storage = src_folder.join("data").join(TITLE_DATA_DIR).join("storage");
        let dest_data = dest_root.join("data").join(TITLE_DATA_DIR);
        if src_saves.is_dir() {
            let n = copy_dir_recursive(&src_saves, &dest_data.join("saves"))?;
            copied_items.push(format!("saves/ ({n} arquivos)"));
        }
        if src_storage.is_dir() {
            let n = copy_dir_recursive(&src_storage, &dest_data.join("storage"))?;
            copied_items.push(format!("storage/ ({n} arquivos)"));
        }
    }

    if copied_items.is_empty() {
        return Err(
            "Não encontrei pastas D3D12/, dlss/ ou fsr/ nessa pasta. Selecione a pasta principal (ou bin\\) de um Larp existente."
                .into(),
        );
    }
    Ok(format!("Importado com sucesso: {}", copied_items.join(", ")))
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<usize, String> {
    fs::create_dir_all(dst).map_err(|e| format!("Falha ao criar {}: {e}", dst.display()))?;
    let mut count = 0;
    for entry in fs::read_dir(src).map_err(|e| format!("Falha ao ler {}: {e}", src.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        let dest_path = dst.join(entry.file_name());
        if ty.is_dir() {
            count += copy_dir_recursive(&entry.path(), &dest_path)?;
        } else {
            fs::copy(entry.path(), &dest_path)
                .map_err(|e| format!("Falha ao copiar {}: {e}", entry.path().display()))?;
            count += 1;
        }
    }
    Ok(count)
}

/// Runs `bin\larp.exe nv-profile --set 1024` elevated via Windows UAC.
pub fn apply_nv_profile_admin(root: &Path) -> Result<(), String> {
    let exe = root.join("bin").join("larp.exe");
    if !exe.is_file() {
        return Err("bin\\larp.exe não encontrado.".into());
    }
    let ps = format!(
        "Start-Process -FilePath '{}' -ArgumentList 'nv-profile','--set','1024' -Verb RunAs -Wait",
        escape_ps_single(&exe)
    );
    run_hidden_ps(&ps)
}

/// Adds `<root>\cache` to Windows Defender exclusions via Windows UAC.
pub fn add_defender_exclusion_admin(root: &Path) -> Result<(), String> {
    let cache = root.join("cache");
    let _ = fs::create_dir_all(&cache);
    let inner = format!("Add-MpPreference -ExclusionPath '{}'", escape_ps_single(&cache));
    let ps = format!(
        "Start-Process -FilePath 'powershell.exe' -ArgumentList '-NoProfile','-Command',\"{}\" -Verb RunAs -Wait",
        inner.replace('"', "`\"")
    );
    run_hidden_ps(&ps)
}

/// Opens a folder or URL in Windows Explorer / default browser.
pub fn open_path_or_url(target: &str) {
    let mut cmd = Command::new("cmd");
    cmd.args(["/C", "start", "", target]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let _ = cmd.spawn();
}

/// Opens Windows Performance Options (Virtual Memory / Pagefile dialog).
pub fn open_virtual_memory_settings() {
    let _ = Command::new("SystemPropertiesPerformance.exe").spawn();
}

fn run_hidden_ps(script: &str) -> Result<(), String> {
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let status = cmd.status().map_err(|e| format!("Falha ao chamar PowerShell: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("Ação cancelada no UAC ou retornou erro.".into())
    }
}

fn escape_ps_single(p: &Path) -> String {
    p.to_string_lossy().replace('\'', "''")
}

/// Resolves the runtime root folder (the folder containing `larpandoLOQ-launcher.exe`).
pub fn runtime_root() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}
