use crate::config::{ConsoleProfile, LauncherConfig, TITLE_DATA_DIR};
use crate::hardware::{self, SystemSnapshot};
use crate::profiles::HardwarePreset;
use crate::runner;
use crate::theme::{
    self, BG_BASE, BG_CARD, BG_CARD_HOVER, BG_INPUT, BG_SIDEBAR, BORDER_BRIGHT, BORDER_DIM, ERR_RED,
    LOQ_CYAN, LOQ_CYAN_SOFT, LOQ_PURPLE, LOQ_RED, LOQ_RED_HOVER, LOQ_RED_SOFT, OK_GREEN,
    OK_GREEN_SOFT, TEXT_DIM, TEXT_PRIMARY, TEXT_SECONDARY, WARN_AMBER, WARN_AMBER_SOFT,
};
use crate::updater::{self, ReleaseInfo};
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use std::path::PathBuf;
use std::process::Child;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Play,
    Graphics,
    Setup,
    Updates,
}

enum BgMessage {
    Hardware(SystemSnapshot, String),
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
    log_tail: String,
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
        theme::configure_theme(&cc.egui_ctx);
        let root = runner::runtime_root();
        let cfg = LauncherConfig::load(&root);
        let (tx, rx) = mpsc::channel();

        let mut app = Self {
            root,
            tab: Tab::Play,
            cfg,
            dirty: false,
            snap: None,
            log_tail: "Carregando logs...".into(),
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
            let tail = hardware::tail_latest_play_log(&root, 40);
            let _ = tx.send(BgMessage::Hardware(snap, tail));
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
        self.set_banner(LOQ_CYAN, "Baixando e aplicando atualização do GitHub...");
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
                self.set_banner(ERR_RED, e);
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
                self.set_banner(
                    OK_GREEN,
                    "Jogo iniciado! Os logs ao vivo estão sendo gravados em logs\\play.log.",
                );
            }
            Err(e) => {
                self.set_banner(ERR_RED, e);
            }
        }
    }

    fn poll_background(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                BgMessage::Hardware(snap, tail) => {
                    self.probing = false;
                    self.snap = Some(snap);
                    self.log_tail = tail;
                }
                BgMessage::ReleaseCheck(res) => {
                    self.checking_release = false;
                    match res {
                        Ok(Some(rel)) => {
                            self.set_banner(
                                LOQ_CYAN,
                                format!("Release encontrada no GitHub: {} ({})", rel.name, rel.tag_name),
                            );
                            self.release = Some(rel);
                        }
                        Ok(None) => {
                            self.set_banner(
                                TEXT_SECONDARY,
                                "Nenhuma Release publicada ainda em Ryannzadas/larpandoLOQ.",
                            );
                        }
                        Err(e) => self.set_banner(WARN_AMBER, e),
                    }
                }
                BgMessage::UpdateInstall(res) => {
                    self.installing_update = false;
                    match res {
                        Ok(msg) => {
                            self.set_banner(OK_GREEN, msg);
                            self.trigger_probe(ctx.clone());
                        }
                        Err(e) => self.set_banner(ERR_RED, e),
                    }
                }
                BgMessage::ActionDone(res) => match res {
                    Ok(msg) => {
                        self.set_banner(OK_GREEN, msg);
                        self.trigger_probe(ctx.clone());
                    }
                    Err(e) => self.set_banner(WARN_AMBER, e),
                },
            }
        }

        if let Some(child) = self.running_child.as_mut() {
            match child.try_wait() {
                Ok(Some(status)) => {
                    self.running_child = None;
                    runner::finalize_logs(&self.root);
                    self.set_banner(
                        LOQ_CYAN,
                        format!(
                            "Jogo encerrado (código {}). Telemetria de FPS/VRAM atualizada.",
                            status.code().unwrap_or(0)
                        ),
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

    fn warning_count(&self) -> usize {
        let Some(snap) = self.snap.as_ref() else {
            return 0;
        };
        let mut n = 0;
        if snap.in_onedrive {
            n += 1;
        }
        if snap.nvidia_overlay_running {
            n += 1;
        }
        if snap.power_plan_is_balanced() {
            n += 1;
        }
        if snap.nv_profile_ok == Some(false) {
            n += 1;
        }
        if !snap.missing_runtime_parts().is_empty() || !self.cfg.game_dir_valid() {
            n += 1;
        }
        n
    }
}

impl eframe::App for LauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_background(ctx);

        // Left navigation rail
        egui::SidePanel::left("sidebar")
            .exact_width(228.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0, BORDER_DIM))
                    .inner_margin(Margin::same(16)),
            )
            .show(ctx, |ui| {
                theme::sidebar_brand(ui);
                ui.add_space(18.0);

                ui.label(RichText::new("NAVEGAÇÃO").size(10.0).strong().color(TEXT_DIM));
                ui.add_space(6.0);

                let warns = self.warning_count();
                for (tab, icon, label, badge) in [
                    (Tab::Play, "▶", "Início & Perfis", None),
                    (Tab::Graphics, "◆", "Gráficos & RT", if self.dirty { Some(("*".into(), LOQ_RED)) } else { None }),
                    (
                        Tab::Setup,
                        "■",
                        "Setup & PC",
                        if warns > 0 { Some((warns.to_string(), WARN_AMBER)) } else { None },
                    ),
                    (Tab::Updates, "↻", "Updates & Logs", None),
                ] {
                    let active = self.tab == tab;
                    let fill = if active { LOQ_RED_SOFT } else { Color32::TRANSPARENT };
                    let stroke = if active {
                        Stroke::new(1.0, LOQ_RED.linear_multiply(0.75))
                    } else {
                        Stroke::NONE
                    };

                    let frame = egui::Frame::new()
                        .fill(fill)
                        .stroke(stroke)
                        .corner_radius(CornerRadius::same(9))
                        .inner_margin(Margin::symmetric(12, 9));

                    let resp = frame
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let icon_col = if active { LOQ_RED } else { TEXT_DIM };
                                let txt_col = if active { Color32::WHITE } else { TEXT_SECONDARY };
                                ui.label(RichText::new(icon).size(12.5).strong().color(icon_col));
                                ui.add_space(4.0);
                                ui.label(RichText::new(label).size(13.5).strong().color(txt_col));
                                if let Some((b_txt, b_col)) = badge {
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        theme::pill_badge(ui, &b_txt, b_col, b_col.linear_multiply(0.16));
                                    });
                                }
                            });
                        })
                        .response
                        .interact(egui::Sense::click());

                    if resp.clicked() {
                        self.tab = tab;
                    }
                    ui.add_space(4.0);
                }

                ui.add_space(16.0);
                ui.separator();
                ui.add_space(10.0);

                // Quick live toggle card inside sidebar
                ui.label(RichText::new("ATALHOS RÁPIDOS").size(10.0).strong().color(TEXT_DIM));
                ui.add_space(6.0);
                egui::Frame::new()
                    .fill(BG_CARD)
                    .stroke(Stroke::new(1.0, BORDER_DIM))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Ray Tracing").size(12.0).color(TEXT_PRIMARY));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if theme::toggle_switch(ui, &mut self.cfg.ray_tracing).changed() {
                                    let _ = self.save_config();
                                    self.set_banner(
                                        LOQ_CYAN,
                                        if self.cfg.ray_tracing {
                                            "Ray Tracing ativado (LARP_RT=1)."
                                        } else {
                                            "Modo Sem RT ativado (LARP_RT=0, stand-in 1660)."
                                        },
                                    );
                                }
                            });
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let mut fg_on = self.cfg.frame_generation != "off";
                            ui.label(RichText::new("Frame Gen").size(12.0).color(TEXT_PRIMARY));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if theme::toggle_switch(ui, &mut fg_on).changed() {
                                    self.cfg.frame_generation = if fg_on { "2x".into() } else { "off".into() };
                                    let _ = self.save_config();
                                }
                            });
                        });
                    });

                // Footer pinned at bottom
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(2.0);
                    if ui
                        .add(
                            egui::Button::new(RichText::new("GitHub • larpandoLOQ").size(12.0).color(TEXT_PRIMARY))
                                .fill(BG_CARD)
                                .stroke(Stroke::new(1.0, BORDER_DIM))
                                .corner_radius(CornerRadius::same(7))
                                .min_size(Vec2::new(ui.available_width(), 30.0)),
                        )
                        .clicked()
                    {
                        runner::open_path_or_url("https://github.com/Ryannzadas/larpandoLOQ");
                    }
                    ui.add_space(6.0);
                    let build = self
                        .snap
                        .as_ref()
                        .map(|s| s.build_headline.as_str())
                        .unwrap_or("Carregando...");
                    ui.label(RichText::new(build).size(10.0).color(TEXT_DIM));
                    ui.label(RichText::new(format!("{}", self.root.display())).size(10.0).color(TEXT_DIM));
                });
            });

        // Bottom status strip
        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::new()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0, BORDER_DIM))
                    .inner_margin(Margin::symmetric(16, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let game_ok = self.cfg.game_dir_valid();
                    let (col, txt) = if game_ok {
                        (OK_GREEN, format!("● Jogo vinculado: {}", self.cfg.game_dir))
                    } else {
                        (ERR_RED, "● Pasta do jogo não vinculada — configure em Setup & PC".into())
                    };
                    ui.label(RichText::new(txt).size(11.5).color(col));

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let budget = if self.cfg.stream_budget_mb == 0 {
                            "Auto".into()
                        } else {
                            format!("{} MB", self.cfg.stream_budget_mb)
                        };
                        let fg = if self.cfg.frame_generation == "off" {
                            "FG OFF".into()
                        } else {
                            format!("{} {}", self.cfg.frame_generator.to_uppercase(), self.cfg.frame_generation)
                        };
                        theme::pill_badge(ui, &format!("Budget {budget}"), TEXT_SECONDARY, BG_CARD);
                        theme::pill_badge(
                            ui,
                            &fg,
                            if self.cfg.frame_generation == "off" { TEXT_DIM } else { LOQ_CYAN },
                            if self.cfg.frame_generation == "off" { BG_CARD } else { LOQ_CYAN_SOFT },
                        );
                        theme::pill_badge(
                            ui,
                            if self.cfg.ray_tracing { "RT ON" } else { "SEM RT" },
                            if self.cfg.ray_tracing { LOQ_PURPLE } else { OK_GREEN },
                            if self.cfg.ray_tracing {
                                Color32::from_rgba_premultiplied(168, 85, 247, 28)
                            } else {
                                OK_GREEN_SOFT
                            },
                        );
                        theme::pill_badge(ui, &self.cfg.resolution, TEXT_PRIMARY, BG_CARD);
                    });
                });
            });

        // Main content area
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG_BASE).inner_margin(Margin::same(20)))
            .show(ctx, |ui| {
                if let Some((col, msg)) = self.status_banner.clone() {
                    egui::Frame::new()
                        .fill(BG_CARD)
                        .stroke(Stroke::new(1.0, col.linear_multiply(0.65)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("●").color(col));
                                ui.label(RichText::new(msg).size(13.0).strong().color(TEXT_PRIMARY));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("✕").clicked() {
                                        self.status_banner = None;
                                    }
                                });
                            });
                        });
                    ui.add_space(12.0);
                }

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.tab {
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
        // 1. Custom Gradient Hero Banner
        theme::hero_banner(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        theme::pill_badge(ui, "FORK OTIMIZADO • 4 GB VRAM", LOQ_RED, LOQ_RED_SOFT);
                        theme::pill_badge(
                            ui,
                            if self.cfg.ray_tracing { "RAY TRACING ON" } else { "STAND-IN SEM RT" },
                            if self.cfg.ray_tracing { LOQ_PURPLE } else { OK_GREEN },
                            if self.cfg.ray_tracing {
                                Color32::from_rgba_premultiplied(168, 85, 247, 28)
                            } else {
                                OK_GREEN_SOFT
                            },
                        );
                    });
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(&self.cfg.active_profile)
                            .size(24.0)
                            .strong()
                            .color(Color32::WHITE),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "4-pool D3D12MA • Shadow em RAM L0 • Pager Backoff • Draw Bind -46% • AVX2 BCPack",
                        )
                        .size(12.0)
                        .color(TEXT_SECONDARY),
                    );
                    ui.add_space(12.0);

                    ui.horizontal(|ui| {
                        // Segmented Series S / Series X switch
                        egui::Frame::new()
                            .fill(BG_INPUT)
                            .stroke(Stroke::new(1.0, BORDER_DIM))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::same(3))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    for (prof, text) in [
                                        (ConsoleProfile::SeriesS, "Series S"),
                                        (ConsoleProfile::SeriesX, "Series X"),
                                    ] {
                                        let sel = self.cfg.console == prof;
                                        let b = egui::Button::new(
                                            RichText::new(text)
                                                .size(12.0)
                                                .strong()
                                                .color(if sel { Color32::WHITE } else { TEXT_SECONDARY }),
                                        )
                                        .fill(if sel { LOQ_RED } else { Color32::TRANSPARENT })
                                        .stroke(Stroke::NONE)
                                        .corner_radius(CornerRadius::same(6))
                                        .min_size(Vec2::new(72.0, 24.0));
                                        if ui.add(b).on_hover_text(prof.label()).clicked() {
                                            self.cfg.console = prof;
                                            let _ = self.save_config();
                                        }
                                    }
                                });
                            });

                        ui.add_space(10.0);
                        if ui
                            .checkbox(&mut self.cfg.skip_intro, RichText::new("Pular intro").size(12.5))
                            .changed()
                        {
                            let _ = self.save_config();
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

                    let label = if is_running { "●  JOGANDO" } else { "▶  JOGAR" };
                    let fill = if is_running {
                        OK_GREEN
                    } else if can_launch {
                        LOQ_RED
                    } else {
                        Color32::from_rgb(52, 58, 76)
                    };
                    let btn = egui::Button::new(RichText::new(label).size(19.0).strong().color(Color32::WHITE))
                        .fill(fill)
                        .stroke(Stroke::new(
                            1.5,
                            if can_launch { LOQ_RED_HOVER } else { BORDER_DIM },
                        ))
                        .corner_radius(CornerRadius::same(11))
                        .min_size(Vec2::new(186.0, 58.0));

                    if ui.add_enabled(can_launch, btn).clicked() {
                        self.launch_game();
                    }
                });
            });
        });

        ui.add_space(14.0);

        // 2. KPI Telemetry Row (4 crisp cards)
        let tile_w = ((ui.available_width() - 30.0) / 4.0 - 26.0).max(140.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;

            let (gpu_val, gpu_sub, vram_bar) = if let Some(s) = self.snap.as_ref() {
                let vram_gb = s.gpu_vram_mb.map(|m| m as f32 / 1024.0).unwrap_or(0.0);
                let short_gpu = s
                    .gpu_name
                    .replace("NVIDIA GeForce ", "")
                    .replace(" Laptop GPU", "");
                let frac = s.last_play.as_ref().and_then(|p| {
                    s.gpu_vram_mb
                        .filter(|&tot| tot > 0)
                        .map(|tot| p.last_vram_mb as f32 / tot as f32)
                });
                (
                    format!("{vram_gb:.1} GB VRAM"),
                    format!("{short_gpu} • drv {}", s.driver_version),
                    frac,
                )
            } else {
                ("Lendo...".into(), "Consultando GPU".into(), None)
            };
            theme::kpi_tile(ui, tile_w, LOQ_RED, "Placa de Vídeo", &gpu_val, &gpu_sub, vram_bar);

            let (fps_val, fps_sub) = if let Some(p) = self.snap.as_ref().and_then(|s| s.last_play.as_ref()) {
                (
                    format!("{:.1} FPS", p.avg_fps),
                    format!("Pico {:.1} FPS • VRAM {} MB", p.peak_fps, p.last_vram_mb),
                )
            } else {
                ("—".into(), "Sem sessão no play.log".into())
            };
            theme::kpi_tile(ui, tile_w, LOQ_CYAN, "Último FPS Base", &fps_val, &fps_sub, None);

            let (sys_val, sys_sub) = if let Some(s) = self.snap.as_ref() {
                (
                    format!("{:.0} GB RAM", s.ram_total_gb),
                    format!("{} threads • {:.0} GB livre", s.cpu_threads, s.disk_free_gb),
                )
            } else {
                ("Lendo...".into(), "CPU / Memória / SSD".into())
            };
            theme::kpi_tile(ui, tile_w, LOQ_PURPLE, "Sistema & SSD", &sys_val, &sys_sub, None);

            let warns = self.warning_count();
            let (health_col, health_val, health_sub): (Color32, String, &str) = if self.snap.is_none() {
                (TEXT_DIM, "...".to_string(), "Verificando")
            } else if warns == 0 {
                (OK_GREEN, "Otimizado".to_string(), "0 alertas no Windows")
            } else {
                (
                    WARN_AMBER,
                    format!("{warns} alerta{}", if warns > 1 { "s" } else { "" }),
                    "Veja abaixo ou em Setup",
                )
            };
            theme::kpi_tile(ui, tile_w, health_col, "Saúde do Setup", &health_val, health_sub, None);
        });

        ui.add_space(16.0);

        // 3. One-click Preset Cards
        ui.horizontal(|ui| {
            ui.label(RichText::new("PERFIS EM 1 CLIQUE").size(11.5).strong().color(TEXT_DIM));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new("Salva automaticamente em options.ini, user.env e settings.ini")
                        .size(11.0)
                        .color(TEXT_DIM),
                );
            });
        });
        ui.add_space(6.0);

        let recommended = self.snap.as_ref().map(|s| HardwarePreset::recommend(s.gpu_vram_mb));
        let card_w = ((ui.available_width() - 12.0) / 2.0 - 28.0).max(260.0);

        egui::Grid::new("presets_grid")
            .num_columns(2)
            .spacing(Vec2::new(12.0, 12.0))
            .show(ui, |ui| {
                for (idx, preset) in HardwarePreset::ALL.iter().enumerate() {
                    let is_active = self.cfg.active_profile == preset.name();
                    let is_rec = recommended == Some(*preset);

                    let accent = match preset {
                        HardwarePreset::Loq4GbTurboNoRt => LOQ_RED,
                        HardwarePreset::Loq4GbWithRt => LOQ_PURPLE,
                        HardwarePreset::Laptop6Gb => LOQ_CYAN,
                        HardwarePreset::Desktop8GbPlus => OK_GREEN,
                    };
                    let tags: &[&str] = match preset {
                        HardwarePreset::Loq4GbTurboNoRt => &["Sem RT", "720p DLSS Perf", "MVFG 2x", "2000 MB"],
                        HardwarePreset::Loq4GbWithRt => &["RT ON", "720p DLSS Perf", "MVFG 2x", "2200 MB"],
                        HardwarePreset::Laptop6Gb => &["RT ON", "1080p Balanced", "MVFG 2x", "3000 MB"],
                        HardwarePreset::Desktop8GbPlus => &["RT ON", "1080p Quality", "Series X", "Auto"],
                    };

                    let frame_fill = if is_active { BG_CARD_HOVER } else { BG_CARD };
                    let frame_stroke = if is_active {
                        Stroke::new(1.5, accent)
                    } else {
                        Stroke::new(1.0, BORDER_DIM)
                    };

                    let inner = egui::Frame::new()
                        .fill(frame_fill)
                        .stroke(frame_stroke)
                        .corner_radius(CornerRadius::same(11))
                        .inner_margin(Margin::same(14))
                        .show(ui, |ui| {
                            ui.set_width(card_w);
                            ui.set_min_height(114.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(preset.name()).size(14.5).strong().color(Color32::WHITE));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if is_active {
                                        theme::pill_badge(ui, "ATIVO", accent, accent.linear_multiply(0.18));
                                    } else if is_rec {
                                        theme::pill_badge(ui, "★ IDEAL P/ SEU PC", OK_GREEN, OK_GREEN_SOFT);
                                    }
                                });
                            });
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                                for tag in tags {
                                    theme::pill_badge(ui, tag, TEXT_SECONDARY, BG_INPUT);
                                }
                            });
                            ui.add_space(6.0);
                            ui.label(RichText::new(preset.summary()).size(11.5).color(TEXT_SECONDARY));
                            ui.add_space(10.0);

                            let btn_label = if is_active { "Reaplicar perfil" } else { "Usar este perfil" };
                            let btn = egui::Button::new(RichText::new(btn_label).size(12.5).strong().color(Color32::WHITE))
                                .fill(if is_active { Color32::from_rgb(38, 46, 66) } else { accent })
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(7))
                                .min_size(Vec2::new(132.0, 28.0));
                            if ui.add(btn).clicked() {
                                preset.apply(&mut self.cfg);
                                if self.save_config() {
                                    self.set_banner(
                                        OK_GREEN,
                                        format!("Perfil '{}' aplicado e salvo com sucesso!", preset.name()),
                                    );
                                }
                            }
                        });

                    let rect = inner.response.rect;
                    let top_bar = egui::Rect::from_min_max(
                        egui::Pos2::new(rect.left() + 14.0, rect.top() + 1.0),
                        egui::Pos2::new(rect.left() + 72.0, rect.top() + 3.5),
                    );
                    ui.painter().rect_filled(top_bar, CornerRadius::same(2), accent);

                    if idx % 2 == 1 {
                        ui.end_row();
                    }
                }
            });

        ui.add_space(14.0);

        // 4. Smart Diagnostics Panel
        theme::glass_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("DIAGNÓSTICO EM TEMPO REAL").size(11.5).strong().color(TEXT_DIM));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(!self.probing, egui::Button::new("↻ Reavaliar"))
                        .clicked()
                    {
                        self.trigger_probe(ctx.clone());
                    }
                });
            });
            ui.add_space(8.0);

            if let Some(snap) = self.snap.clone() {
                let mut any_warn = false;
                if snap.in_onedrive {
                    any_warn = true;
                    diag_row(
                        ui,
                        WARN_AMBER,
                        WARN_AMBER_SOFT,
                        "ALERTA",
                        "Pasta dentro do OneDrive — mova para D:\\Larp para evitar travamentos no cache.",
                    );
                }
                if snap.nvidia_overlay_running {
                    any_warn = true;
                    diag_row(
                        ui,
                        WARN_AMBER,
                        WARN_AMBER_SOFT,
                        "VRAM",
                        "NVIDIA Overlay está aberto (~415 MB de VRAM). Desative no NVIDIA App para liberar memória.",
                    );
                }
                if snap.power_plan_is_balanced() {
                    any_warn = true;
                    diag_row(
                        ui,
                        WARN_AMBER,
                        WARN_AMBER_SOFT,
                        "ENERGIA",
                        &format!(
                            "Plano atual: {}. No Lenovo LOQ na tomada, aperte Fn + Q (LED vermelho).",
                            snap.power_plan
                        ),
                    );
                }
                if snap.nv_profile_ok == Some(false) {
                    any_warn = true;
                    ui.horizontal(|ui| {
                        theme::pill_badge(ui, "NVIDIA", WARN_AMBER, WARN_AMBER_SOFT);
                        ui.label("Perfil Shader Heap 1024 MiB não aplicado.")
                            .on_hover_text(&snap.nv_profile_detail);
                        if ui.small_button("Aplicar (Admin)").clicked() {
                            self.run_nv_profile_async(ctx.clone());
                        }
                    });
                    ui.add_space(4.0);
                }
                let missing = snap.missing_runtime_parts();
                if !missing.is_empty() {
                    any_warn = true;
                    ui.horizontal(|ui| {
                        theme::pill_badge(ui, "FALTANDO", ERR_RED, LOQ_RED_SOFT);
                        ui.label(format!("Arquivos de runtime ausentes: {}", missing.join(", ")));
                        if ui.small_button("Ir para Setup & PC").clicked() {
                            self.tab = Tab::Setup;
                        }
                    });
                    ui.add_space(4.0);
                }
                if !any_warn {
                    diag_row(
                        ui,
                        OK_GREEN,
                        OK_GREEN_SOFT,
                        "TUDO OK",
                        &format!(
                            "Energia: {} • NVIDIA Shader Heap OK • Runtime completo • Sem gargalos óbvios.",
                            snap.power_plan
                        ),
                    );
                }
            } else {
                ui.label(RichText::new("Inspecionando GPU, driver, energia e DLLs...").color(TEXT_SECONDARY));
            }
        });
    }

    fn render_graphics_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Gráficos, Ray Tracing & VRAM").size(20.0).strong().color(Color32::WHITE));
                ui.label(
                    RichText::new("Todas as alterações sincronizam options.ini, user.env, menu_style.ini e settings.ini.")
                        .size(12.0)
                        .color(TEXT_SECONDARY),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let btn = egui::Button::new(
                    RichText::new(if self.dirty { "Salvar alterações *" } else { "Salvo ✓" })
                        .size(13.0)
                        .strong()
                        .color(Color32::WHITE),
                )
                .fill(if self.dirty { LOQ_RED } else { Color32::from_rgb(38, 46, 66) })
                .corner_radius(CornerRadius::same(8))
                .min_size(Vec2::new(150.0, 34.0));
                if ui.add(btn).clicked() && self.save_config() {
                    self.set_banner(OK_GREEN, "Configurações gráficas salvas com sucesso!");
                }
            });
        });
        ui.add_space(12.0);

        // Image & Upscaling card with segmented controls
        theme::glass_card(ui, |ui| {
            ui.label(RichText::new("IMAGEM, UPSCALER & FRAME GENERATION").size(11.0).strong().color(LOQ_CYAN));
            ui.add_space(10.0);

            egui::Grid::new("gfx_seg_grid")
                .num_columns(2)
                .spacing(Vec2::new(22.0, 10.0))
                .show(ui, |ui| {
                    ui.label(RichText::new("Resolução").strong());
                    theme::segmented_strings(
                        ui,
                        &mut self.cfg.resolution,
                        &[
                            ("1280x720", "720p"),
                            ("1664x936", "936p"),
                            ("1920x1080", "1080p"),
                            ("2560x1440", "1440p"),
                            ("default", "Padrão"),
                        ],
                        &mut self.dirty,
                    );
                    ui.end_row();

                    ui.label(RichText::new("Limite de FPS").strong());
                    egui::Frame::new()
                        .fill(BG_INPUT)
                        .stroke(Stroke::new(1.0, BORDER_DIM))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(3))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;
                                for fps in [30u32, 40, 60] {
                                    let sel = self.cfg.frame_rate == fps;
                                    let b = egui::Button::new(
                                        RichText::new(format!("{fps} FPS"))
                                            .size(12.5)
                                            .strong()
                                            .color(if sel { Color32::WHITE } else { TEXT_SECONDARY }),
                                    )
                                    .fill(if sel { LOQ_RED } else { Color32::TRANSPARENT })
                                    .stroke(Stroke::NONE)
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new(66.0, 26.0));
                                    if ui.add(b).clicked() {
                                        self.cfg.frame_rate = fps;
                                        self.dirty = true;
                                    }
                                }
                            });
                        });
                    ui.end_row();

                    ui.label(RichText::new("Upscaler").strong());
                    theme::segmented_strings(
                        ui,
                        &mut self.cfg.upscaler,
                        &[("dlss", "DLSS"), ("fsr", "FSR"), ("off", "Off"), ("default", "Padrão")],
                        &mut self.dirty,
                    );
                    ui.end_row();

                    ui.label(RichText::new("Modo do Upscaler").strong());
                    theme::segmented_strings(
                        ui,
                        &mut self.cfg.upscaler_mode,
                        &[
                            ("ultra performance", "Ultra Perf"),
                            ("performance", "Perf"),
                            ("balanced", "Balanced"),
                            ("quality", "Quality"),
                            ("native", "Nativo"),
                        ],
                        &mut self.dirty,
                    );
                    ui.end_row();

                    ui.label(RichText::new("Gerador de Quadros").strong());
                    theme::segmented_strings(
                        ui,
                        &mut self.cfg.frame_generator,
                        &[("mvfg", "MVFG (8 MB)"), ("fsr", "FSR (62 MB)"), ("dlss", "DLSS FG")],
                        &mut self.dirty,
                    );
                    ui.end_row();

                    ui.label(RichText::new("Frame Generation").strong());
                    theme::segmented_strings(
                        ui,
                        &mut self.cfg.frame_generation,
                        &[("off", "OFF"), ("2x", "2x"), ("3x", "3x"), ("4x", "4x")],
                        &mut self.dirty,
                    );
                    ui.end_row();

                    ui.label(RichText::new("Detalhe de Texturas").strong());
                    theme::segmented_strings(
                        ui,
                        &mut self.cfg.texture_detail,
                        &[
                            ("2 levels down", "-2 níveis (4 GB)"),
                            ("1 level down", "-1 nível (6 GB)"),
                            ("full", "Full"),
                            ("default", "Padrão"),
                        ],
                        &mut self.dirty,
                    );
                    ui.end_row();

                    ui.label(RichText::new("NVIDIA Reflex").strong());
                    theme::segmented_strings(
                        ui,
                        &mut self.cfg.reflex,
                        &[("off", "OFF"), ("on", "ON"), ("boost", "Boost")],
                        &mut self.dirty,
                    );
                    ui.end_row();

                    ui.label(RichText::new("Nitidez / Modo Tela").strong());
                    ui.horizontal(|ui| {
                        combo(
                            ui,
                            "sharp_c",
                            &mut self.cfg.upscaler_sharpening,
                            &["off", "0.2", "0.4", "0.5", "0.7", "default"],
                            &mut self.dirty,
                        );
                        ui.add_space(8.0);
                        theme::segmented_strings(
                            ui,
                            &mut self.cfg.display_mode,
                            &[("borderless", "Borderless"), ("windowed", "Janela"), ("fullscreen", "Tela Cheia")],
                            &mut self.dirty,
                        );
                    });
                    ui.end_row();
                });
        });

        ui.add_space(12.0);

        // Fork VRAM & Engine tuning card with animated toggle switches
        theme::glass_card(ui, |ui| {
            ui.label(
                RichText::new("MOTOR LARPANDOLOQ (4 GB VRAM / RAY TRACING / CPU)")
                    .size(11.0)
                    .strong()
                    .color(LOQ_RED),
            );
            ui.add_space(10.0);

            toggle_row(
                ui,
                "Ray Tracing (LARP_RT)",
                "Desligado zera BVH na VRAM e ativa stand-ins leves (~1,1 ms) mantendo DLSS + Reflex + MVFG.",
                &mut self.cfg.ray_tracing,
                &mut self.dirty,
            );
            toggle_row(
                ui,
                "Redução agressiva de Draw Calls",
                "Aplica small_cull=2, object_dist=0.25, grass=0.25, vehicle_hd=0 e sombras/água no mínimo.",
                &mut self.cfg.low_vram_draws,
                &mut self.dirty,
            );
            toggle_row(
                ui,
                "Cópias de shadow em RAM L0 (LARP_LOW_VRAM_COPIES_IN_RAM)",
                "Move ~700 MB de cópias de leitura da VRAM dedicada para a RAM do sistema.",
                &mut self.cfg.copies_in_ram,
                &mut self.dirty,
            );
            toggle_row(
                ui,
                "Fast-path de float NVIDIA (LARP_HOST_FLOAT)",
                "Otimiza instruções de ponto flutuante nos shaders traduzidos para placas NVIDIA.",
                &mut self.cfg.host_float,
                &mut self.dirty,
            );

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(10.0);

            egui::Grid::new("vram_sliders")
                .num_columns(2)
                .spacing(Vec2::new(22.0, 8.0))
                .show(ui, |ui| {
                    ui.label(RichText::new("Orçamento de Streaming (stream_budget)").strong());
                    ui.horizontal(|ui| {
                        let mut auto = self.cfg.stream_budget_mb == 0;
                        if ui.checkbox(&mut auto, "Auto").changed() {
                            self.cfg.stream_budget_mb = if auto { 0 } else { 2000 };
                            self.dirty = true;
                        }
                        if self.cfg.stream_budget_mb > 0 {
                            if ui
                                .add(egui::Slider::new(&mut self.cfg.stream_budget_mb, 1600..=4500).suffix(" MB"))
                                .changed()
                            {
                                self.dirty = true;
                            }
                        }
                    });
                    ui.end_row();

                    ui.label(RichText::new("Limite de pipelines residentes").strong());
                    if ui
                        .add(egui::Slider::new(&mut self.cfg.drawn_pipeline_limit, 0..=4000))
                        .changed()
                    {
                        self.dirty = true;
                    }
                    ui.end_row();

                    ui.label(RichText::new("Threads de compilação do cache").strong());
                    if ui.add(egui::Slider::new(&mut self.cfg.preload_threads, 0..=16)).changed() {
                        self.dirty = true;
                    }
                    ui.end_row();

                    ui.label(RichText::new("Cache de mips mantidos na VRAM").strong());
                    if ui
                        .add(egui::Slider::new(&mut self.cfg.kept_mips_mb, 0..=256).suffix(" MB"))
                        .changed()
                    {
                        self.dirty = true;
                    }
                    ui.end_row();
                });
        });
    }

    fn render_setup_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(RichText::new("Setup & Otimização do Windows").size(20.0).strong().color(Color32::WHITE));
        ui.label(
            RichText::new("Tudo em 1 clique pra deixar o PC (teu ou dos teus amigos) redondo sem editar arquivos.")
                .size(12.0)
                .color(TEXT_SECONDARY),
        );
        ui.add_space(12.0);

        // 1. Game folder
        theme::glass_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("1. PASTA DO JOGO").size(11.5).strong().color(LOQ_CYAN));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.cfg.game_dir_valid() {
                        theme::pill_badge(ui, "✓ VINCULADA", OK_GREEN, OK_GREEN_SOFT);
                    } else {
                        theme::pill_badge(ui, "✗ PENDENTE", ERR_RED, LOQ_RED_SOFT);
                    }
                });
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let edit = egui::TextEdit::singleline(&mut self.cfg.game_dir)
                    .desired_width((ui.available_width() - 130.0).max(260.0))
                    .hint_text(r"Selecione a pasta com game_scarlett_master.exe");
                if ui.add(edit).changed() {
                    self.dirty = true;
                }
                if ui
                    .add(
                        egui::Button::new(RichText::new("Procurar...").strong().color(Color32::WHITE))
                            .fill(LOQ_RED)
                            .corner_radius(CornerRadius::same(7)),
                    )
                    .clicked()
                    && let Some(folder) = rfd::FileDialog::new().set_title("Selecione a pasta do jogo").pick_folder()
                {
                    self.cfg.game_dir = folder.to_string_lossy().to_string();
                    if self.save_config() {
                        self.set_banner(OK_GREEN, "Pasta do jogo vinculada e salva em game-dir.txt!");
                    }
                }
            });
        });

        ui.add_space(12.0);

        // 2. Runtime DLL Importer
        theme::glass_card(ui, |ui| {
            let dlls_ok = self
                .snap
                .as_ref()
                .map(|s| s.has_d3d12_agility && s.has_dlss && s.has_fsr)
                .unwrap_or(false);
            ui.horizontal(|ui| {
                ui.label(RichText::new("2. BIBLIOTECAS DE RUNTIME (D3D12, DLSS, FSR)").size(11.5).strong().color(LOQ_CYAN));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if dlls_ok {
                        theme::pill_badge(ui, "✓ INSTALADAS", OK_GREEN, OK_GREEN_SOFT);
                    } else {
                        theme::pill_badge(ui, "⚠ IMPORTAR", WARN_AMBER, WARN_AMBER_SOFT);
                    }
                });
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "O pacote do GitHub não carrega DLLs proprietárias da Microsoft/NVIDIA/AMD. Se estiver instalando do zero, selecione a pasta de um Larp oficial já baixado para importar tudo em 1 clique.",
                )
                .size(12.0)
                .color(TEXT_SECONDARY),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("Importar DLLs de outra pasta...").strong().color(Color32::WHITE))
                            .fill(Color32::from_rgb(38, 46, 66))
                            .stroke(Stroke::new(1.0, BORDER_BRIGHT))
                            .corner_radius(CornerRadius::same(7)),
                    )
                    .clicked()
                    && let Some(src) = rfd::FileDialog::new()
                        .set_title("Selecione a pasta de um Larp existente")
                        .pick_folder()
                {
                    match runner::import_runtime_dlls(&src, &self.root, self.import_saves_too) {
                        Ok(msg) => {
                            self.set_banner(OK_GREEN, msg);
                            self.trigger_probe(ctx.clone());
                        }
                        Err(e) => self.set_banner(ERR_RED, e),
                    }
                }
                ui.add_space(8.0);
                ui.checkbox(&mut self.import_saves_too, "Importar saves e storage juntos");
            });
        });

        ui.add_space(12.0);

        // 3. One-click Windows Tweaks & Shortcuts
        theme::glass_card(ui, |ui| {
            ui.label(RichText::new("3. OTIMIZAÇÕES DO WINDOWS & ATALHOS").size(11.5).strong().color(LOQ_CYAN));
            ui.add_space(10.0);

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                if ui
                    .button("Aplicar NVIDIA Shader Heap 1024 MiB (Admin)")
                    .on_hover_text("Evita crash 0x887A0005 Device Lost em GPUs NVIDIA")
                    .clicked()
                {
                    self.run_nv_profile_async(ctx.clone());
                }
                if ui
                    .button("Exclusão no Windows Defender p/ cache\\ (Admin)")
                    .on_hover_text("Evita o antivírus atrasar o carregamento de ~90k blobs de shader")
                    .clicked()
                {
                    let root = self.root.clone();
                    let tx = self.tx.clone();
                    let ctx_c = ctx.clone();
                    std::thread::spawn(move || {
                        let res = runner::add_defender_exclusion_admin(&root)
                            .map(|()| "Exclusão do Windows Defender aplicada em cache\\!".to_string());
                        let _ = tx.send(BgMessage::ActionDone(res));
                        ctx_c.request_repaint();
                    });
                }
                if ui
                    .button("Abrir Memória Virtual (Pagefile)")
                    .on_hover_text("Recomendado em 16 GB RAM: 16384–32768 MB no SSD D:")
                    .clicked()
                {
                    runner::open_virtual_memory_settings();
                }
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);

            ui.horizontal_wrapped(|ui| {
                if ui.button("Abrir Saves").clicked() {
                    let p = self.root.join("data").join(TITLE_DATA_DIR).join("saves");
                    let _ = std::fs::create_dir_all(&p);
                    runner::open_path_or_url(&p.to_string_lossy());
                }
                if ui.button("Abrir Logs").clicked() {
                    let p = self.root.join("logs");
                    let _ = std::fs::create_dir_all(&p);
                    runner::open_path_or_url(&p.to_string_lossy());
                }
                if ui.button("Abrir Pasta do Launcher").clicked() {
                    runner::open_path_or_url(&self.root.to_string_lossy());
                }
            });
        });
    }

    fn render_updates_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(RichText::new("Atualizações & Logs ao Vivo").size(20.0).strong().color(Color32::WHITE));
        ui.add_space(12.0);

        theme::glass_card(ui, |ui| {
            ui.label(RichText::new("ATUALIZADOR DO GITHUB • RYANNZADAS/LARPANDOLOQ").size(11.0).strong().color(LOQ_CYAN));
            ui.add_space(6.0);
            ui.label(
                RichText::new("Baixa a última Release oficial e atualiza apenas bin\\larp.exe, shader-replace\\ e BUILD.txt. Saves, cache e configs continuam intactos.")
                    .size(12.0)
                    .color(TEXT_SECONDARY),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !self.checking_release,
                        egui::Button::new(RichText::new("↻ Verificar nova versão").strong().color(Color32::WHITE))
                            .fill(LOQ_RED)
                            .corner_radius(CornerRadius::same(7)),
                    )
                    .clicked()
                {
                    self.trigger_release_check(ctx.clone());
                }
                if ui.button("Abrir Releases no Navegador").clicked() {
                    runner::open_path_or_url(updater::RELEASES_URL);
                }
            });

            if let Some(rel) = self.release.clone() {
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    theme::pill_badge(ui, &rel.tag_name, OK_GREEN, OK_GREEN_SOFT);
                    ui.label(RichText::new(&rel.name).strong().color(Color32::WHITE));
                });
                ui.add_space(6.0);
                if let Some(zip_url) = rel.zip_url {
                    let btn_label = format!(
                        "↓ Instalar atualização ({})",
                        rel.zip_name.as_deref().unwrap_or("pacote .zip")
                    );
                    if ui
                        .add_enabled(
                            !self.installing_update && self.running_child.is_none(),
                            egui::Button::new(RichText::new(btn_label).strong().color(Color32::WHITE))
                                .fill(OK_GREEN)
                                .corner_radius(CornerRadius::same(7)),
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

        ui.add_space(12.0);

        // Live monospace play.log viewer
        theme::glass_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("ÚLTIMAS 40 LINHAS DO PLAY.LOG").size(11.0).strong().color(LOQ_CYAN));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(!self.probing, egui::Button::new("↻ Atualizar log"))
                        .clicked()
                    {
                        self.trigger_probe(ctx.clone());
                    }
                });
            });
            ui.add_space(8.0);
            egui::Frame::new()
                .fill(BG_INPUT)
                .stroke(Stroke::new(1.0, BORDER_DIM))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::both()
                        .max_height(260.0)
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(&self.log_tail)
                                    .monospace()
                                    .size(11.0)
                                    .color(TEXT_SECONDARY),
                            );
                        });
                });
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

fn diag_row(ui: &mut egui::Ui, fg: Color32, bg: Color32, tag: &str, text: &str) {
    ui.horizontal_wrapped(|ui| {
        theme::pill_badge(ui, tag, fg, bg);
        ui.label(RichText::new(text).size(12.5).color(TEXT_PRIMARY));
    });
    ui.add_space(4.0);
}

fn toggle_row(ui: &mut egui::Ui, title: &str, desc: &str, val: &mut bool, dirty: &mut bool) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(title).size(13.0).strong().color(TEXT_PRIMARY));
            ui.label(RichText::new(desc).size(11.5).color(TEXT_SECONDARY));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if theme::toggle_switch(ui, val).changed() {
                *dirty = true;
            }
        });
    });
    ui.add_space(6.0);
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
