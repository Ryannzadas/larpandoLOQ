use crate::config::{ConsoleProfile, LauncherConfig, TITLE_DATA_DIR};
use crate::hardware::SystemSnapshot;
use crate::profiles::HardwarePreset;
use crate::runner;
use crate::updater::{self, ReleaseInfo};
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use std::path::PathBuf;
use std::process::Child;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

const BG_DARK: Color32 = Color32::from_rgb(15, 17, 23);
const BG_SIDEBAR: Color32 = Color32::from_rgb(19, 22, 30);
const BG_CARD: Color32 = Color32::from_rgb(24, 28, 38);
const BORDER_SUBTLE: Color32 = Color32::from_rgb(42, 48, 66);
const ACCENT_RED: Color32 = Color32::from_rgb(230, 57, 70);
const ACCENT_CYAN: Color32 = Color32::from_rgb(56, 189, 248);
const STATUS_OK: Color32 = Color32::from_rgb(46, 204, 113);
const STATUS_WARN: Color32 = Color32::from_rgb(245, 158, 11);
const TEXT_MUTED: Color32 = Color32::from_rgb(148, 163, 184);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Play,
    Graphics,
    Setup,
    Updates,
}

enum BgMessage {
    Hardware(SystemSnapshot),
    ReleaseCheck(Result<Option<ReleaseInfo>, String>),
    UpdateInstall(Result<String, String>),
    ActionDone(Result<String, String>),
}

pub struct LauncherApp {
    root: PathBuf,
    tab: Tab,
    cfg: LauncherConfig,
    dirty: bool,
    snap: Option<SystemSnapshot>,
    probing: bool,
    running_child: Option<Child>,
    status_banner: Option<(Color32, String)>,
    import_saves_too: bool,
    release: Option<ReleaseInfo>,
    checking_release: bool,
    installing_update: bool,
    tx: mpsc::Sender<BgMessage>,
    rx: Receiver<BgMessage>,
}

