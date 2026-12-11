use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Known title data subdirectory matching the existing runtime layout.
pub const TITLE_DATA_DIR: &str = "7952987A";
pub const TITLE_EXE_NAME: &str = "game_scarlett_master.exe";

/// User-facing launcher settings synchronized across `options.ini`, `user.env`,
/// `data/7952987A/menu_style.ini`, `data/7952987A/settings.ini`, and `launcher.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LauncherConfig {
    pub game_dir: String,
    pub console: ConsoleProfile,
    pub skip_intro: bool,
    pub frame_rate: u32,
    /// `0` means `default` in `options.ini` / `menu_style.ini`.
    pub stream_budget_mb: u32,
    pub ray_tracing: bool,
    pub resolution: String,
    pub upscaler: String,
    pub upscaler_mode: String,
    pub upscaler_sharpening: String,
    pub frame_generator: String,
    pub frame_generation: String,
    pub reflex: String,
    pub texture_detail: String,
    pub display_mode: String,
    /// Aggressive low-VRAM / draw-call reduction preset in `settings.ini`.
    pub low_vram_draws: bool,
    /// `LARP_LOW_VRAM_COPIES_IN_RAM` (keeps shadow copies in L0 RAM on <= 4 GB GPUs).
    pub copies_in_ram: bool,
    /// `LARP_HOST_FLOAT=1` (NVIDIA fast float lowering).
    pub host_float: bool,
    /// `LARP_DRAWN_PIPELINE_LIMIT` (`0` = unlimited default, else cap).
    pub drawn_pipeline_limit: u32,
    /// `LARP_PRELOAD_THREADS` (`0` = auto, else thread count).
    pub preload_threads: u32,
    /// `LARP_KEPT_MIPS_MB` (`0` = auto).
    pub kept_mips_mb: u32,
    /// `LARP_HOST_RAM_FLOOR_MB` (`0` = auto).
    pub host_ram_floor_mb: u32,
    /// `LARP_PIPELINE_WAIT_MS` (`0` = off).
    pub pipeline_wait_ms: u32,
    /// Label of the last applied one-click profile (cosmetic).
    pub active_profile: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConsoleProfile {
    SeriesS,
    SeriesX,
}

