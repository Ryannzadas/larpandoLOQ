use std::fs;
use std::path::Path;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Live snapshot of the user's machine and `larpandoLOQ` runtime health.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct SystemSnapshot {
    pub gpu_name: String,
    pub gpu_vram_mb: Option<u64>,
    pub driver_version: String,
    pub cpu_threads: usize,
    pub ram_total_gb: f64,
    pub disk_free_gb: f64,
    pub power_plan: String,
    pub in_onedrive: bool,
    pub nvidia_overlay_running: bool,
    pub nv_profile_ok: Option<bool>,
    pub nv_profile_detail: String,
    pub has_larp_exe: bool,
    pub has_d3d12_agility: bool,
    pub has_dlss: bool,
    pub has_fsr: bool,
    pub has_shader_replace: bool,
    pub build_headline: String,
    pub last_play: Option<PlayLogSummary>,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct PlayLogSummary {
    pub avg_fps: f32,
    pub peak_fps: f32,
    pub peak_vram_mb: u32,
    pub last_vram_mb: u32,
    pub last_budget_mb: u32,
    pub samples: usize,
    pub rt_disabled: bool,
}

impl SystemSnapshot {
    pub fn probe(root: &Path) -> Self {
        let mut snap = Self {
            cpu_threads: std::thread::available_parallelism().map_or(4, |n| n.get()),
            ram_total_gb: total_ram_gb(),
            disk_free_gb: disk_free_gb(root),
            in_onedrive: path_is_in_onedrive(root),
            has_larp_exe: root.join("bin").join("larp.exe").is_file(),
            has_d3d12_agility: root.join("bin").join("D3D12").join("D3D12Core.dll").is_file(),
            has_dlss: root.join("bin").join("dlss").join("nvngx_dlss.dll").is_file(),
            has_fsr: root
                .join("bin")
                .join("fsr")
                .join("amd_fidelityfx_loader_dx12.dll")
                .is_file(),
            has_shader_replace: root.join("bin").join("shader-replace").is_dir(),
            build_headline: fs::read_to_string(root.join("BUILD.txt"))
                .ok()
                .and_then(|s| s.lines().next().map(|l| l.trim().to_string()))
                .unwrap_or_else(|| "Build local (sem BUILD.txt)".into()),
            ..Self::default()
        };

        if let Some((name, vram, drv)) = probe_nvidia_smi() {
            snap.gpu_name = name;
            snap.gpu_vram_mb = vram;
            snap.driver_version = drv;
        } else {
            snap.gpu_name = "GPU não detectada via nvidia-smi".into();
        }

        snap.power_plan = probe_power_plan();
        snap.nvidia_overlay_running = is_process_running("NVIDIA Overlay.exe");
        let (ok, detail) = probe_nv_profile(root);
        snap.nv_profile_ok = ok;
        snap.nv_profile_detail = detail;
        snap.last_play = parse_latest_play_log(root);
        snap
    }

    pub fn missing_runtime_parts(&self) -> Vec<&'static str> {
        let mut missing = Vec::new();
        if !self.has_larp_exe {
            missing.push("bin\\larp.exe");
        }
        if !self.has_shader_replace {
            missing.push("bin\\shader-replace\\");
        }
        if !self.has_d3d12_agility {
            missing.push("bin\\D3D12\\D3D12Core.dll");
        }
        if !self.has_dlss {
            missing.push("bin\\dlss\\nvngx_dlss.dll");
        }
        if !self.has_fsr {
            missing.push("bin\\fsr\\amd_fidelityfx_loader_dx12.dll");
        }
        missing
    }

    pub fn power_plan_is_balanced(&self) -> bool {
        let lower = self.power_plan.to_ascii_lowercase();
        lower.contains("balance") || lower.contains("equilibrado") || lower.contains("quiet") || lower.contains("silencioso")
    }
}

pub fn path_is_in_onedrive(path: &Path) -> bool {
    path.to_string_lossy().to_ascii_lowercase().contains("onedrive")
}