impl LauncherApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply_loq_theme(&cc.egui_ctx);
        let root = runner::runtime_root();
        let cfg = LauncherConfig::load(&root);
        let (tx, rx) = mpsc::channel();

        let mut app = Self {
            root,
            tab: Tab::Play,
            cfg,
            dirty: false,
            snap: None,
            probing: false,
            running_child: None,
            status_banner: None,
            import_saves_too: true,
            release: None,
            checking_release: false,
            installing_update: false,
            tx,
            rx,
        };
        app.trigger_probe(cc.egui_ctx.clone());
        app
    }

    fn trigger_probe(&mut self, ctx: egui::Context) {
        if self.probing {
            return;
        }
        self.probing = true;
        let root = self.root.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let snap = SystemSnapshot::probe(&root);
            let _ = tx.send(BgMessage::Hardware(snap));
            ctx.request_repaint();
        });
    }

    fn trigger_release_check(&mut self, ctx: egui::Context) {
        if self.checking_release {
            return;
        }
        self.checking_release = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = updater::check_latest_release();
            let _ = tx.send(BgMessage::ReleaseCheck(res));
            ctx.request_repaint();
        });
    }

    fn trigger_update_install(&mut self, zip_url: String, ctx: egui::Context) {
        if self.installing_update || self.running_child.is_some() {
            return;
        }
        self.installing_update = true;
        self.set_banner(ACCENT_CYAN, "Baixando e aplicando atualização do GitHub...");
        let root = self.root.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = updater::install_release_zip(&zip_url, &root);
            let _ = tx.send(BgMessage::UpdateInstall(res));
            ctx.request_repaint();
        });
    }

    fn set_banner(&mut self, color: Color32, msg: impl Into<String>) {
        self.status_banner = Some((color, msg.into()));
    }

    fn save_config(&mut self) -> bool {
        match self.cfg.save(&self.root) {
            Ok(()) => {
                self.dirty = false;
                true
            }
            Err(e) => {
                self.set_banner(ACCENT_RED, e);
                false
            }
        }
    }

    fn launch_game(&mut self) {
        if self.running_child.is_some() {
            return;
        }
        if !self.save_config() {
            return;
        }
        match runner::start_game(&self.root, &self.cfg) {
            Ok(child) => {
                self.running_child = Some(child);
                self.set_banner(STATUS_OK, "Jogo iniciado! Boa jogatina — o log está sendo gravado em logs\\play.log.");
            }
            Err(e) => {
                self.set_banner(ACCENT_RED, e);
            }
        }
    }

    fn poll_background(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                BgMessage::Hardware(snap) => {
                    self.probing = false;
                    self.snap = Some(snap);
                }
                BgMessage::ReleaseCheck(res) => {
                    self.checking_release = false;
                    match res {
                        Ok(Some(rel)) => {
                            self.set_banner(
                                ACCENT_CYAN,
                                format!("Última release encontrada no GitHub: {} ({})", rel.name, rel.tag_name),
                            );
                            self.release = Some(rel);
                        }
                        Ok(None) => {
                            self.set_banner(
                                TEXT_MUTED,
                                "Ainda não há releases publicadas em Ryannzadas/larpandoLOQ (builds estão na aba Actions).",
                            );
                        }
                        Err(e) => self.set_banner(STATUS_WARN, e),
                    }
                }
                BgMessage::UpdateInstall(res) => {
                    self.installing_update = false;
                    match res {
                        Ok(msg) => {
                            self.set_banner(STATUS_OK, msg);
                            self.trigger_probe(ctx.clone());
                        }
                        Err(e) => self.set_banner(ACCENT_RED, e),
                    }
                }
                BgMessage::ActionDone(res) => {
                    match res {
                        Ok(msg) => {
                            self.set_banner(STATUS_OK, msg);
                            self.trigger_probe(ctx.clone());
                        }
                        Err(e) => self.set_banner(STATUS_WARN, e),
                    }
                }
            }
        }

        if let Some(child) = self.running_child.as_mut() {
            match child.try_wait() {
                Ok(Some(status)) => {
                    self.running_child = None;
                    runner::finalize_logs(&self.root);
                    self.set_banner(
                        ACCENT_CYAN,
                        format!("Jogo encerrado (código {}). Resumo do play.log atualizado.", status.code().unwrap_or(0)),
                    );
                    self.trigger_probe(ctx.clone());
                }
                Ok(None) => {
                    ctx.request_repaint_after(Duration::from_millis(750));
                }
                Err(_) => {
                    self.running_child = None;
                }
            }
        }
    }
}