impl ConsoleProfile {
    pub fn label(self) -> &'static str {
        match self {
            Self::SeriesS => "Xbox Series S (Recomendado p/ 4–6 GB)",
            Self::SeriesX => "Xbox Series X (8 GB+)",
        }
    }

    pub fn cli_arg(self) -> &'static str {
        match self {
            Self::SeriesS => "series-s",
            Self::SeriesX => "series-x",
        }
    }
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            game_dir: String::new(),
            console: ConsoleProfile::SeriesS,
            skip_intro: true,
            frame_rate: 60,
            stream_budget_mb: 3200,
            ray_tracing: false,
            resolution: "1280x720".into(),
            upscaler: "dlss".into(),
            upscaler_mode: "performance".into(),
            upscaler_sharpening: "off".into(),
            frame_generator: "mvfg".into(),
            frame_generation: "2x".into(),
            reflex: "on".into(),
            texture_detail: "2 levels down".into(),
            display_mode: "borderless".into(),
            low_vram_draws: true,
            copies_in_ram: true,
            host_float: true,
            drawn_pipeline_limit: 1500,
            preload_threads: 8,
            kept_mips_mb: 32,
            host_ram_floor_mb: 1536,
            pipeline_wait_ms: 8,
            active_profile: "LOQ 4 GB Turbo (Sem RT)".into(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct LauncherMeta {
    console: Option<ConsoleProfile>,
    skip_intro: Option<bool>,
    low_vram_draws: Option<bool>,
    active_profile: Option<String>,
}

impl LauncherConfig {
    pub fn settings_ini_path(root: &Path) -> PathBuf {
        root.join("data").join(TITLE_DATA_DIR).join("settings.ini")
    }

    pub fn menu_style_path(root: &Path) -> PathBuf {
        root.join("data").join(TITLE_DATA_DIR).join("menu_style.ini")
    }

    pub fn game_exe_path(&self) -> PathBuf {
        Path::new(self.game_dir.trim()).join(TITLE_EXE_NAME)
    }

    pub fn game_dir_valid(&self) -> bool {
        !self.game_dir.trim().is_empty() && self.game_exe_path().is_file()
    }

    /// Loads config by reading existing files inside `root`, falling back to LOQ 4 GB defaults.
    pub fn load(root: &Path) -> Self {
        let mut cfg = Self::default();

        if let Ok(raw) = fs::read_to_string(root.join("launcher.json"))
            && let Ok(meta) = serde_json::from_str::<LauncherMeta>(&raw)
        {
            if let Some(c) = meta.console {
                cfg.console = c;
            }
            if let Some(s) = meta.skip_intro {
                cfg.skip_intro = s;
            }
            if let Some(l) = meta.low_vram_draws {
                cfg.low_vram_draws = l;
            }
            if let Some(p) = meta.active_profile {
                cfg.active_profile = p;
            }
        }

        if let Ok(raw) = fs::read_to_string(root.join("game-dir.txt"))
            && let Some(first) = raw.lines().next()
        {
            cfg.game_dir = first.trim().to_string();
        }

        if let Ok(raw) = fs::read_to_string(root.join("options.ini")) {
            let map = parse_kv(&raw);
            if let Some(v) = map.get("frame_rate").and_then(|s| s.parse::<u32>().ok())
                && matches!(v, 30 | 40 | 60)
            {
                cfg.frame_rate = v;
            }
            if let Some(v) = map.get("stream_budget") {
                if v.eq_ignore_ascii_case("default") {
                    cfg.stream_budget_mb = 0;
                } else if let Ok(n) = v.parse::<u32>() {
                    cfg.stream_budget_mb = n;
                }
            }
        }

        if let Ok(raw) = fs::read_to_string(root.join("user.env")) {
            let map = parse_env(&raw);
            if let Some(v) = map.get("LARP_RT") {
                cfg.ray_tracing = !matches!(v.to_ascii_lowercase().as_str(), "0" | "false" | "off" | "no");
            }
            if let Some(v) = map.get("LARP_LOW_VRAM_COPIES_IN_RAM") {
                cfg.copies_in_ram = matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "on" | "yes");
            }
            if let Some(v) = map.get("LARP_HOST_FLOAT") {
                cfg.host_float = matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "on" | "yes");
            }
            if let Some(v) = map.get("LARP_DRAWN_PIPELINE_LIMIT").and_then(|s| s.parse::<u32>().ok()) {
                cfg.drawn_pipeline_limit = v;
            }
            if let Some(v) = map.get("LARP_PRELOAD_THREADS").and_then(|s| s.parse::<u32>().ok()) {
                cfg.preload_threads = v;
            }
            if let Some(v) = map.get("LARP_KEPT_MIPS_MB").and_then(|s| s.parse::<u32>().ok()) {
                cfg.kept_mips_mb = v;
            }
            if let Some(v) = map.get("LARP_HOST_RAM_FLOOR_MB").and_then(|s| s.parse::<u32>().ok()) {
                cfg.host_ram_floor_mb = v;
            }
            if let Some(v) = map.get("LARP_PIPELINE_WAIT_MS").and_then(|s| s.parse::<u32>().ok()) {
                cfg.pipeline_wait_ms = v;
            }
            if let Some(v) = map.get("LARP_DISPLAY_MODE") {
                cfg.display_mode = v.clone();
            }
        }

        if let Ok(raw) = fs::read_to_string(Self::settings_ini_path(root)) {
            let map = parse_kv(&raw);
            if let Some(v) = map.get("resolution") {
                cfg.resolution = v.clone();
            }
            if let Some(v) = map.get("upscaler") {
                cfg.upscaler = v.clone();
            }
            if let Some(v) = map.get("upscaler_mode") {
                cfg.upscaler_mode = v.clone();
            }
            if let Some(v) = map.get("upscaler_sharpening") {
                cfg.upscaler_sharpening = v.clone();
            }
            if let Some(v) = map.get("frame_generator") {
                cfg.frame_generator = v.clone();
            }
            if let Some(v) = map.get("frame_generation") {
                cfg.frame_generation = v.clone();
            }
            if let Some(v) = map.get("reflex") {
                cfg.reflex = v.clone();
            }
            if let Some(v) = map.get("texture_detail") {
                cfg.texture_detail = v.clone();
            }
            if let Some(v) = map.get("small_cull_threshold") {
                cfg.low_vram_draws = v == "2" || v == "4";
            }
        }

        cfg
    }

    /// Writes all synchronized config files to `root` without clobbering unrelated keys/comments.
    pub fn save(&self, root: &Path) -> Result<(), String> {
        let data_dir = root.join("data").join(TITLE_DATA_DIR);
        fs::create_dir_all(&data_dir).map_err(|e| format!("Falha ao criar {}: {e}", data_dir.display()))?;

        // 1. launcher.json
        let meta = LauncherMeta {
            console: Some(self.console),
            skip_intro: Some(self.skip_intro),
            low_vram_draws: Some(self.low_vram_draws),
            active_profile: Some(self.active_profile.clone()),
        };
        let meta_json = serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?;
        fs::write(root.join("launcher.json"), meta_json)
            .map_err(|e| format!("Falha ao salvar launcher.json: {e}"))?;

        // 2. game-dir.txt
        if !self.game_dir.trim().is_empty() {
            fs::write(root.join("game-dir.txt"), format!("{}\r\n", self.game_dir.trim()))
                .map_err(|e| format!("Falha ao salvar game-dir.txt: {e}"))?;
        }

        // 3. options.ini
        let budget_str = if self.stream_budget_mb == 0 {
            "default".to_string()
        } else {
            self.stream_budget_mb.to_string()
        };
        let options_txt = format!(
            "; Gerenciado pelo larpandoLOQ Launcher ({})\r\n\
             frame_rate = {}\r\n\
             stream_budget = {}\r\n",
            self.active_profile, self.frame_rate, budget_str
        );
        fs::write(root.join("options.ini"), options_txt)
            .map_err(|e| format!("Falha ao salvar options.ini: {e}"))?;

        // 4. user.env
        let mut env_lines = vec![
            format!("# Gerenciado pelo larpandoLOQ Launcher ({})", self.active_profile),
            format!("LARP_RT={}", if self.ray_tracing { "1" } else { "0" }),
            format!("LARP_HOST_FLOAT={}", if self.host_float { "1" } else { "0" }),
            format!(
                "LARP_LOW_VRAM_COPIES_IN_RAM={}",
                if self.copies_in_ram { "1" } else { "0" }
            ),
            "LARP_RESIDENCY_PRIORITY=1".to_string(),
            "LARP_MFG_UNLOCKER=0".to_string(),
            format!("LARP_DISPLAY_MODE={}", self.display_mode),
        ];
        if self.drawn_pipeline_limit > 0 {
            env_lines.push(format!("LARP_DRAWN_PIPELINE_LIMIT={}", self.drawn_pipeline_limit));
        }
        if self.preload_threads > 0 {
            env_lines.push(format!("LARP_PRELOAD_THREADS={}", self.preload_threads));
        }
        if self.kept_mips_mb > 0 {
            env_lines.push(format!("LARP_KEPT_MIPS_MB={}", self.kept_mips_mb));
        }
        if self.host_ram_floor_mb > 0 {
            env_lines.push(format!("LARP_HOST_RAM_FLOOR_MB={}", self.host_ram_floor_mb));
        }
        if self.pipeline_wait_ms > 0 {
            env_lines.push(format!("LARP_PIPELINE_WAIT_MS={}", self.pipeline_wait_ms));
        }
        fs::write(root.join("user.env"), env_lines.join("\r\n") + "\r\n")
            .map_err(|e| format!("Falha ao salvar user.env: {e}"))?;

        // 5. menu_style.ini (preserve existing keys like panel_shown / panel_color / style)
        let menu_path = Self::menu_style_path(root);
        let menu_existing = fs::read_to_string(&menu_path).unwrap_or_else(|_| {
            "display_mode = borderless\r\nmfg_unlocker = 0\r\nrecommend_prompt = done\r\nstyle = new\r\n".into()
        });
        let mut menu_updates = BTreeMap::new();
        menu_updates.insert("display_mode", self.display_mode.clone());
        menu_updates.insert("mfg_unlocker", "0".to_string());
        menu_updates.insert("recommend_prompt", "done".to_string());
        menu_updates.insert("stream_budget", budget_str);
        let menu_out = patch_ini_preserving_comments(&menu_existing, &menu_updates, None);
        fs::write(&menu_path, menu_out).map_err(|e| format!("Falha ao salvar menu_style.ini: {e}"))?;

        // 6. settings.ini (preserve all comments & untouched keys!)
        let settings_path = Self::settings_ini_path(root);
        let settings_existing = fs::read_to_string(&settings_path).unwrap_or_else(|_| default_settings_skeleton());
        let mut picture_updates: BTreeMap<&str, String> = BTreeMap::new();
        picture_updates.insert("resolution", self.resolution.clone());
        picture_updates.insert("upscaler", self.upscaler.clone());
        picture_updates.insert("upscaler_mode", self.upscaler_mode.clone());
        picture_updates.insert("upscaler_sharpening", self.upscaler_sharpening.clone());
        picture_updates.insert("frame_generation", self.frame_generation.clone());
        picture_updates.insert("frame_generator", self.frame_generator.clone());
        picture_updates.insert("reflex", self.reflex.clone());
        picture_updates.insert("texture_detail", self.texture_detail.clone());
        picture_updates.insert("motion_blur", "off".into());

        let mut untested_updates: BTreeMap<&str, String> = BTreeMap::new();
        if self.low_vram_draws {
            for (k, v) in LOW_VRAM_UNTESTED_PRESET {
                untested_updates.insert(*k, (*v).to_string());
            }
        } else {
            // Balanced / higher-VRAM cards: keep title defaults for draw distance/culling.
            for k in [
                "small_cull_threshold",
                "object_detail_distance",
                "grass_lod",
                "vehicle_lod_bias",
                "vehicle_hd_count",
                "damage_models_enabled",
                "decoration_texture_shift",
                "texture_distance_all",
                "texture_distance_high_mat",
                "texture_distance_medium_mat",
                "texture_distance_buildings",
                "texture_distance_objects",
                "texture_distance_hd_models",
                "texture_distance_lone_hd",
                "texture_distance_distant",
                "texture_upgrades_a_frame",
            ] {
                untested_updates.insert(k, "default".to_string());
            }
        }

        let patched = patch_ini_preserving_comments(&settings_existing, &picture_updates, Some("picture"));
        let patched = patch_ini_preserving_comments(&patched, &untested_updates, Some("untested"));
        fs::write(&settings_path, patched).map_err(|e| format!("Falha ao salvar settings.ini: {e}"))?;

        Ok(())
    }
}