fn hidden_cmd(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

fn probe_nvidia_smi() -> Option<(String, Option<u64>, String)> {
    let out = hidden_cmd("nvidia-smi")
        .args([
            "--query-gpu=name,memory.total,driver_version",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().next()?.trim();
    let mut parts = line.split(',').map(str::trim);
    let name = parts.next()?.to_string();
    let vram = parts.next().and_then(|v| v.parse::<u64>().ok());
    let drv = parts.next().unwrap_or("").to_string();
    Some((name, vram, drv))
}

fn probe_power_plan() -> String {
    let Ok(out) = hidden_cmd("powercfg").arg("/getactivescheme").output() else {
        return "Desconhecido".into();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    if let (Some(open), Some(close)) = (text.find('('), text.rfind(')'))
        && close > open + 1
    {
        return text[open + 1..close].trim().to_string();
    }
    text.trim().to_string()
}

pub fn is_process_running(image_name: &str) -> bool {
    let Ok(out) = hidden_cmd("tasklist")
        .args(["/FI", &format!("IMAGENAME eq {image_name}"), "/NH"])
        .output()
    else {
        return false;
    };
    String::from_utf8_lossy(&out.stdout)
        .to_ascii_lowercase()
        .contains(&image_name.to_ascii_lowercase())
}

fn probe_nv_profile(root: &Path) -> (Option<bool>, String) {
    let exe = root.join("bin").join("larp.exe");
    if !exe.is_file() {
        return (None, "bin\\larp.exe não encontrado".into());
    }
    let Ok(out) = hidden_cmd(exe.to_string_lossy().as_ref())
        .arg("nv-profile")
        .output()
    else {
        return (None, "Não foi possível checar nv-profile".into());
    };
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let first = combined.lines().next().unwrap_or("").trim().to_string();
    let ok = combined.contains("1024 MiB") || combined.contains("2048 MiB");
    (Some(ok), first)
}

#[cfg(windows)]
fn total_ram_gb() -> f64 {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut mem: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    mem.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: `dwLength` matches `MEMORYSTATUSEX`.
    if unsafe { GlobalMemoryStatusEx(&mut mem) } != 0 {
        mem.ullTotalPhys as f64 / (1024.0 * 1024.0 * 1024.0)
    } else {
        0.0
    }
}

#[cfg(not(windows))]
fn total_ram_gb() -> f64 {
    0.0
}

#[cfg(windows)]
fn disk_free_gb(path: &Path) -> f64 {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free_avail: u64 = 0;
    let mut total: u64 = 0;
    let mut total_free: u64 = 0;
    // SAFETY: `wide` is null-terminated UTF-16 and output pointers are valid stack locals.
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free_avail, &mut total, &mut total_free) };
    if ok != 0 {
        free_avail as f64 / (1024.0 * 1024.0 * 1024.0)
    } else {
        0.0
    }
}

#[cfg(not(windows))]
fn disk_free_gb(_path: &Path) -> f64 {
    0.0
}

/// Returns the last `max_lines` lines of the active or most recent play log for the UI log viewer.
pub fn tail_latest_play_log(root: &Path, max_lines: usize) -> String {
    let err_log = root.join("logs").join("play.log.err");
    let main_log = root.join("logs").join("play.log");
    let text = if err_log.metadata().map(|m| m.len()).unwrap_or(0) > 256 {
        fs::read_to_string(&err_log).ok()
    } else {
        fs::read_to_string(&main_log).ok()
    };
    let Some(text) = text else {
        return "Nenhum log encontrado ainda em logs\\play.log.".into();
    };
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    strip_ansi_codes(&lines[start..].join("\n"))
}

/// Removes ANSI CSI terminal color escape sequences (e.g. `\x1b[2m`, `\x1b[32m`, `\x1b[0m`)
/// so `logs/play.log` displays cleanly inside the egui console viewer.
pub fn strip_ansi_codes(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            if matches!(chars.peek(), Some('[')) {
                chars.next();
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(ch);
    }
    out
}

/// Parses gameplay FPS / VRAM summary from `logs/play.log` (or live `logs/play.log.err`).
pub fn parse_latest_play_log(root: &Path) -> Option<PlayLogSummary> {
    let err_log = root.join("logs").join("play.log.err");
    let main_log = root.join("logs").join("play.log");
    let text = if err_log.metadata().map(|m| m.len()).unwrap_or(0) > 256 {
        fs::read_to_string(&err_log).ok()?
    } else {
        fs::read_to_string(&main_log).ok()?
    };
    parse_play_log_text(&text)
}

pub fn parse_play_log_text(text: &str) -> Option<PlayLogSummary> {
    let mut summary = PlayLogSummary::default();
    let mut fps_sum = 0.0f64;

    for line in text.lines() {
        if line.contains("host ray tracing: off") {
            summary.rt_disabled = true;
        }
        // Only count real gameplay samples (`draws/frame` >= 200) so the 60 FPS menu does not skew average.
        if let Some(fps_idx) = line.find(" fps, ")
            && let Some(draws_idx) = line.find(" draws/frame;")
        {
            let fps_token = line[..fps_idx].split_whitespace().last();
            let draws_token = line[..draws_idx].split_whitespace().last();
            if let (Some(fps), Some(draws)) = (
                fps_token.and_then(|s| s.parse::<f32>().ok()),
                draws_token.and_then(|s| s.parse::<u32>().ok()),
            ) && draws >= 200
            {
                fps_sum += f64::from(fps);
                summary.samples += 1;
                if fps > summary.peak_fps {
                    summary.peak_fps = fps;
                }
            }
        }
        if let Some(used_idx) = line.find("the card's own in use ") {
            let after = &line[used_idx + "the card's own in use ".len()..];
            if let Some(mb_str) = after.split_whitespace().next()
                && let Ok(mb) = mb_str.parse::<u32>()
            {
                summary.last_vram_mb = mb;
                if mb > summary.peak_vram_mb {
                    summary.peak_vram_mb = mb;
                }
            }
            if let Some(b_idx) = after.find("of a budget of ") {
                let b_after = &after[b_idx + "of a budget of ".len()..];
                if let Some(b_str) = b_after.split_whitespace().next()
                    && let Ok(b) = b_str.parse::<u32>()
                {
                    summary.last_budget_mb = b;
                }
            }
        }
    }

    if summary.samples == 0 && summary.peak_vram_mb == 0 {
        return None;
    }
    if summary.samples > 0 {
        summary.avg_fps = (fps_sum / summary.samples as f64) as f32;
    }
    Some(summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn play_log_parser_extracts_gameplay_fps_and_peak_vram_ignoring_menu() {
        let sample = "\
WARN larp_gpu::rt: host ray tracing: off (needs tier 1.1; LARP_RT=0)\n\
INFO larp_gpu::host: 60.0 fps, 16.7 ms/frame (...), 11 draws/frame; dropped per frame: 0\n\
INFO larp_gpu::host: 21.8 fps, 45.8 ms/frame (...), 2207 draws/frame; dropped per frame: 0\n\
INFO larp_gpu::host:   card memory, the system's count: the card's own in use 3927 MB of a budget of 2731 MB, the PC's shared\n\
INFO larp_gpu::host: 33.6 fps, 29.8 ms/frame (...), 989 draws/frame; dropped per frame: 0\n\
INFO larp_gpu::host:   card memory, the system's count: the card's own in use 3958 MB of a budget of 2722 MB, the PC's shared\n";
        let parsed = parse_play_log_text(sample).expect("summary");
        assert!(parsed.rt_disabled);
        assert_eq!(parsed.samples, 2);
        assert!((parsed.avg_fps - 27.7).abs() < 0.05);
        assert!((parsed.peak_fps - 33.6).abs() < 0.05);
        assert_eq!(parsed.peak_vram_mb, 3958);
        assert_eq!(parsed.last_budget_mb, 2722);
    }

    #[test]
    fn onedrive_detection_catches_standard_paths() {
        assert!(path_is_in_onedrive(Path::new(r"C:\Users\joana\OneDrive\Desktop\Larp")));
        assert!(!path_is_in_onedrive(Path::new(r"D:\Larp")));
    }

    #[test]
    fn strip_ansi_codes_removes_tracing_color_escapes() {
        let raw = "\x1b[2m2026-12-11T18:12:25Z\x1b[0m \x1b[32m INFO\x1b[0m \x1b[2mlarp_gpu::host\x1b[0m: 60.0 fps";
        assert_eq!(
            strip_ansi_codes(raw),
            "2026-12-11T18:12:25Z  INFO larp_gpu::host: 60.0 fps"
        );
    }
}
