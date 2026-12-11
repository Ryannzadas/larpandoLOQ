use crate::config::{ConsoleProfile, LauncherConfig};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HardwarePreset {
    Loq4GbTurboNoRt,
    Loq4GbWithRt,
    Laptop6Gb,
    Desktop8GbPlus,
}

impl HardwarePreset {
    pub const ALL: [Self; 4] = [
        Self::Loq4GbTurboNoRt,
        Self::Loq4GbWithRt,
        Self::Laptop6Gb,
        Self::Desktop8GbPlus,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Loq4GbTurboNoRt => "LOQ 4 GB Turbo (Sem RT)",
            Self::Loq4GbWithRt => "LOQ 4 GB (Com RT)",
            Self::Laptop6Gb => "Notebook 6 GB (RTX 3050/4050)",
            Self::Desktop8GbPlus => "PC / Note 8 GB+ (RTX 3060/4060+)",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Self::Loq4GbTurboNoRt => {
                "Ideal p/ RTX 2050 / 3050 4 GB: desliga RT (stand-in 1660), 720p DLSS Perf + MVFG 2x, stream 3200 MB (zero recusas), draw calls otimizados."
            }
            Self::Loq4GbWithRt => {
                "Mantém Ray Tracing ligado em 4 GB VRAM com cópias de shadow na RAM L0, stream 2600 MB e 720p DLSS Perf + MVFG 2x."
            }
            Self::Laptop6Gb => {
                "Para placas de 6 GB (RTX 3050 6 GB / 4050): 1080p DLSS Balanced, RT ligado, texturas -1 nível, stream 3000 MB."
            }
            Self::Desktop8GbPlus => {
                "Para placas de 8 GB+: 1080p DLSS Quality, RT ligado, texturas completas e stream budget automático."
            }
        }
    }

    /// Recommends the best starting preset from detected GPU VRAM (MiB).
    pub fn recommend(vram_mb: Option<u64>) -> Self {
        match vram_mb {
            Some(v) if v <= 4608 => Self::Loq4GbTurboNoRt,
            Some(v) if v <= 6656 => Self::Laptop6Gb,
            Some(_) => Self::Desktop8GbPlus,
            None => Self::Loq4GbTurboNoRt,
        }
    }

    /// Applies the preset onto `cfg` while keeping `game_dir`.
    pub fn apply(self, cfg: &mut LauncherConfig) {
        cfg.active_profile = self.name().to_string();
        cfg.skip_intro = true;
        cfg.frame_rate = 60;
        cfg.host_float = true;
        cfg.display_mode = "borderless".into();
        cfg.reflex = "on".into();

        match self {
            Self::Loq4GbTurboNoRt => {
                cfg.console = ConsoleProfile::SeriesS;
                cfg.stream_budget_mb = 3200;
                cfg.ray_tracing = false;
                cfg.resolution = "1280x720".into();
                cfg.upscaler = "dlss".into();
                cfg.upscaler_mode = "performance".into();
                cfg.upscaler_sharpening = "off".into();
                cfg.frame_generator = "mvfg".into();
                cfg.frame_generation = "2x".into();
                cfg.texture_detail = "2 levels down".into();
                cfg.low_vram_draws = true;
                cfg.copies_in_ram = true;
                cfg.drawn_pipeline_limit = 1500;
                cfg.preload_threads = 8;
                cfg.kept_mips_mb = 32;
                cfg.host_ram_floor_mb = 1536;
                cfg.pipeline_wait_ms = 8;
            }
            Self::Loq4GbWithRt => {
                cfg.console = ConsoleProfile::SeriesS;
                cfg.stream_budget_mb = 2600;
                cfg.ray_tracing = true;
                cfg.resolution = "1280x720".into();
                cfg.upscaler = "dlss".into();
                cfg.upscaler_mode = "performance".into();
                cfg.upscaler_sharpening = "off".into();
                cfg.frame_generator = "mvfg".into();
                cfg.frame_generation = "2x".into();
                cfg.texture_detail = "2 levels down".into();
                cfg.low_vram_draws = true;
                cfg.copies_in_ram = true;
                cfg.drawn_pipeline_limit = 1500;
                cfg.preload_threads = 8;
                cfg.kept_mips_mb = 32;
                cfg.host_ram_floor_mb = 1536;
                cfg.pipeline_wait_ms = 8;
            }
            Self::Laptop6Gb => {
                cfg.console = ConsoleProfile::SeriesS;
                cfg.stream_budget_mb = 3000;
                cfg.ray_tracing = true;
                cfg.resolution = "1920x1080".into();
                cfg.upscaler = "dlss".into();
                cfg.upscaler_mode = "balanced".into();
                cfg.upscaler_sharpening = "0.4".into();
                cfg.frame_generator = "mvfg".into();
                cfg.frame_generation = "2x".into();
                cfg.texture_detail = "1 level down".into();
                cfg.low_vram_draws = false;
                cfg.copies_in_ram = false;
                cfg.drawn_pipeline_limit = 2500;
                cfg.preload_threads = 8;
                cfg.kept_mips_mb = 64;
                cfg.host_ram_floor_mb = 1536;
                cfg.pipeline_wait_ms = 8;
            }
            Self::Desktop8GbPlus => {
                cfg.console = ConsoleProfile::SeriesX;
                cfg.stream_budget_mb = 0;
                cfg.ray_tracing = true;
                cfg.resolution = "1920x1080".into();
                cfg.upscaler = "dlss".into();
                cfg.upscaler_mode = "quality".into();
                cfg.upscaler_sharpening = "0.5".into();
                cfg.frame_generator = "mvfg".into();
                cfg.frame_generation = "off".into();
                cfg.texture_detail = "default".into();
                cfg.low_vram_draws = false;
                cfg.copies_in_ram = false;
                cfg.drawn_pipeline_limit = 0;
                cfg.preload_threads = 0;
                cfg.kept_mips_mb = 0;
                cfg.host_ram_floor_mb = 0;
                cfg.pipeline_wait_ms = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vram_recommendation_maps_tiers_cleanly() {
        assert_eq!(HardwarePreset::recommend(Some(4096)), HardwarePreset::Loq4GbTurboNoRt);
        assert_eq!(HardwarePreset::recommend(Some(3962)), HardwarePreset::Loq4GbTurboNoRt);
        assert_eq!(HardwarePreset::recommend(Some(6144)), HardwarePreset::Laptop6Gb);
        assert_eq!(HardwarePreset::recommend(Some(8192)), HardwarePreset::Desktop8GbPlus);
    }

    #[test]
    fn preset_apply_preserves_game_dir() {
        let mut cfg = LauncherConfig::default();
        cfg.game_dir = r"D:\MyTitle".into();
        HardwarePreset::Laptop6Gb.apply(&mut cfg);
        assert_eq!(cfg.game_dir, r"D:\MyTitle");
        assert_eq!(cfg.stream_budget_mb, 3000);
        assert!(cfg.ray_tracing);
        assert_eq!(cfg.resolution, "1920x1080");
    }
}