const LOW_VRAM_UNTESTED_PRESET: &[(&str, &str)] = &[
    ("desired_fps", "60"),
    ("directional_shadow_quality", "low"),
    ("global_illumination_quality", "low"),
    ("lighting_quality", "low"),
    ("local_shadow_quality", "low"),
    ("mirror_quality", "low"),
    ("particle_quality", "low"),
    ("reflection_quality", "low"),
    ("subsurface_scatter_quality", "low"),
    ("tessellation", "low"),
    ("volumetrics_quality", "low"),
    ("water_quality", "low"),
    ("alpha_transmission", "low"),
    ("bvh_quality", "low"),
    ("damage_models_enabled", "off"),
    ("decal_quality", "low"),
    ("decoration_texture_shift", "2"),
    ("deepsurface_quality", "low"),
    ("directional_screen_space_shadow_quality", "0"),
    ("fur_display_quality", "low"),
    ("grass_lod", "0.25"),
    ("hair_gpu_memory_budget", "low"),
    ("hair_simulation_quality", "low"),
    ("object_detail_distance", "0.25"),
    ("texture_distance_all", "0.5"),
    ("texture_distance_high_mat", "0.25"),
    ("texture_distance_medium_mat", "0.5"),
    ("texture_distance_buildings", "0.75"),
    ("texture_distance_objects", "0.75"),
    ("texture_distance_hd_models", "0.75"),
    ("texture_distance_lone_hd", "0.75"),
    ("texture_distance_distant", "0.75"),
    ("small_cull_threshold", "2"),
    ("texture_upgrades_a_frame", "20"),
    ("lens_flares_screen_res_div_exponent", "3"),
    ("people_texture_limit", "low"),
    ("people_props_texture_limit", "low"),
    ("pom_quality", "low"),
    ("rt_directional_shadows", "low"),
    ("rt_local_shadows", "low"),
    ("rt_lod_light_shadows", "off"),
    ("rt_dynamic_shadows", "off"),
    ("shadow_alpha_shadow_quality", "low"),
    ("shadow_alpha_tinted_shadows", "off"),
    ("shadow_grass_shadows", "low"),
    ("shadow_long_shadows", "off"),
    ("shadow_particle_shadows", "off"),
    ("shadow_soft_shadows", "low"),
    ("ssro_sample_count", "1"),
    ("tree_quality", "low"),
    ("tree_tessellation_enabled", "off"),
    ("imposter_quality", "low"),
    ("vehicle_lod_bias", "1"),
    ("vehicle_texture_limit", "low"),
    ("vehicle_hd_count", "0"),
    ("volumetrics_lighting_quality", "low"),
    ("volumetrics_raymarch_resolution_unclamped", "off"),
    ("water_lighting_quality", "low"),
    ("water_reflection_res_x", "256"),
    ("water_reflection_res_y", "128"),
    ("water_reflection_ssr", "off"),
    ("water_simulation_quality", "low"),
    ("water_surface_wave_sim_quality", "low"),
    ("water_tessellation_quality", "low"),
    ("weapon_texture_limit", "low"),
    ("world_height_shadow_quality", "0"),
    ("map_msaa", "off"),
    ("vrs_enabled", "on"),
];