impl eframe::App for LauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_background(ctx);

        // Left sidebar
        egui::SidePanel::left("sidebar")
            .exact_width(210.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.label(RichText::new("larpandoLOQ").size(22.0).strong().color(Color32::WHITE));
                ui.label(RichText::new("RTX 2050 / LOQ Launcher").size(12.0).color(ACCENT_RED));
                ui.add_space(16.0);
                ui.separator();
                ui.add_space(10.0);

                for (tab, label) in [
                    (Tab::Play, "▶  Jogar & Perfis"),
                    (Tab::Graphics, "■  Gráficos & RT"),
                    (Tab::Setup, "◆  Setup & PC"),
                    (Tab::Updates, "↻  Updates & Logs"),
                ] {
                    let active = self.tab == tab;
                    let fill = if active { ACCENT_RED } else { Color32::TRANSPARENT };
                    let text_col = if active { Color32::WHITE } else { Color32::from_rgb(203, 213, 225) };
                    let btn = egui::Button::new(RichText::new(label).size(14.0).color(text_col).strong())
                        .fill(fill)
                        .corner_radius(CornerRadius::same(6))
                        .min_size(Vec2::new(ui.available_width(), 36.0));
                    if ui.add(btn).clicked() {
                        self.tab = tab;
                    }
                    ui.add_space(4.0);
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(4.0);
                    if ui
                        .small_button("Abrir GitHub do Fork")
                        .on_hover_text(updater::RELEASES_URL)
                        .clicked()
                    {
                        runner::open_path_or_url("https://github.com/Ryannzadas/larpandoLOQ");
                    }
                    ui.add_space(4.0);
                    let build = self
                        .snap
                        .as_ref()
                        .map(|s| s.build_headline.as_str())
                        .unwrap_or("Detectando...");
                    ui.label(RichText::new(build).size(10.5).color(TEXT_MUTED));
                    ui.label(RichText::new(format!("Pasta: {}", self.root.display())).size(10.5).color(TEXT_MUTED));
                });
            });

        // Bottom status bar
        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::new()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(14, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let game_ok = self.cfg.game_dir_valid();
                    let (dot_col, game_txt) = if game_ok {
                        (STATUS_OK, format!("● Jogo pronto: {}", self.cfg.game_dir))
                    } else {
                        (ACCENT_RED, "● Pasta do jogo não configurada (vá em Setup & PC)".into())
                    };
                    ui.label(RichText::new(game_txt).size(12.0).color(dot_col));

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let rt_txt = if self.cfg.ray_tracing {
                            "RT: ON"
                        } else {
                            "RT: OFF (Stand-in)"
                        };
                        let fg_txt = if self.cfg.frame_generation == "off" {
                            "FG: OFF".to_string()
                        } else {
                            format!("FG: {} {}", self.cfg.frame_generator.to_uppercase(), self.cfg.frame_generation)
                        };
                        ui.label(
                            RichText::new(format!(
                                "{}  |  {}  |  {}  |  Budget: {}",
                                self.cfg.resolution,
                                rt_txt,
                                fg_txt,
                                if self.cfg.stream_budget_mb == 0 {
                                    "Auto".into()
                                } else {
                                    format!("{} MB", self.cfg.stream_budget_mb)
                                }
                            ))
                            .size(12.0)
                            .color(TEXT_MUTED),
                        );
                    });
                });
            });

        // Main panel
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG_DARK).inner_margin(Margin::same(18)))
            .show(ctx, |ui| {
                if let Some((col, msg)) = self.status_banner.clone() {
                    card(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(msg).color(col).strong());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("✕").clicked() {
                                    self.status_banner = None;
                                }
                            });
                        });
                    });
                    ui.add_space(10.0);
                }

                egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                    Tab::Play => self.render_play_tab(ui, ctx),
                    Tab::Graphics => self.render_graphics_tab(ui),
                    Tab::Setup => self.render_setup_tab(ui, ctx),
                    Tab::Updates => self.render_updates_tab(ui, ctx),
                });
            });
    }
}

impl LauncherApp {
    fn render_play_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // Hero launch card
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Pronto para jogar").size(20.0).strong().color(Color32::WHITE));
                    ui.label(
                        RichText::new(format!("Perfil ativo: {}", self.cfg.active_profile))
                            .size(13.0)
                            .color(ACCENT_CYAN),
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Console:").color(TEXT_MUTED));
                        if ui
                            .selectable_label(self.cfg.console == ConsoleProfile::SeriesS, "Series S")
                            .on_hover_text(ConsoleProfile::SeriesS.label())
                            .clicked()
                        {
                            self.cfg.console = ConsoleProfile::SeriesS;
                            self.dirty = true;
                        }
                        if ui
                            .selectable_label(self.cfg.console == ConsoleProfile::SeriesX, "Series X")
                            .on_hover_text(ConsoleProfile::SeriesX.label())
                            .clicked()
                        {
                            self.cfg.console = ConsoleProfile::SeriesX;
                            self.dirty = true;
                        }
                        ui.add_space(10.0);
                        if ui.checkbox(&mut self.cfg.skip_intro, "Pular vídeo de intro").changed() {
                            self.dirty = true;
                        }
                    });
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let is_running = self.running_child.is_some();
                    let missing_parts = self
                        .snap
                        .as_ref()
                        .map(|s| !s.missing_runtime_parts().is_empty())
                        .unwrap_or(false);
                    let can_launch = !is_running && self.cfg.game_dir_valid() && !missing_parts;

                    let label = if is_running {
                        "● JOGANDO..."
                    } else {
                        "▶  JOGAR"
                    };
                    let btn = egui::Button::new(RichText::new(label).size(18.0).strong().color(Color32::WHITE))
                        .fill(if is_running {
                            STATUS_OK
                        } else if can_launch {
                            ACCENT_RED
                        } else {
                            Color32::from_rgb(70, 75, 90)
                        })
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(170.0, 52.0));

                    if ui.add_enabled(can_launch, btn).clicked() {
                        self.launch_game();
                    }
                });
            });
        });

        ui.add_space(12.0);

        // One-click hardware presets
        ui.label(RichText::new("Perfis prontos em 1 clique").size(15.5).strong().color(Color32::WHITE));
        ui.add_space(6.0);

        let recommended = self
            .snap
            .as_ref()
            .map(|s| HardwarePreset::recommend(s.gpu_vram_mb));

        egui::Grid::new("presets_grid")
            .num_columns(2)
            .spacing(Vec2::new(10.0, 10.0))
            .show(ui, |ui| {
                for (idx, preset) in HardwarePreset::ALL.iter().enumerate() {
                    let is_active = self.cfg.active_profile == preset.name();
                    let is_rec = recommended == Some(*preset);
                    let border = if is_active { ACCENT_RED } else { BORDER_SUBTLE };

                    egui::Frame::new()
                        .fill(BG_CARD)
                        .stroke(Stroke::new(if is_active { 1.6 } else { 1.0 }, border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_min_width(325.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(preset.name()).strong().color(Color32::WHITE));
                                if is_rec {
                                    ui.label(
                                        RichText::new("★ Recomendado")
                                            .size(11.0)
                                            .strong()
                                            .color(STATUS_OK),
                                    );
                                }
                            });
                            ui.add_space(4.0);
                            ui.label(RichText::new(preset.summary()).size(12.0).color(TEXT_MUTED));
                            ui.add_space(8.0);
                            if ui.button("Aplicar este perfil").clicked() {
                                preset.apply(&mut self.cfg);
                                if self.save_config() {
                                    self.set_banner(
                                        STATUS_OK,
                                        format!("Perfil '{}' salvo em options.ini, user.env e settings.ini!", preset.name()),
                                    );
                                }
                            }
                        });

                    if idx % 2 == 1 {
                        ui.end_row();
                    }
                }
            });

        ui.add_space(12.0);

        // Live PC diagnostics & warnings
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Diagnóstico do PC").size(15.0).strong().color(Color32::WHITE));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(!self.probing, egui::Button::new("↻ Reavaliar"))
                        .clicked()
                    {
                        self.trigger_probe(ctx.clone());
                    }
                });
            });
            ui.add_space(6.0);

            if let Some(snap) = self.snap.clone() {
                let vram_str = snap
                    .gpu_vram_mb
                    .map(|m| format!("{m} MB VRAM"))
                    .unwrap_or_else(|| "VRAM desconhecida".into());
                ui.label(format!(
                    "GPU: {} ({}, driver {})",
                    snap.gpu_name, vram_str, snap.driver_version
                ));
                ui.label(format!(
                    "CPU: {} threads  |  RAM: {:.1} GB  |  Livre neste SSD: {:.1} GB  |  Energia: {}",
                    snap.cpu_threads, snap.ram_total_gb, snap.disk_free_gb, snap.power_plan
                ));

                ui.add_space(8.0);
                let mut any_warn = false;

                if snap.in_onedrive {
                    any_warn = true;
                    ui.label(
                        RichText::new("⚠ Pasta dentro do OneDrive! Mova para D:\\Larp (ou C:\\Larp) para evitar travamentos no cache.")
                            .color(STATUS_WARN),
                    );
                }
                if snap.nvidia_overlay_running {
                    any_warn = true;
                    ui.label(
                        RichText::new("⚠ NVIDIA Overlay está aberto! Em placas de 4 GB ele consome ~400 MB de VRAM — desative no NVIDIA App.")
                            .color(STATUS_WARN),
                    );
                }
                if snap.power_plan_is_balanced() {
                    any_warn = true;
                    ui.label(
                        RichText::new("⚠ Plano de energia em Balanceado/Silencioso. No Lenovo LOQ na tomada, aperte Fn + Q (LED vermelho).")
                            .color(STATUS_WARN),
                    );
                }
                if snap.nv_profile_ok == Some(false) {
                    any_warn = true;
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("⚠ Perfil NVIDIA Shader Heap (1024 MiB) não aplicado.")
                                .color(STATUS_WARN),
                        )
                        .on_hover_text(&snap.nv_profile_detail);
                        if ui.small_button("Aplicar agora (Admin)").clicked() {
                            self.run_nv_profile_async(ctx.clone());
                        }
                    });
                }
                let missing = snap.missing_runtime_parts();
                if !missing.is_empty() {
                    any_warn = true;
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("⚠ Arquivos de runtime faltando: {}", missing.join(", ")))
                                .color(ACCENT_RED),
                        );
                        if ui.small_button("Ir para Setup & PC").clicked() {
                            self.tab = Tab::Setup;
                        }
                    });
                }
                if !any_warn {
                    ui.label(RichText::new("✓ Tudo certo! Nenhum gargalo óbvio detectado no Windows.").color(STATUS_OK));
                }
            } else {
                ui.label(RichText::new("Lendo GPU, RAM, plano de energia e perfil NVIDIA...").color(TEXT_MUTED));
            }
        });
    }

    fn render_graphics_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Gráficos, Ray Tracing & VRAM").size(18.0).strong().color(Color32::WHITE));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let save_btn = egui::Button::new(
                    RichText::new(if self.dirty { "Salvar alterações *" } else { "Salvar" })
                        .strong()
                        .color(Color32::WHITE),
                )
                .fill(if self.dirty { ACCENT_RED } else { Color32::from_rgb(55, 65, 81) });
                if ui.add(save_btn).clicked() && self.save_config() {
                    self.set_banner(STATUS_OK, "Configurações salvas em options.ini, user.env, menu_style.ini e settings.ini!");
                }
            });
        });
        ui.add_space(10.0);

        card(ui, |ui| {
            ui.label(RichText::new("Imagem & Upscaling").strong().color(ACCENT_CYAN));
            ui.add_space(6.0);

            egui::Grid::new("gfx_grid")
                .num_columns(2)
                .spacing(Vec2::new(20.0, 8.0))
                .show(ui, |ui| {
                    ui.label("Resolução:");
                    combo(
                        ui,
                        "res_combo",
                        &mut self.cfg.resolution,
                        &["1280x720", "1664x936", "1920x1080", "2560x1440", "default"],
                        &mut self.dirty,
                    );
                    ui.end_row();

                    ui.label("Limite de FPS:");
                    ui.horizontal(|ui| {
                        for fps in [30u32, 40, 60] {
                            if ui.selectable_label(self.cfg.frame_rate == fps, format!("{fps} FPS")).clicked() {
                                self.cfg.frame_rate = fps;
                                self.dirty = true;
                            }
                        }
                    });
                    ui.end_row();

                    ui.label("Upscaler:");
                    combo(ui, "up_combo", &mut self.cfg.upscaler, &["dlss", "fsr", "off", "default"], &mut self.dirty);
                    ui.end_row();

                    ui.label("Modo do Upscaler:");
                    combo(
                        ui,
                        "upm_combo",
                        &mut self.cfg.upscaler_mode,
                        &["ultra performance", "performance", "balanced", "quality", "native", "default"],
                        &mut self.dirty,
                    );
                    ui.end_row();

                    ui.label("Nitidez (Sharpening):");
                    combo(
                        ui,
                        "sharp_combo",
                        &mut self.cfg.upscaler_sharpening,
                        &["off", "0.2", "0.4", "0.5", "0.7", "default"],
                        &mut self.dirty,
                    );
                    ui.end_row();

                    ui.label("Gerador de Quadros:");
                    combo(ui, "fg_kind", &mut self.cfg.frame_generator, &["mvfg", "fsr", "dlss", "default"], &mut self.dirty);
                    ui.end_row();

                    ui.label("Frame Generation:");
                    combo(ui, "fg_mult", &mut self.cfg.frame_generation, &["off", "2x", "3x", "4x", "default"], &mut self.dirty);
                    ui.end_row();

                    ui.label("NVIDIA Reflex:");
                    combo(ui, "reflex_combo", &mut self.cfg.reflex, &["on", "boost", "off", "default"], &mut self.dirty);
                    ui.end_row();

                    ui.label("Detalhe das Texturas:");
                    combo(
                        ui,
                        "tex_combo",
                        &mut self.cfg.texture_detail,
                        &["2 levels down", "1 level down", "full", "default"],
                        &mut self.dirty,
                    );
                    ui.end_row();

                    ui.label("Modo de Tela:");
                    combo(
                        ui,
                        "disp_combo",
                        &mut self.cfg.display_mode,
                        &["borderless", "windowed", "fullscreen"],
                        &mut self.dirty,
                    );
                    ui.end_row();
                });
        });

        ui.add_space(10.0);

        card(ui, |ui| {
            ui.label(RichText::new("Otimizações Exclusivas larpandoLOQ (4 GB VRAM / CPU)").strong().color(ACCENT_RED));
            ui.add_space(6.0);

            if ui
                .checkbox(
                    &mut self.cfg.ray_tracing,
                    "Ray Tracing ligado (LARP_RT=1) — desmarcado usa o modo Sem RT com stand-in leve (~1,1 ms)",
                )
                .changed()
            {
                self.dirty = true;
            }
            if ui
                .checkbox(
                    &mut self.cfg.low_vram_draws,
                    "Redução agressiva de draw calls & sombras (small_cull=2, object_dist=0.25, grass=0.25, vehicle_hd=0)",
                )
                .changed()
            {
                self.dirty = true;
            }
            if ui
                .checkbox(
                    &mut self.cfg.copies_in_ram,
                    "Cópias de shadow na RAM L0 (LARP_LOW_VRAM_COPIES_IN_RAM=1) — economiza ~700 MB de VRAM",
                )
                .changed()
            {
                self.dirty = true;
            }
            if ui
                .checkbox(
                    &mut self.cfg.host_float,
                    "Fast-path de float NVIDIA nos shaders (LARP_HOST_FLOAT=1)",
                )
                .changed()
            {
                self.dirty = true;
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Orçamento de Streaming (stream_budget):");
                let mut use_auto = self.cfg.stream_budget_mb == 0;
                if ui.checkbox(&mut use_auto, "Automático").changed() {
                    self.cfg.stream_budget_mb = if use_auto { 0 } else { 2000 };
                    self.dirty = true;
                }
            });
            if self.cfg.stream_budget_mb > 0 {
                if ui
                    .add(egui::Slider::new(&mut self.cfg.stream_budget_mb, 1600..=4500).suffix(" MB"))
                    .changed()
                {
                    self.dirty = true;
                }
                ui.label(
                    RichText::new("Dica: 2000 MB para 4 GB VRAM com 2 monitores, 2200–2400 MB com 1 monitor, 3000 MB para 6 GB.")
                        .size(11.5)
                        .color(TEXT_MUTED),
                );
            }

            ui.add_space(8.0);
            egui::Grid::new("adv_grid")
                .num_columns(2)
                .spacing(Vec2::new(20.0, 6.0))
                .show(ui, |ui| {
                    ui.label("Limite de pipelines residentes (0 = sem limite):");
                    if ui
                        .add(egui::Slider::new(&mut self.cfg.drawn_pipeline_limit, 0..=4000))
                        .changed()
                    {
                        self.dirty = true;
                    }
                    ui.end_row();

                    ui.label("Threads na compilação de cache (0 = auto):");
                    if ui.add(egui::Slider::new(&mut self.cfg.preload_threads, 0..=16)).changed() {
                        self.dirty = true;
                    }
                    ui.end_row();

                    ui.label("Cache de mips mantidos na VRAM (MB):");
                    if ui.add(egui::Slider::new(&mut self.cfg.kept_mips_mb, 0..=256)).changed() {
                        self.dirty = true;
                    }
                    ui.end_row();
                });
        });
    }

    fn render_setup_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(RichText::new("Assistente de Setup (pra você e seus amigos)").size(18.0).strong().color(Color32::WHITE));
        ui.add_space(10.0);

        // Step 1: Game folder
        card(ui, |ui| {
            ui.label(RichText::new("1. Pasta do Jogo (onde está game_scarlett_master.exe)").strong().color(ACCENT_CYAN));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let edit = egui::TextEdit::singleline(&mut self.cfg.game_dir)
                    .desired_width(480.0)
                    .hint_text(r"Ex.: D:\Games\MeuTitulo");
                if ui.add(edit).changed() {
                    self.dirty = true;
                }
                if ui.button("Procurar...").clicked()
                    && let Some(folder) = rfd::FileDialog::new().set_title("Selecione a pasta do jogo").pick_folder()
                {
                    self.cfg.game_dir = folder.to_string_lossy().to_string();
                    if self.save_config() {
                        self.set_banner(STATUS_OK, "Pasta do jogo salva em game-dir.txt!");
                    }
                }
            });
            ui.add_space(4.0);
            if self.cfg.game_dir_valid() {
                ui.label(RichText::new("✓ Executável do título encontrado.").color(STATUS_OK));
            } else {
                ui.label(
                    RichText::new("✗ game_scarlett_master.exe não encontrado nesse caminho.")
                        .color(ACCENT_RED),
                );
            }
        });

        ui.add_space(10.0);

        // Step 2: Import runtime DLLs (D3D12, DLSS, FSR) from an official Larp folder
        card(ui, |ui| {
            ui.label(RichText::new("2. Importar DLLs (D3D12, DLSS, FSR) de um Larp existente").strong().color(ACCENT_CYAN));
            ui.label(
                RichText::new(
                    "O GitHub do larpandoLOQ não inclui DLLs proprietárias da Microsoft/NVIDIA/AMD. Se esta pasta ainda não tem D3D12/, dlss/ e fsr/, clique abaixo e aponte para a pasta de um Larp oficial já baixado.",
                )
                .size(12.0)
                .color(TEXT_MUTED),
            );
            ui.add_space(6.0);
            ui.checkbox(&mut self.import_saves_too, "Importar saves e storage também (se existirem)");
            ui.add_space(4.0);
            if ui.button("Importar DLLs de outra pasta do Larp...").clicked()
                && let Some(src) = rfd::FileDialog::new()
                    .set_title("Selecione a pasta de um Larp existente")
                    .pick_folder()
            {
                match runner::import_runtime_dlls(&src, &self.root, self.import_saves_too) {
                    Ok(msg) => {
                        self.set_banner(STATUS_OK, msg);
                        self.trigger_probe(ctx.clone());
                    }
                    Err(e) => self.set_banner(ACCENT_RED, e),
                }
            }
        });

        ui.add_space(10.0);

        // Step 3: Windows optimizations
        card(ui, |ui| {
            ui.label(RichText::new("3. Otimizações do Windows (1 clique)").strong().color(ACCENT_CYAN));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("Aplicar NVIDIA Shader Heap 1024 MiB (Admin)")
                    .on_hover_text("Evita crash 0x887A0005 Device Lost em placas NVIDIA")
                    .clicked()
                {
                    self.run_nv_profile_async(ctx.clone());
                }
                if ui
                    .button("Adicionar exclusão no Defender p/ cache\\ (Admin)")
                    .on_hover_text("Evita o antivírus travar a leitura de milhares de blobs de shader")
                    .clicked()
                {
                    let root = self.root.clone();
                    let tx = self.tx.clone();
                    let ctx_c = ctx.clone();
                    std::thread::spawn(move || {
                        let res = runner::add_defender_exclusion_admin(&root)
                            .map(|()| "Exclusão adicionada no Windows Defender para cache\\!".to_string());
                        let _ = tx.send(BgMessage::ActionDone(res));
                        ctx_c.request_repaint();
                    });
                }
                if ui
                    .button("Abrir Memória Virtual (Pagefile)")
                    .on_hover_text("Recomendado: 16384–32768 MB no SSD D: em PCs com 16 GB RAM")
                    .clicked()
                {
                    runner::open_virtual_memory_settings();
                }
            });

            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Abrir pasta de Saves").clicked() {
                    let p = self.root.join("data").join(TITLE_DATA_DIR).join("saves");
                    let _ = std::fs::create_dir_all(&p);
                    runner::open_path_or_url(&p.to_string_lossy());
                }
                if ui.button("Abrir pasta de Logs").clicked() {
                    let p = self.root.join("logs");
                    let _ = std::fs::create_dir_all(&p);
                    runner::open_path_or_url(&p.to_string_lossy());
                }
                if ui.button("Abrir pasta raiz do Launcher").clicked() {
                    runner::open_path_or_url(&self.root.to_string_lossy());
                }
            });
        });
    }

    fn render_updates_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(RichText::new("Atualizações & Telemetria da Última Sessão").size(18.0).strong().color(Color32::WHITE));
        ui.add_space(10.0);

        card(ui, |ui| {
            ui.label(RichText::new("Atualizador do GitHub (Ryannzadas/larpandoLOQ)").strong().color(ACCENT_CYAN));
            ui.add_space(4.0);
            ui.label(
                RichText::new("Atualiza somente bin\\larp.exe, bin\\shader-replace\\ e BUILD.txt — seus saves, configurações e cache continuam intactos.")
                    .size(12.0)
                    .color(TEXT_MUTED),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!self.checking_release, egui::Button::new("↻ Verificar nova versão no GitHub"))
                    .clicked()
                {
                    self.trigger_release_check(ctx.clone());
                }
                if ui.button("Abrir página de Releases").clicked() {
                    runner::open_path_or_url(updater::RELEASES_URL);
                }
            });

            if let Some(rel) = self.release.clone() {
                ui.add_space(8.0);
                ui.label(RichText::new(format!("Release disponível: {} ({})", rel.name, rel.tag_name)).strong().color(STATUS_OK));
                if let Some(zip_url) = rel.zip_url {
                    let btn_label = format!(
                        "↓ Baixar e instalar {}",
                        rel.zip_name.as_deref().unwrap_or("pacote .zip")
                    );
                    if ui
                        .add_enabled(
                            !self.installing_update && self.running_child.is_none(),
                            egui::Button::new(RichText::new(btn_label).color(Color32::WHITE)).fill(ACCENT_RED),
                        )
                        .clicked()
                    {
                        self.trigger_update_install(zip_url, ctx.clone());
                    }
                } else if ui.button("Abrir página desta Release").clicked() {
                    runner::open_path_or_url(&rel.html_url);
                }
            }
        });

        ui.add_space(10.0);

        card(ui, |ui| {
            ui.label(RichText::new("Resumo do último play.log").strong().color(ACCENT_CYAN));
            ui.add_space(6.0);
            if let Some(play) = self.snap.as_ref().and_then(|s| s.last_play.as_ref()) {
                ui.label(format!(
                    "FPS base médio em gameplay: {:.1} FPS  |  Pico: {:.1} FPS  ({} amostras)",
                    play.avg_fps, play.peak_fps, play.samples
                ));
                ui.label(format!(
                    "VRAM pico: {} MB  |  Última leitura: {} MB (orçamento DXGI: {} MB)",
                    play.peak_vram_mb, play.last_vram_mb, play.last_budget_mb
                ));
                ui.label(format!(
                    "Modo Ray Tracing na última sessão: {}",
                    if play.rt_disabled {
                        "DESLIGADO (Stand-in 1660)"
                    } else {
                        "LIGADO"
                    }
                ));
            } else {
                ui.label(RichText::new("Nenhuma sessão de gameplay registrada ainda em logs\\play.log.").color(TEXT_MUTED));
            }
        });
    }

    fn run_nv_profile_async(&mut self, ctx: egui::Context) {
        let root = self.root.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = runner::apply_nv_profile_admin(&root)
                .map(|()| "Perfil NVIDIA Shader Heap (1024 MiB) aplicado com sucesso!".to_string());
            let _ = tx.send(BgMessage::ActionDone(res));
            ctx.request_repaint();
        });
    }
}

fn card(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        });
}

fn combo(ui: &mut egui::Ui, id: &str, value: &mut String, options: &[&str], dirty: &mut bool) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(value.as_str())
        .show_ui(ui, |ui| {
            for opt in options {
                if ui.selectable_label(value.as_str() == *opt, *opt).clicked() {
                    *value = (*opt).to_string();
                    *dirty = true;
                }
            }
        });
}

fn apply_loq_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG_DARK;
    visuals.window_fill = BG_CARD;
    visuals.extreme_bg_color = Color32::from_rgb(12, 14, 20);
    visuals.selection.bg_fill = ACCENT_RED;
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(31, 36, 49);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(44, 51, 69);
    visuals.widgets.active.bg_fill = ACCENT_RED;
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);
    ctx.set_visuals(visuals);
}