fn default_settings_skeleton() -> String {
    "[picture]\r\n\r\n[untested]\r\n\r\n[layer]\r\n".to_string()
}

pub fn parse_kv(raw: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in raw.lines() {
        let stripped = line.split([';', '#']).next().unwrap_or("").trim();
        if stripped.is_empty() || stripped.starts_with('[') {
            continue;
        }
        if let Some((k, v)) = stripped.split_once('=') {
            map.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    map
}

pub fn parse_env(raw: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') || t.starts_with(';') {
            continue;
        }
        if let Some((k, v)) = t.split_once('=') {
            let mut val = v.trim().to_string();
            if (val.starts_with('"') && val.ends_with('"')) || (val.starts_with('\'') && val.ends_with('\'')) {
                if val.len() >= 2 {
                    val = val[1..val.len() - 1].to_string();
                }
            }
            map.insert(k.trim().to_string(), val);
        }
    }
    map
}

/// Updates existing `key = value` lines in place (preserving comments, blank lines, and order)
/// and appends any missing keys under `target_section` (or EOF if `None`).
pub fn patch_ini_preserving_comments(
    raw: &str,
    updates: &BTreeMap<&str, String>,
    target_section: Option<&str>,
) -> String {
    let line_ending = if raw.contains("\r\n") { "\r\n" } else { "\n" };
    let mut remaining: BTreeMap<String, String> = updates
        .iter()
        .map(|(k, v)| (k.to_ascii_lowercase(), v.clone()))
        .collect();
    let mut out: Vec<String> = Vec::new();
    let mut current_section: Option<String> = None;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            // Before leaving the target section, flush any missing keys into it.
            if let (Some(want), Some(cur)) = (target_section, current_section.as_deref())
                && cur.eq_ignore_ascii_case(want)
                && !remaining.is_empty()
            {
                for (k, v) in std::mem::take(&mut remaining) {
                    out.push(format!("{k} = {v}"));
                }
            }
            current_section = Some(trimmed[1..trimmed.len() - 1].trim().to_string());
            out.push(line.to_string());
            continue;
        }

        let in_scope = match target_section {
            None => true,
            Some(want) => current_section
                .as_deref()
                .is_some_and(|c| c.eq_ignore_ascii_case(want)),
        };

        if in_scope
            && !trimmed.starts_with(';')
            && !trimmed.starts_with('#')
            && let Some((k, _)) = trimmed.split_once('=')
        {
            let key_lower = k.trim().to_ascii_lowercase();
            if let Some(new_val) = remaining.remove(&key_lower) {
                out.push(format!("{} = {}", k.trim(), new_val));
                continue;
            }
        }
        out.push(line.to_string());
    }

    if !remaining.is_empty() {
        if let Some(want) = target_section {
            let already_in_section = current_section
                .as_deref()
                .is_some_and(|c| c.eq_ignore_ascii_case(want));
            if !already_in_section {
                out.push(String::new());
                out.push(format!("[{want}]"));
            }
        }
        for (k, v) in remaining {
            out.push(format!("{k} = {v}"));
        }
    }

    out.join(line_ending) + line_ending
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_ini_preserves_comments_and_inserts_missing_keys_in_section() {
        let input = "; header comment\n[picture]\n; keep me\nresolution = 1920x1080\n\n[untested]\ngrass_lod = 0.5\n";
        let mut updates = BTreeMap::new();
        updates.insert("resolution", "1280x720".to_string());
        updates.insert("reflex", "on".to_string());

        let result = patch_ini_preserving_comments(input, &updates, Some("picture"));
        assert!(result.contains("; header comment"));
        assert!(result.contains("; keep me"));
        assert!(result.contains("resolution = 1280x720"));
        assert!(result.contains("reflex = on"));
        let reflex_pos = result.find("reflex = on").unwrap();
        let untested_pos = result.find("[untested]").unwrap();
        assert!(reflex_pos < untested_pos, "missing key must stay inside [picture]");
        assert!(result.contains("grass_lod = 0.5"));
    }

    #[test]
    fn save_and_load_roundtrip_in_temp_dir() {
        let dir = std::env::temp_dir().join(format!("larpando-launcher-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let mut cfg = LauncherConfig::default();
        cfg.game_dir = r"D:\Games\Example".to_string();
        cfg.stream_budget_mb = 2000;
        cfg.ray_tracing = false;
        cfg.frame_generation = "3x".to_string();
        cfg.save(&dir).unwrap();

        let loaded = LauncherConfig::load(&dir);
        assert_eq!(loaded.game_dir, cfg.game_dir);
        assert_eq!(loaded.stream_budget_mb, 2000);
        assert!(!loaded.ray_tracing);
        assert_eq!(loaded.frame_generation, "3x");
        assert_eq!(loaded.drawn_pipeline_limit, 1500);
        assert_eq!(loaded.preload_threads, 8);

        let _ = fs::remove_dir_all(&dir);
    }
}
