use crate::config::{ConsoleProfile, LauncherConfig, TITLE_DATA_DIR};
use crate::hardware::{self, SystemSnapshot};
use crate::profiles::HardwarePreset;
use crate::runner;
use crate::theme::{
    self, BG_BASE, BG_CARD, BG_CARD_HOVER, BG_INPUT, BG_NAV_ACTIVE, BG_SIDEBAR, BORDER_DIM,
    BORDER_SUBTLE, ERR_RED, LOQ_CYAN, LOQ_CYAN_BG, LOQ_PURPLE, LOQ_PURPLE_BG, LOQ_RED, LOQ_RED_BG,
    NavIcon, OK_GREEN, OK_GREEN_BG, TEXT_DIM, TEXT_PRIMARY, TEXT_SECONDARY, WARN_AMBER,
    WARN_AMBER_BG,
};
use crate::updater::{
    self, AppliedUpdateNotice, InstallOutcome, InstalledVersion, ReleaseInfo, UpdateAvailability,
    UpdateProgress,
};
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Play,
    Profiles,
    Setup,
    Advanced,
    Console,
}

enum BgMessage {
    Hardware(SystemSnapshot, String, InstalledVersion),
    ReleaseCheck {
        result: Result<Option<ReleaseInfo>, String>,
        silent: bool,
    },
    UpdateProgress {
        target_tag: String,
        progress: UpdateProgress,
    },
    UpdateFinished(Result<InstallOutcome, String>),
    ActionDone(Result<String, String>),
}

pub struct LauncherApp {
    root: PathBuf,
    tab: Tab,
    cfg: LauncherConfig,
    snap: Option<SystemSnapshot>,
    installed_version: InstalledVersion,
    post_update_notice: Option<AppliedUpdateNotice>,
    dismissed_update_banner: bool,
    log_tail: String,
    probing: bool,
    running_child: Option<Child>,
    status_banner: Option<(Color32, String)>,
    import_saves_too: bool,
    release: Option<ReleaseInfo>,
    last_release_err: Option<String>,
    checking_release: bool,
    installing_update: bool,
    update_progress: Option<(String, UpdateProgress)>,
    pending_exit_at: Option<Instant>,
    tx: mpsc::Sender<BgMessage>,
    rx: Receiver<BgMessage>,
}

impl LauncherApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::configure_theme(&cc.egui_ctx);
        let root = runner::runtime_root();
        updater::cleanup_old_launcher_binary_async(root.clone());
        let post_update_notice = updater::take_post_update_notice(&root);
        let installed_version = updater::read_installed_version(&root);
        let cfg = LauncherConfig::load(&root);
        let (tx, rx) = mpsc::channel();

        let mut app = Self {
            root,
            tab: Tab::Play,
            cfg,
            snap: None,
            installed_version,
            post_update_notice,
            dismissed_update_banner: false,
            log_tail: "Carregando logs...".into(),
            probing: false,
            running_child: None,
            status_banner: None,
            import_saves_too: true,
            release: None,
            last_release_err: None,
            checking_release: false,
            installing_update: false,
            update_progress: None,
            pending_exit_at: None,
            tx,
            rx,
        };
        app.trigger_probe(cc.egui_ctx.clone());
        app.trigger_release_check(cc.egui_ctx.clone(), true);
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
            let tail = hardware::tail_latest_play_log(&root, 60);
            let installed = updater::read_installed_version(&root);
            let _ = tx.send(BgMessage::Hardware(snap, tail, installed));
            ctx.request_repaint();
        });
    }

    fn trigger_release_check(&mut self, ctx: egui::Context, silent: bool) {
        if self.checking_release {
            return;
        }
        self.checking_release = true;
        if !silent {
            self.last_release_err = None;
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = updater::check_latest_release();
            let _ = tx.send(BgMessage::ReleaseCheck { result, silent });
            ctx.request_repaint();
        });
    }

    fn trigger_update_install(&mut self, rel: ReleaseInfo, ctx: egui::Context) {
        if self.installing_update || self.running_child.is_some() {
            return;
        }
        self.installing_update = true;
        self.dismissed_update_banner = true;
        self.post_update_notice = None;
        self.status_banner = None;
        let target_tag = rel.tag_name.clone();
        self.update_progress = Some((
            target_tag.clone(),
            UpdateProgress::Downloading {
                downloaded: 0,
                total: rel.zip_size,
            },
        ));

        let root = self.root.clone();
        let installed = self.installed_version.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = updater::download_and_install_release(&rel, &installed, &root, |progress| {
                let _ = tx.send(BgMessage::UpdateProgress {
                    target_tag: target_tag.clone(),
                    progress,
                });
                ctx.request_repaint();
            });

            match res {
                Ok(outcome) => {
                    // Brief pause so the user clearly sees the "Reiniciando..." step before the window swaps.
                    std::thread::sleep(Duration::from_millis(450));
                    match updater::spawn_relaunch(&outcome.relaunch_exe, &root) {
                        Ok(()) => {
                            let _ = tx.send(BgMessage::UpdateFinished(Ok(outcome)));
                        }
                        Err(e) => {
                            let _ = tx.send(BgMessage::UpdateFinished(Err(e)));
                        }
                    }
                }
                Err(e) => {
                    let _ = tx.send(BgMessage::UpdateFinished(Err(e)));
                }
            }
            ctx.request_repaint();
        });
    }

    fn release_availability(&self) -> Option<UpdateAvailability> {
        let rel = self.release.as_ref()?;
        Some(updater::check_availability(&self.installed_version, rel))
    }

    fn has_newer_release(&self) -> bool {
        self.release_availability() == Some(UpdateAvailability::Available)
    }

    fn set_banner(&mut self, color: Color32, msg: impl Into<String>) {
        self.status_banner = Some((color, msg.into()));
    }

    fn save_config(&mut self) -> bool {
        match self.cfg.save(&self.root) {
            Ok(()) => true,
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
                    "Jogo iniciado! Logs ao vivo sendo gravados em logs\\play.log.",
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
                BgMessage::Hardware(snap, tail, installed) => {
                    self.probing = false;
                    self.snap = Some(snap);
                    self.log_tail = tail;
                    self.installed_version = installed;
                }
                BgMessage::ReleaseCheck { result, silent } => {
                    self.checking_release = false;
                    match result {
                        Ok(Some(rel)) => {
                            self.last_release_err = None;
                            let avail = updater::check_availability(&self.installed_version, &rel);
                            self.release = Some(rel.clone());
                            if avail == UpdateAvailability::Available {
                                self.dismissed_update_banner = false;
                                if !silent {
                                    self.set_banner(
                                        LOQ_CYAN,
                                        format!(
                                            "Nova versão disponível: {} (instalada: {}). Clique em Atualizar e Reiniciar!",
                                            rel.tag_name, self.installed_version.tag
                                        ),
                                    );
                                }
                            } else if !silent {
                                self.set_banner(
                                    OK_GREEN,
                                    format!(
                                        "Tudo atualizado! Você já está na última versão ({}).",
                                        self.installed_version.display_label()
                                    ),
                                );
                            }
                        }
                        Ok(None) => {
                            self.last_release_err = None;
                            if !silent {
                                self.set_banner(
                                    TEXT_SECONDARY,
                                    format!(
                                        "Nenhuma release encontrada no GitHub (local: {}).",
                                        self.installed_version.display_label()
                                    ),
                                );
                            }
                        }
                        Err(e) => {
                            self.last_release_err = Some(e.clone());
                            if !silent {
                                self.set_banner(WARN_AMBER, e);
                            }
                        }
                    }
                }
                BgMessage::UpdateProgress { target_tag, progress } => {
                    self.update_progress = Some((target_tag, progress));
                }
                BgMessage::UpdateFinished(res) => match res {
                    Ok(_) => {
                        self.pending_exit_at = Some(Instant::now());
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        ctx.request_repaint();
                    }
                    Err(e) => {
                        self.installing_update = false;
                        self.update_progress = None;
                        self.set_banner(ERR_RED, e);
                        self.trigger_probe(ctx.clone());
                    }
                },
                BgMessage::ActionDone(res) => match res {
                    Ok(msg) => {
                        self.set_banner(OK_GREEN, msg);
                        self.trigger_probe(ctx.clone());
                    }
                    Err(e) => self.set_banner(WARN_AMBER, e),
                },
            }
        }

        if let Some(started) = self.pending_exit_at {
            if started.elapsed() > Duration::from_millis(600) {
                std::process::exit(0);
            }
            ctx.request_repaint_after(Duration::from_millis(50));
        }

        if self.installing_update {
            ctx.request_repaint_after(Duration::from_millis(60));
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

    fn runtime_ready_counts(&self) -> (usize, usize) {
        let Some(s) = self.snap.as_ref() else {
            return (0, 5);
        };
        let mut ok = 0;
        if s.has_larp_exe {
            ok += 1;
        }
        if s.has_d3d12_agility {
            ok += 1;
        }
        if s.has_dlss {
            ok += 1;
        }
        if s.has_fsr {
            ok += 1;
        }
        if s.has_shader_replace {
            ok += 1;
        }
        (ok, 5)
    }

    fn can_launch(&self) -> bool {
        let missing = self
            .snap
            .as_ref()
            .map(|s| !s.missing_runtime_parts().is_empty())
            .unwrap_or(false);
        !self.installing_update && self.running_child.is_none() && self.cfg.game_dir_valid() && !missing
    }
}

impl eframe::App for LauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_background(ctx);

        // 1. Clean Carbon-Black Left Sidebar (Vodka-inspired geometry + LOQ Crimson accent)
        egui::SidePanel::left("sidebar")
            .exact_width(206.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(16, 18)),
            )
            .show(ctx, |ui| {
                theme::sidebar_brand(ui);
                ui.add_space(22.0);

                let warns = self.warning_count();
                let has_update = self.has_newer_release();
                let nav_items: [(Tab, NavIcon, &str, Option<(String, Color32, Color32)>); 5] = [
                    (Tab::Play, NavIcon::Play, "Jogar", None),
                    (Tab::Profiles, NavIcon::Profiles, "Perfis", None),
                    (
                        Tab::Setup,
                        NavIcon::Setup,
                        "Setup do PC",
                        if warns > 0 {
                            Some((warns.to_string(), WARN_AMBER, WARN_AMBER_BG))
                        } else {
                            None
                        },
                    ),
                    (Tab::Advanced, NavIcon::Sliders, "Avançado", None),
                    (
                        Tab::Console,
                        NavIcon::Console,
                        "Console",
                        if has_update {
                            Some(("NOVO".to_string(), LOQ_CYAN, LOQ_CYAN_BG))
                        } else {
                            None
                        },
                    ),
                ];

                for (tab, icon, label, badge) in nav_items {
                    let active = self.tab == tab;
                    let fill = if active { BG_NAV_ACTIVE } else { Color32::TRANSPARENT };
                    let frame = egui::Frame::new()
                        .fill(fill)
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(11, 9));

                    let resp = frame
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let icon_col = if active { LOQ_RED } else { TEXT_DIM };
                                let txt_col = if active { Color32::WHITE } else { TEXT_SECONDARY };
                                theme::paint_nav_icon(ui, icon, icon_col);
                                ui.add_space(4.0);
                                ui.label(RichText::new(label).size(13.5).strong().color(txt_col));
                                if let Some((b_txt, b_fg, b_bg)) = badge {
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        theme::pill_badge(ui, &b_txt, b_fg, b_bg);
                                    });
                                }
                            });
                        })
                        .response
                        .interact(egui::Sense::click());

                    if resp.clicked() {
                        self.tab = tab;
                    }
                    ui.add_space(3.0);
                }

                // Bottom pinned GitHub + Version/Update card (top-down with spacer so inner vertical frame never expands)
                let avail = self.release_availability();
                let footer_h = if avail == Some(UpdateAvailability::Available) {
                    152.0
                } else {
                    144.0
                };
                ui.add_space((ui.available_height() - footer_h).max(16.0));

                ui.label(
                    RichText::new(format!("{}", self.root.display()))
                        .size(10.0)
                        .color(TEXT_DIM),
                );
                ui.add_space(6.0);

                // GitHub Fork Card Button
                let gh_btn = egui::Button::new(
                    RichText::new("GitHub • larpandoLOQ")
                        .size(12.0)
                        .strong()
                        .color(Color32::WHITE),
                )
                .fill(Color32::from_rgb(33, 38, 52))
                .stroke(Stroke::new(1.0, BORDER_DIM))
                .corner_radius(CornerRadius::same(8))
                .min_size(Vec2::new(ui.available_width(), 34.0));
                if ui.add(gh_btn).clicked() {
                    runner::open_path_or_url("https://github.com/Ryannzadas/larpandoLOQ");
                }

                ui.add_space(8.0);

                let card_border = if avail == Some(UpdateAvailability::Available) {
                    LOQ_CYAN.linear_multiply(0.65)
                } else if self.post_update_notice.is_some() {
                    OK_GREEN.linear_multiply(0.55)
                } else {
                    BORDER_SUBTLE
                };
                let dot_col = match avail {
                    Some(UpdateAvailability::Available) => LOQ_CYAN,
                    Some(UpdateAvailability::UpToDate | UpdateAvailability::Ahead) => OK_GREEN,
                    None => TEXT_DIM,
                };

                egui::Frame::new()
                    .fill(BG_CARD)
                    .stroke(Stroke::new(1.0, card_border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 5.0;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                theme::status_dot(ui, dot_col);
                                ui.label(
                                    RichText::new(&self.installed_version.tag)
                                        .size(11.5)
                                        .strong()
                                        .color(TEXT_PRIMARY),
                                );
                                if let Some(sha) = self.installed_version.short_commit() {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(sha)
                                                    .monospace()
                                                    .size(10.0)
                                                    .color(TEXT_DIM),
                                            );
                                        },
                                    );
                                }
                            });

                            if self.installing_update {
                                ui.label(
                                    RichText::new("Instalando atualização...")
                                        .size(10.5)
                                        .strong()
                                        .color(LOQ_CYAN),
                                );
                            } else if avail == Some(UpdateAvailability::Available)
                                && let Some(rel) = self.release.clone()
                            {
                                let btn = egui::Button::new(
                                    RichText::new(format!("Nova: {} →", rel.tag_name))
                                        .size(11.0)
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(LOQ_RED)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(6))
                                .min_size(Vec2::new(ui.available_width(), 24.0));
                                if ui.add(btn).clicked() {
                                    self.tab = Tab::Console;
                                }
                            } else {
                                ui.horizontal(|ui| {
                                    let status_label = if self.checking_release {
                                        ("Verificando...", TEXT_DIM)
                                    } else if matches!(
                                        avail,
                                        Some(UpdateAvailability::UpToDate | UpdateAvailability::Ahead)
                                    ) {
                                        ("Atualizado", OK_GREEN)
                                    } else {
                                        ("Versão instalada", TEXT_DIM)
                                    };
                                    ui.label(
                                        RichText::new(status_label.0)
                                            .size(10.5)
                                            .strong()
                                            .color(status_label.1),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let link = ui.add_enabled(
                                                !self.checking_release,
                                                egui::Button::new(
                                                    RichText::new("Checar")
                                                        .size(10.5)
                                                        .color(TEXT_SECONDARY),
                                                )
                                                .frame(false),
                                            );
                                            if link.clicked() {
                                                self.tab = Tab::Console;
                                                self.trigger_release_check(ctx.clone(), false);
                                            }
                                        },
                                    );
                                });
                            }
                        });
                    });
            });

        // 2. Anchored Bottom Action Bar (Status left, Secondary + Primary Play CTA right)
        egui::TopBottomPanel::bottom("action_footer")
            .frame(
                egui::Frame::new()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(22, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let is_running = self.running_child.is_some();
                    let can_launch = self.can_launch();
                    let (dot_col, status_txt) = if is_running {
                        (WARN_AMBER, "Jogo em execução...")
                    } else if can_launch {
                        (OK_GREEN, "Pronto pra jogar")
                    } else if !self.cfg.game_dir_valid() {
                        (ERR_RED, "Selecione a pasta do jogo em Setup do PC")
                    } else {
                        (WARN_AMBER, "Importe as DLLs de runtime em Setup do PC")
                    };

                    theme::status_dot(ui, dot_col);
                    ui.label(RichText::new(status_txt).size(12.5).color(TEXT_PRIMARY));
                    ui.add_space(8.0);
                    theme::pill_badge(ui, &self.cfg.active_profile, TEXT_SECONDARY, BG_CARD);

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let cta_label = if is_running { "●  Rodando" } else { "▶  Jogar" };
                        if theme::play_cta_button(ui, cta_label, can_launch, is_running).clicked() {
                            self.launch_game();
                        }
                        ui.add_space(8.0);
                        if theme::secondary_button(ui, "Perfis 1-Clique").clicked() {
                            self.tab = Tab::Profiles;
                        }
                    });
                });
            });

        // 3. Main Content Panel
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG_BASE).inner_margin(Margin::symmetric(28, 18)))
            .show(ctx, |ui| {
                self.render_post_update_card(ui);
                self.render_available_update_bar(ui, ctx);

                if let Some((col, msg)) = self.status_banner.clone() {
                    let bg = if col == OK_GREEN {
                        OK_GREEN_BG
                    } else if col == WARN_AMBER {
                        WARN_AMBER_BG
                    } else if col == ERR_RED {
                        LOQ_RED_BG
                    } else {
                        LOQ_CYAN_BG
                    };
                    egui::Frame::new()
                        .fill(bg)
                        .stroke(Stroke::new(1.0, col.linear_multiply(0.55)))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                theme::status_dot(ui, col);
                                ui.label(RichText::new(msg).size(12.5).strong().color(TEXT_PRIMARY));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui
                                        .add(egui::Button::new(RichText::new("×").size(14.0).color(TEXT_SECONDARY)).frame(false))
                                        .clicked()
                                    {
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
                        Tab::Play => self.render_play_tab(ui),
                        Tab::Profiles => self.render_profiles_tab(ui),
                        Tab::Setup => self.render_setup_tab(ui, ctx),
                        Tab::Advanced => self.render_advanced_tab(ui),
                        Tab::Console => self.render_console_tab(ui, ctx),
                    });
            });

        // 4. Centered Update Progress Modal (blocks accidental clicks while downloading/restarting)
        self.render_update_modal(ctx);
    }
}

impl LauncherApp {
    /// Prominent green confirmation card shown once right after the launcher restarts from an update.
    fn render_post_update_card(&mut self, ui: &mut egui::Ui) {
        let Some(notice) = self.post_update_notice.clone() else {
            return;
        };

        let mut dismiss = false;
        let mut open_console = false;

        egui::Frame::new()
            .fill(OK_GREEN_BG)
            .stroke(Stroke::new(1.2, OK_GREEN.linear_multiply(0.75)))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(14, 11))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    ui.horizontal(|ui| {
                        theme::status_dot(ui, OK_GREEN);
                        let title = if notice.was_reinstall {
                            "Reinstalação aplicada e launcher reiniciado!"
                        } else {
                            "Atualização aplicada e launcher reiniciado!"
                        };
                        ui.label(RichText::new(title).size(13.0).strong().color(Color32::WHITE));
                        ui.add_space(4.0);
                        let badge_txt = if notice.was_reinstall {
                            notice.to_tag.clone()
                        } else {
                            format!("{} → {}", notice.from_version, notice.to_tag)
                        };
                        theme::pill_badge(ui, &badge_txt, OK_GREEN, BG_INPUT);

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let ok_btn = egui::Button::new(
                                RichText::new("Entendi").size(11.5).strong().color(Color32::WHITE),
                            )
                            .fill(OK_GREEN)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(6))
                            .min_size(Vec2::new(66.0, 24.0));
                            if ui.add(ok_btn).clicked() {
                                dismiss = true;
                            }
                            ui.add_space(6.0);
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Ver novidades")
                                            .size(11.5)
                                            .color(TEXT_PRIMARY),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                            {
                                open_console = true;
                            }
                        });
                    });

                    let sha = notice
                        .commit
                        .as_deref()
                        .map(|s| if s.len() >= 8 { &s[..8] } else { s })
                        .unwrap_or("rtx2050");
                    let scope = if notice.launcher_updated {
                        "launcher + bin\\larp.exe"
                    } else {
                        "bin\\larp.exe"
                    };
                    ui.label(
                        RichText::new(format!(
                            "{} · build {} · {} arquivos atualizados ({}) · Saves, cache e configs intactos.",
                            notice.to_name, sha, notice.files_updated, scope
                        ))
                        .size(11.5)
                        .color(TEXT_PRIMARY),
                    );

                    let summary_lines = updater::summarize_release_notes(&notice.release_notes, 3);
                    if !summary_lines.is_empty() {
                        ui.add_space(2.0);
                        for line in summary_lines {
                            ui.label(RichText::new(line).size(11.0).color(TEXT_SECONDARY));
                        }
                    }
                });
            });
        ui.add_space(12.0);

        if open_console {
            self.tab = Tab::Console;
        }
        if dismiss {
            self.post_update_notice = None;
        }
    }

    /// Compact 1-line notification strip shown on top of the Play/Profiles/Setup tabs whenever
    /// a newer release is detected on GitHub.
    fn render_available_update_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.dismissed_update_banner
            || self.post_update_notice.is_some()
            || self.installing_update
            || self.tab == Tab::Console
            || !self.has_newer_release()
        {
            return;
        }
        let Some(rel) = self.release.clone() else {
            return;
        };

        egui::Frame::new()
            .fill(LOQ_CYAN_BG)
            .stroke(Stroke::new(1.0, LOQ_CYAN.linear_multiply(0.65)))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    theme::status_dot(ui, LOQ_CYAN);
                    ui.label(
                        RichText::new("Nova versão disponível:")
                            .size(12.5)
                            .strong()
                            .color(Color32::WHITE),
                    );
                    theme::pill_badge(ui, &rel.tag_name, LOQ_CYAN, BG_INPUT);
                    if let Some(sz) = rel.zip_size {
                        ui.label(
                            RichText::new(format!("({})", updater::format_mb(sz)))
                                .size(11.5)
                                .color(TEXT_SECONDARY),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("×").size(14.0).color(TEXT_SECONDARY),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            self.dismissed_update_banner = true;
                        }
                        ui.add_space(4.0);
                        if rel.zip_url.is_some() {
                            let btn = egui::Button::new(
                                RichText::new("Atualizar e Reiniciar")
                                    .size(11.5)
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(OK_GREEN)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(6))
                            .min_size(Vec2::new(0.0, 26.0));
                            if ui
                                .add_enabled(self.running_child.is_none(), btn)
                                .on_disabled_hover_text("Feche o jogo antes de atualizar")
                                .clicked()
                            {
                                self.trigger_update_install(rel.clone(), ctx.clone());
                            }
                            ui.add_space(6.0);
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Ver novidades")
                                        .size(11.5)
                                        .color(TEXT_PRIMARY),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            self.tab = Tab::Console;
                        }
                    });
                });
            });
        ui.add_space(10.0);
    }

    /// Full-window dark scrim + centered progress dialog during live download, extract, and restart.
    fn render_update_modal(&self, ctx: &egui::Context) {
        let Some((target_tag, progress)) = self.update_progress.as_ref() else {
            return;
        };

        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("loq_update_scrim"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .interactable(true)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click_and_drag());
                ui.painter().rect_filled(
                    rect,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(8, 9, 13, 215),
                );
            });

        egui::Area::new(egui::Id::new("loq_update_modal"))
            .order(egui::Order::Tooltip)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                let (stage_badge, stage_col, headline, detail, fraction, bar_text) = match progress {
                    UpdateProgress::Downloading { downloaded, total } => {
                        let frac = total
                            .filter(|&t| t > 0)
                            .map(|t| (*downloaded as f32 / t as f32).clamp(0.0, 1.0))
                            .unwrap_or(0.15);
                        let lbl = match total {
                            Some(t) if *t > 0 => format!(
                                "{} / {} ({:.0}%)",
                                updater::format_mb(*downloaded),
                                updater::format_mb(*t),
                                frac * 100.0
                            ),
                            _ => updater::format_mb(*downloaded),
                        };
                        (
                            "ETAPA 1/3 · DOWNLOAD",
                            LOQ_CYAN,
                            format!("Baixando {target_tag}..."),
                            "Conectado ao GitHub Releases (Ryannzadas/larpandoLOQ).".to_string(),
                            frac,
                            lbl,
                        )
                    }
                    UpdateProgress::Extracting {
                        current,
                        total,
                        file_name,
                    } => {
                        let frac = if *total > 0 {
                            (*current as f32 / *total as f32).clamp(0.0, 1.0)
                        } else {
                            0.5
                        };
                        (
                            "ETAPA 2/3 · INSTALAÇÃO",
                            LOQ_CYAN,
                            format!("Instalando {target_tag}..."),
                            format!("Atualizando {file_name} ({current}/{total})"),
                            frac,
                            format!("{current} / {total} arquivos"),
                        )
                    }
                    UpdateProgress::Restarting { to_tag } => (
                        "ETAPA 3/3 · REINICIANDO",
                        OK_GREEN,
                        format!("{to_tag} instalado!"),
                        "Reiniciando o larpandoLOQ Launcher automaticamente...".to_string(),
                        1.0,
                        "100% — Reiniciando...".to_string(),
                    ),
                };

                egui::Frame::new()
                    .fill(BG_CARD)
                    .stroke(Stroke::new(1.5, stage_col.linear_multiply(0.8)))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(22))
                    .show(ui, |ui| {
                        ui.set_width(430.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 10.0;
                            ui.horizontal(|ui| {
                                let pill_bg = if stage_col == OK_GREEN {
                                    OK_GREEN_BG
                                } else {
                                    LOQ_CYAN_BG
                                };
                                theme::pill_badge(ui, stage_badge, stage_col, pill_bg);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "{} → {}",
                                                self.installed_version.tag, target_tag
                                            ))
                                            .monospace()
                                            .size(11.0)
                                            .color(TEXT_SECONDARY),
                                        );
                                    },
                                );
                            });

                            ui.label(
                                RichText::new(headline)
                                    .size(19.0)
                                    .strong()
                                    .color(Color32::WHITE),
                            );
                            ui.label(RichText::new(detail).size(12.5).color(TEXT_SECONDARY));

                            ui.add(
                                egui::ProgressBar::new(fraction)
                                    .desired_height(20.0)
                                    .fill(stage_col)
                                    .text(RichText::new(bar_text).size(11.5).strong().color(Color32::WHITE)),
                            );

                            ui.label(
                                RichText::new(
                                    "Seus saves, cache de shaders e configurações permanecem intactos.",
                                )
                                .size(11.0)
                                .color(TEXT_DIM),
                            );
                        });
                    });
            });
    }
    /// Vodka-style clean Play screen: Quick Settings with auto-save + No-RT card + compact telemetry strip.
    fn render_play_tab(&mut self, ui: &mut egui::Ui) {
        theme::split_headline(ui, "Pronto pra ", "jogar");
        ui.add_space(2.0);
        ui.label(
            RichText::new(
                "larpandoLOQ (RTX 2050 4 GB) · Configurações rápidas salvam automaticamente e aplicam ao abrir o jogo.",
            )
            .size(12.0)
            .color(TEXT_SECONDARY),
        );

        ui.add_space(12.0);

        ui.horizontal(|ui| {
            ui.label(
                RichText::new("CONFIGURAÇÕES RÁPIDAS")
                    .size(11.0)
                    .strong()
                    .color(TEXT_DIM),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let all_btn = egui::Button::new(
                    RichText::new("Ajustes avançados →")
                        .size(12.0)
                        .strong()
                        .color(TEXT_SECONDARY),
                )
                .frame(false);
                if ui.add(all_btn).clicked() {
                    self.tab = Tab::Advanced;
                }
            });
        });

        ui.add_space(6.0);
        theme::hairline(ui);

        let mut changed = false;

        // Row 1: Console profile
        theme::setting_row(
            ui,
            "Perfil do Console",
            "Define qual Xbox o jogo simula. Series S pede bem menos VRAM e GPU.",
            |ui| {
                egui::Frame::new()
                    .fill(BG_INPUT)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(3))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            // Inside right-to-left row, draw Series X first so left-to-right reads `Series S | Series X`.
                            for (prof, label) in [
                                (ConsoleProfile::SeriesX, "Series X"),
                                (ConsoleProfile::SeriesS, "Series S"),
                            ] {
                                let sel = self.cfg.console == prof;
                                let btn = egui::Button::new(
                                    RichText::new(label)
                                        .size(12.0)
                                        .strong()
                                        .color(if sel { Color32::WHITE } else { TEXT_SECONDARY }),
                                )
                                .fill(if sel { LOQ_RED } else { Color32::TRANSPARENT })
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(6))
                                .min_size(Vec2::new(72.0, 26.0));
                                if ui.add(btn).clicked() && !sel {
                                    self.cfg.console = prof;
                                    changed = true;
                                }
                            }
                        });
                    });
            },
        );
        theme::hairline(ui);

        // Row 2: Resolution
        theme::setting_row(
            ui,
            "Resolução",
            "Tamanho de saída da janela (720p recomendado pra 4 GB VRAM).",
            |ui| {
                if combo_labeled(
                    ui,
                    "play_res",
                    &mut self.cfg.resolution,
                    &[
                        ("1280x720", "1280 × 720 (720p)"),
                        ("1664x936", "1664 × 936 (936p)"),
                        ("1920x1080", "1920 × 1080 (1080p)"),
                        ("2560x1440", "2560 × 1440 (1440p)"),
                        ("default", "Padrão do jogo"),
                    ],
                ) {
                    changed = true;
                }
            },
        );
        theme::hairline(ui);

        // Row 3: Upscaler + Mode
        theme::setting_row(
            ui,
            "Upscaler",
            "Renderiza em menor resolução e reconstrói com IA (DLSS / FSR).",
            |ui| {
                if combo_labeled(
                    ui,
                    "play_upscaler_mode",
                    &mut self.cfg.upscaler_mode,
                    &[
                        ("ultra performance", "Ultra Perf"),
                        ("performance", "Performance"),
                        ("balanced", "Balanced"),
                        ("quality", "Quality"),
                        ("native", "Nativo"),
                    ],
                ) {
                    changed = true;
                }
                ui.add_space(6.0);
                if theme::segmented_strings(
                    ui,
                    &mut self.cfg.upscaler,
                    &[("off", "Off"), ("dlss", "DLSS"), ("fsr", "FSR")],
                ) {
                    changed = true;
                }
            },
        );
        theme::hairline(ui);

        // Row 4: Frame Generation (multiplier + engine)
        theme::setting_row(
            ui,
            "Frame Generation",
            "MVFG usa apenas 8 MB de VRAM (ideal pra RTX 2050 4 GB).",
            |ui| {
                if theme::segmented_strings(
                    ui,
                    &mut self.cfg.frame_generator,
                    &[("mvfg", "MVFG"), ("fsr", "FSR"), ("dlss", "DLSS")],
                ) {
                    changed = true;
                }
                ui.add_space(6.0);
                if theme::segmented_strings(
                    ui,
                    &mut self.cfg.frame_generation,
                    &[("off", "Off"), ("2x", "2x"), ("3x", "3x"), ("4x", "4x")],
                ) {
                    changed = true;
                }
            },
        );
        theme::hairline(ui);

        // Row 5: FPS Cap
        theme::setting_row(
            ui,
            "Limite de FPS",
            "Taxa máxima de quadros base do jogo.",
            |ui| {
                if theme::segmented_u32(
                    ui,
                    &mut self.cfg.frame_rate,
                    &[(30, "30"), (40, "40"), (60, "60")],
                ) {
                    changed = true;
                }
            },
        );
        theme::hairline(ui);

        // Row 6: Stream Budget
        theme::setting_row(
            ui,
            "Stream Budget",
            "Pool de streaming na RAM (3200 MB = zero recusas em 4 GB sem travar celular/texturas).",
            |ui| {
                if theme::segmented_u32(
                    ui,
                    &mut self.cfg.stream_budget_mb,
                    &[(2200, "2200"), (2700, "2700"), (3200, "3200"), (0, "Auto")],
                ) {
                    changed = true;
                }
            },
        );

        ui.add_space(10.0);

        // Highlight Feature Card: No-RT 4 GB Stand-In Mode (same visual anchor as Vodka's MFG card!)
        let mut no_rt_on = !self.cfg.ray_tracing;
        egui::Frame::new()
            .fill(BG_CARD)
            .stroke(Stroke::new(
                1.0,
                if no_rt_on {
                    OK_GREEN.linear_multiply(0.45)
                } else {
                    BORDER_DIM
                },
            ))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    theme::status_dot(ui, if no_rt_on { OK_GREEN } else { LOQ_PURPLE });
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Modo Sem RT (Stand-In 4 GB)")
                                    .size(13.0)
                                    .strong()
                                    .color(Color32::WHITE),
                            );
                            ui.label(
                                RichText::new(if no_rt_on {
                                    "Ativo · zera BVH na VRAM (~1,2 GB livres)"
                                } else {
                                    "Ray Tracing ligado (LARP_RT=1)"
                                })
                                .size(11.5)
                                .color(TEXT_SECONDARY),
                            );
                        });
                        ui.label(
                            RichText::new(
                                "Mantém DLSS + NVIDIA Reflex + MVFG com iluminação stand-in leve (~1,1 ms) e cache separado.",
                            )
                            .size(11.5)
                            .color(TEXT_DIM),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::toggle_switch(ui, &mut no_rt_on).changed() {
                            self.cfg.ray_tracing = !no_rt_on;
                            changed = true;
                        }
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(if no_rt_on { "Sem RT" } else { "RT ON" })
                                .size(12.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                    });
                });
            });

        if changed {
            let _ = self.save_config();
        }

        // Compact 1-line Hardware & Runtime Telemetry Strip (just like Vodka!)
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(14.0, 6.0);

            if let Some(s) = self.snap.as_ref() {
                let short_gpu = s
                    .gpu_name
                    .replace("NVIDIA GeForce ", "")
                    .replace(" Laptop GPU", "");
                let vram_gb = s.gpu_vram_mb.map(|m| m as f32 / 1024.0).unwrap_or(0.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    theme::status_dot(ui, OK_GREEN);
                    ui.label(
                        RichText::new(format!("{short_gpu} · {vram_gb:.1} GiB"))
                            .size(11.5)
                            .color(TEXT_SECONDARY),
                    );
                });
            }

            let game_folder_name = Path::new(self.cfg.game_dir.trim())
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Pasta não definida");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                theme::status_dot(ui, if self.cfg.game_dir_valid() { OK_GREEN } else { ERR_RED });
                ui.label(RichText::new(game_folder_name).size(11.5).color(TEXT_SECONDARY));
            });

            let (rt_ok, rt_total) = self.runtime_ready_counts();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                theme::status_dot(ui, if rt_ok == rt_total { OK_GREEN } else { WARN_AMBER });
                ui.label(
                    RichText::new(format!("{rt_ok}/{rt_total} runtimes OK"))
                        .size(11.5)
                        .color(TEXT_SECONDARY),
                );
            });

            if let Some(p) = self.snap.as_ref().and_then(|s| s.last_play.as_ref()) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    theme::status_dot(ui, LOQ_CYAN);
                    ui.label(
                        RichText::new(format!(
                            "Último log: {:.1} FPS base · VRAM {} MB",
                            p.avg_fps, p.last_vram_mb
                        ))
                        .size(11.5)
                        .color(TEXT_SECONDARY),
                    );
                });
            }
        });
    }

    /// Clean 2×2 One-Click Hardware Presets (properly vertical inside every card!).
    fn render_profiles_tab(&mut self, ui: &mut egui::Ui) {
        theme::split_headline(ui, "Perfis em ", "1 clique");
        ui.add_space(2.0);
        ui.label(
            RichText::new(
                "Escolha o preset ideal pro seu notebook ou dos seus amigos — sincroniza options.ini, user.env e settings.ini na hora.",
            )
            .size(12.0)
            .color(TEXT_SECONDARY),
        );
        ui.add_space(16.0);

        let recommended = self.snap.as_ref().map(|s| HardwarePreset::recommend(s.gpu_vram_mb));
        let gap = 14.0;
        let col_w = ((ui.available_width() - gap) / 2.0).max(260.0);

        for pair in HardwarePreset::ALL.chunks(2) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for &preset in pair {
                    self.render_preset_card(ui, col_w, preset, recommended == Some(preset));
                }
            });
            ui.add_space(gap);
        }
    }

    fn render_preset_card(&mut self, ui: &mut egui::Ui, width: f32, preset: HardwarePreset, is_rec: bool) {
        let is_active = self.cfg.active_profile == preset.name();
        let (accent, accent_bg, tags): (Color32, Color32, &[&str]) = match preset {
            HardwarePreset::Loq4GbTurboNoRt => (
                LOQ_RED,
                LOQ_RED_BG,
                &["Sem RT", "720p DLSS Perf", "MVFG 2x", "3200 MB"],
            ),
            HardwarePreset::Loq4GbWithRt => (
                LOQ_PURPLE,
                LOQ_PURPLE_BG,
                &["RT ON", "720p DLSS Perf", "MVFG 2x", "2600 MB"],
            ),
            HardwarePreset::Laptop6Gb => (
                LOQ_CYAN,
                LOQ_CYAN_BG,
                &["RT ON", "1080p Balanced", "MVFG 2x", "3000 MB"],
            ),
            HardwarePreset::Desktop8GbPlus => (
                OK_GREEN,
                OK_GREEN_BG,
                &["RT ON", "1080p Quality", "Series X", "Auto"],
            ),
        };

        let stroke = if is_active {
            Stroke::new(1.5, accent)
        } else {
            Stroke::new(1.0, BORDER_SUBTLE)
        };
        let fill = if is_active { BG_CARD_HOVER } else { BG_CARD };

        egui::Frame::new()
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                ui.set_width((width - 34.0).max(200.0));
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(preset.name()).size(14.5).strong().color(Color32::WHITE));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if is_active {
                                theme::pill_badge(ui, "ATIVO", accent, accent_bg);
                            } else if is_rec {
                                theme::pill_badge(ui, "IDEAL P/ SEU PC", OK_GREEN, OK_GREEN_BG);
                            }
                        });
                    });

                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                        for tag in tags {
                            theme::pill_badge(ui, tag, TEXT_SECONDARY, BG_INPUT);
                        }
                    });

                    ui.add_space(10.0);
                    ui.label(RichText::new(preset.summary()).size(12.0).color(TEXT_SECONDARY));
                    ui.add_space(14.0);

                    let btn_label = if is_active {
                        "Reaplicar este perfil"
                    } else {
                        "Aplicar este perfil"
                    };
                    let btn = egui::Button::new(RichText::new(btn_label).size(12.5).strong().color(Color32::WHITE))
                        .fill(if is_active { Color32::from_rgb(38, 43, 56) } else { accent })
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(7))
                        .min_size(Vec2::new(142.0, 30.0));
                    if ui.add(btn).clicked() {
                        preset.apply(&mut self.cfg);
                        if self.save_config() {
                            self.set_banner(
                                OK_GREEN,
                                format!("Perfil '{}' aplicado e salvo!", preset.name()),
                            );
                        }
                    }
                });
            });
    }

    fn render_setup_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        theme::split_headline(ui, "Setup do ", "PC");
        ui.add_space(2.0);
        ui.label(
            RichText::new("Diagnóstico automático, pasta do jogo, DLLs de runtime e otimizações do Windows em 1 clique.")
                .size(12.0)
                .color(TEXT_SECONDARY),
        );
        ui.add_space(14.0);

        // 1. Live System Diagnostics
        theme::surface_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("DIAGNÓSTICO DO SISTEMA").size(11.0).strong().color(TEXT_DIM));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(!self.probing, egui::Button::new("Reavaliar"))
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
                        WARN_AMBER_BG,
                        "ONEDRIVE",
                        "Pasta dentro do OneDrive — mova para D:\\Larp para evitar travamentos no cache.",
                    );
                }
                if snap.nvidia_overlay_running {
                    any_warn = true;
                    diag_row(
                        ui,
                        WARN_AMBER,
                        WARN_AMBER_BG,
                        "VRAM",
                        "NVIDIA Overlay aberto (~415 MB de VRAM). Desative no NVIDIA App para liberar memória.",
                    );
                }
                if snap.power_plan_is_balanced() {
                    any_warn = true;
                    diag_row(
                        ui,
                        WARN_AMBER,
                        WARN_AMBER_BG,
                        "ENERGIA",
                        &format!(
                            "Plano atual: {}. No Lenovo LOQ na tomada, use Fn + Q (LED vermelho).",
                            snap.power_plan
                        ),
                    );
                }
                if snap.nv_profile_ok == Some(false) {
                    any_warn = true;
                    ui.horizontal(|ui| {
                        theme::pill_badge(ui, "NVIDIA", WARN_AMBER, WARN_AMBER_BG);
                        ui.label("Perfil Shader Heap 1024 MiB não aplicado.");
                        if ui.small_button("Aplicar (Admin)").clicked() {
                            self.run_nv_profile_async(ctx.clone());
                        }
                    });
                    ui.add_space(4.0);
                }
                let missing = snap.missing_runtime_parts();
                if !missing.is_empty() {
                    any_warn = true;
                    diag_row(
                        ui,
                        ERR_RED,
                        LOQ_RED_BG,
                        "FALTANDO",
                        &format!("Arquivos de runtime ausentes: {}", missing.join(", ")),
                    );
                }
                if !any_warn {
                    diag_row(
                        ui,
                        OK_GREEN,
                        OK_GREEN_BG,
                        "TUDO OK",
                        &format!(
                            "GPU {} · {:.0} GB RAM ({} threads) · {:.0} GB SSD livre · Energia: {} · Shader Heap OK.",
                            snap.gpu_name.replace("NVIDIA GeForce ", ""),
                            snap.ram_total_gb,
                            snap.cpu_threads,
                            snap.disk_free_gb,
                            snap.power_plan
                        ),
                    );
                }
            } else {
                ui.label(RichText::new("Inspecionando GPU, driver, energia e DLLs...").color(TEXT_SECONDARY));
            }
        });

        ui.add_space(12.0);

        // 2. Game folder
        theme::surface_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("PASTA DO JOGO").size(11.0).strong().color(TEXT_DIM));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.cfg.game_dir_valid() {
                        theme::pill_badge(ui, "VINCULADA", OK_GREEN, OK_GREEN_BG);
                    } else {
                        theme::pill_badge(ui, "PENDENTE", ERR_RED, LOQ_RED_BG);
                    }
                });
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let edit = egui::TextEdit::singleline(&mut self.cfg.game_dir)
                    .desired_width((ui.available_width() - 120.0).max(260.0))
                    .hint_text(r"Selecione a pasta com game_scarlett_master.exe");
                if ui.add(edit).lost_focus() {
                    let _ = self.save_config();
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

        // 3. Runtime DLL Importer
        theme::surface_card(ui, |ui| {
            let dlls_ok = self
                .snap
                .as_ref()
                .map(|s| s.has_d3d12_agility && s.has_dlss && s.has_fsr)
                .unwrap_or(false);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("BIBLIOTECAS DE RUNTIME (D3D12, DLSS, FSR)")
                        .size(11.0)
                        .strong()
                        .color(TEXT_DIM),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if dlls_ok {
                        theme::pill_badge(ui, "INSTALADAS", OK_GREEN, OK_GREEN_BG);
                    } else {
                        theme::pill_badge(ui, "IMPORTAR", WARN_AMBER, WARN_AMBER_BG);
                    }
                });
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Para instalar do zero em outro PC, importe D3D12, DLSS e FSR de uma pasta de Larp existente em 1 clique.",
                )
                .size(12.0)
                .color(TEXT_SECONDARY),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if theme::secondary_button(ui, "Importar DLLs de outra pasta...").clicked()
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

        // 4. Windows Tweaks & Folder Shortcuts
        theme::surface_card(ui, |ui| {
            ui.label(
                RichText::new("OTIMIZAÇÕES DO WINDOWS & ATALHOS")
                    .size(11.0)
                    .strong()
                    .color(TEXT_DIM),
            );
            ui.add_space(10.0);

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                if theme::secondary_button(ui, "NVIDIA Shader Heap 1024 MiB (Admin)")
                    .on_hover_text("Evita crash 0x887A0005 Device Lost em GPUs NVIDIA")
                    .clicked()
                {
                    self.run_nv_profile_async(ctx.clone());
                }
                if theme::secondary_button(ui, "Exclusão Defender p/ cache\\ (Admin)")
                    .on_hover_text("Evita o antivírus atrasar o carregamento dos blobs de shader")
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
                if theme::secondary_button(ui, "Memória Virtual (Pagefile)")
                    .on_hover_text("Recomendado em 16 GB RAM: 16384–32768 MB no SSD D:")
                    .clicked()
                {
                    runner::open_virtual_memory_settings();
                }
            });

            ui.add_space(10.0);
            theme::hairline(ui);
            ui.add_space(10.0);

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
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

    fn render_advanced_tab(&mut self, ui: &mut egui::Ui) {
        theme::split_headline(ui, "Ajustes ", "avançados");
        ui.add_space(2.0);
        ui.label(
            RichText::new("Controles finos de VRAM, texturas, tela e motor larpandoLOQ (salva automaticamente).")
                .size(12.0)
                .color(TEXT_SECONDARY),
        );
        ui.add_space(14.0);

        let mut changed = false;

        theme::surface_card(ui, |ui| {
            ui.label(RichText::new("IMAGEM & EXIBIÇÃO").size(11.0).strong().color(TEXT_DIM));
            ui.add_space(6.0);
            theme::hairline(ui);

            theme::setting_row(
                ui,
                "Detalhe de Texturas",
                "Reduz níveis de mip das texturas na VRAM (-2 níveis poupa ~75%).",
                |ui| {
                    if theme::segmented_strings(
                        ui,
                        &mut self.cfg.texture_detail,
                        &[
                            ("2 levels down", "-2 níveis"),
                            ("1 level down", "-1 nível"),
                            ("full", "Full"),
                            ("default", "Padrão"),
                        ],
                    ) {
                        changed = true;
                    }
                },
            );
            theme::hairline(ui);

            theme::setting_row(
                ui,
                "NVIDIA Reflex",
                "Reduz latência de entrada sincronizando o tick do jogo com a GPU.",
                |ui| {
                    if theme::segmented_strings(
                        ui,
                        &mut self.cfg.reflex,
                        &[("off", "Off"), ("on", "On"), ("boost", "Boost")],
                    ) {
                        changed = true;
                    }
                },
            );
            theme::hairline(ui);

            theme::setting_row(
                ui,
                "Modo de Tela & Nitidez",
                "Janela sem bordas recomendada para Alt+Tab suave e MVFG.",
                |ui| {
                    if combo_labeled(
                        ui,
                        "adv_sharp",
                        &mut self.cfg.upscaler_sharpening,
                        &[
                            ("off", "Nitidez Off"),
                            ("0.2", "Nitidez 0.2"),
                            ("0.4", "Nitidez 0.4"),
                            ("0.6", "Nitidez 0.6"),
                            ("default", "Nitidez Padrão"),
                        ],
                    ) {
                        changed = true;
                    }
                    ui.add_space(6.0);
                    if theme::segmented_strings(
                        ui,
                        &mut self.cfg.display_mode,
                        &[("borderless", "Borderless"), ("windowed", "Janela"), ("fullscreen", "Tela Cheia")],
                    ) {
                        changed = true;
                    }
                },
            );
            theme::hairline(ui);

            theme::setting_row(
                ui,
                "Pular tela de introdução (-skipToIIS)",
                "Abre direto no menu principal economizando tempo no boot.",
                |ui| {
                    if theme::toggle_switch(ui, &mut self.cfg.skip_intro).changed() {
                        changed = true;
                    }
                },
            );
        });

        ui.add_space(12.0);

        theme::surface_card(ui, |ui| {
            ui.label(
                RichText::new("MOTOR 4 GB VRAM & CPU")
                    .size(11.0)
                    .strong()
                    .color(LOQ_RED),
            );
            ui.add_space(6.0);
            theme::hairline(ui);

            theme::setting_row(
                ui,
                "Redução de Draw Calls (Preset 4 GB)",
                "Aplica object_dist=0.25, texture_dist=0.5, small_cull=2 e upgrades=20/frame.",
                |ui| {
                    if theme::toggle_switch(ui, &mut self.cfg.low_vram_draws).changed() {
                        changed = true;
                    }
                },
            );
            theme::hairline(ui);

            theme::setting_row(
                ui,
                "Cópias de shadow em RAM L0 (LARP_LOW_VRAM_COPIES_IN_RAM)",
                "Move ~700 MB de cópias de leitura da VRAM dedicada para a RAM do PC.",
                |ui| {
                    if theme::toggle_switch(ui, &mut self.cfg.copies_in_ram).changed() {
                        changed = true;
                    }
                },
            );
            theme::hairline(ui);

            theme::setting_row(
                ui,
                "Fast-path de float NVIDIA (LARP_HOST_FLOAT)",
                "Usa instruções nativas de float para GPUs NVIDIA nos shaders traduzidos.",
                |ui| {
                    if theme::toggle_switch(ui, &mut self.cfg.host_float).changed() {
                        changed = true;
                    }
                },
            );
            theme::hairline(ui);

            ui.add_space(10.0);
            egui::Grid::new("adv_sliders")
                .num_columns(2)
                .spacing(Vec2::new(24.0, 10.0))
                .show(ui, |ui| {
                    ui.label(RichText::new("Stream Budget fino (MB)").strong());
                    ui.horizontal(|ui| {
                        let mut auto = self.cfg.stream_budget_mb == 0;
                        if ui.checkbox(&mut auto, "Auto").changed() {
                            self.cfg.stream_budget_mb = if auto { 0 } else { 3200 };
                            changed = true;
                        }
                        if self.cfg.stream_budget_mb > 0
                            && ui
                                .add(egui::Slider::new(&mut self.cfg.stream_budget_mb, 1600..=4500).suffix(" MB"))
                                .changed()
                        {
                            changed = true;
                        }
                    });
                    ui.end_row();

                    ui.label(RichText::new("Limite de pipelines residentes").strong());
                    if ui
                        .add(egui::Slider::new(&mut self.cfg.drawn_pipeline_limit, 0..=4000))
                        .changed()
                    {
                        changed = true;
                    }
                    ui.end_row();

                    ui.label(RichText::new("Threads de compilação do cache").strong());
                    if ui
                        .add(egui::Slider::new(&mut self.cfg.preload_threads, 0..=16))
                        .changed()
                    {
                        changed = true;
                    }
                    ui.end_row();

                    ui.label(RichText::new("Cache de mips mantidos na VRAM").strong());
                    if ui
                        .add(egui::Slider::new(&mut self.cfg.kept_mips_mb, 0..=256).suffix(" MB"))
                        .changed()
                    {
                        changed = true;
                    }
                    ui.end_row();
                });
        });

        if changed {
            let _ = self.save_config();
        }
    }

    fn render_console_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        theme::split_headline(ui, "Console & ", "Updates");
        ui.add_space(2.0);
        ui.label(
            RichText::new("Logs do último boot e atualizador direto do GitHub (Ryannzadas/larpandoLOQ).")
                .size(12.0)
                .color(TEXT_SECONDARY),
        );
        ui.add_space(14.0);

        theme::surface_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("ATUALIZADOR AUTOMÁTICO (GITHUB RELEASES)")
                        .size(11.0)
                        .strong()
                        .color(TEXT_DIM),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::secondary_button(ui, "Abrir GitHub").clicked() {
                        runner::open_path_or_url(updater::RELEASES_URL);
                    }
                    ui.add_space(6.0);
                    if ui
                        .add_enabled(
                            !self.checking_release && !self.installing_update,
                            egui::Button::new(
                                RichText::new(if self.checking_release {
                                    "Verificando..."
                                } else {
                                    "Verificar agora"
                                })
                                .size(12.5)
                                .strong()
                                .color(Color32::WHITE),
                            )
                            .fill(LOQ_RED)
                            .corner_radius(CornerRadius::same(7))
                            .min_size(Vec2::new(0.0, 34.0)),
                        )
                        .clicked()
                    {
                        self.trigger_release_check(ctx.clone(), false);
                    }
                });
            });

            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "Atualiza bin\\larp.exe, shader-replace\\, BUILD.txt e o próprio launcher, reiniciando automaticamente e preservando saves, cache e configs.",
                )
                .size(12.0)
                .color(TEXT_SECONDARY),
            );

            ui.add_space(10.0);

            // Version comparison box: Installed vs GitHub Latest
            let avail = self.release_availability();
            egui::Frame::new()
                .fill(BG_INPUT)
                .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(
                                RichText::new("VERSÃO INSTALADA")
                                    .size(10.0)
                                    .strong()
                                    .color(TEXT_DIM),
                            );
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&self.installed_version.tag)
                                        .size(13.5)
                                        .strong()
                                        .color(Color32::WHITE),
                                );
                                if let Some(sha) = self.installed_version.short_commit() {
                                    ui.label(
                                        RichText::new(format!("· commit {sha}"))
                                            .monospace()
                                            .size(11.5)
                                            .color(TEXT_SECONDARY),
                                    );
                                }
                                ui.label(
                                    RichText::new(format!(
                                        "· Launcher v{}",
                                        updater::LAUNCHER_VERSION
                                    ))
                                    .size(11.0)
                                    .color(TEXT_DIM),
                                );
                            });
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            match avail {
                                Some(UpdateAvailability::Available) => {
                                    theme::pill_badge(ui, "NOVA VERSÃO", LOQ_CYAN, LOQ_CYAN_BG);
                                }
                                Some(UpdateAvailability::UpToDate) => {
                                    theme::pill_badge(ui, "ATUALIZADO", OK_GREEN, OK_GREEN_BG);
                                }
                                Some(UpdateAvailability::Ahead) => {
                                    theme::pill_badge(
                                        ui,
                                        "BUILD LOCAL MAIS NOVA",
                                        LOQ_PURPLE,
                                        LOQ_PURPLE_BG,
                                    );
                                }
                                None if self.checking_release => {
                                    theme::pill_badge(ui, "VERIFICANDO...", TEXT_SECONDARY, BG_CARD);
                                }
                                None => {
                                    theme::pill_badge(ui, "SEM CONEXÃO", WARN_AMBER, WARN_AMBER_BG);
                                }
                            }
                        });
                    });
                });

            if let Some(err) = &self.last_release_err {
                ui.add_space(6.0);
                ui.label(RichText::new(err).size(11.5).color(WARN_AMBER));
            }

            if let Some(rel) = self.release.clone() {
                ui.add_space(10.0);
                theme::hairline(ui);
                ui.add_space(8.0);

                let is_newer = avail == Some(UpdateAvailability::Available);
                let (tag_fg, tag_bg) = if is_newer {
                    (LOQ_CYAN, LOQ_CYAN_BG)
                } else {
                    (OK_GREEN, OK_GREEN_BG)
                };

                // Row 1: Release tag + full title (never collides with buttons)
                ui.horizontal_wrapped(|ui| {
                    theme::pill_badge(ui, &rel.tag_name, tag_fg, tag_bg);
                    ui.label(
                        RichText::new(&rel.name)
                            .size(13.0)
                            .strong()
                            .color(Color32::WHITE),
                    );
                });

                ui.add_space(6.0);

                // Row 2: Package metadata on the left, Install/Reinstall CTA on the right
                ui.horizontal(|ui| {
                    let mut meta_parts: Vec<String> = Vec::new();
                    if let Some(date) = rel
                        .published_at
                        .as_deref()
                        .and_then(updater::format_release_date)
                    {
                        meta_parts.push(date);
                    }
                    if let Some(pkg_name) = rel.zip_name.as_deref() {
                        if let Some(sz) = rel.zip_size {
                            meta_parts.push(format!("{pkg_name} ({})", updater::format_mb(sz)));
                        } else {
                            meta_parts.push(pkg_name.to_string());
                        }
                    }
                    if !meta_parts.is_empty() {
                        ui.label(
                            RichText::new(meta_parts.join(" · "))
                                .size(11.5)
                                .color(TEXT_DIM),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if rel.zip_url.is_some() {
                            let (label, fill) = if is_newer {
                                (
                                    format!("Atualizar para {} e Reiniciar", rel.tag_name),
                                    OK_GREEN,
                                )
                            } else {
                                (
                                    format!("Reinstalar {} e Reiniciar", rel.tag_name),
                                    Color32::from_rgb(38, 43, 56),
                                )
                            };
                            let btn = egui::Button::new(
                                RichText::new(label)
                                    .size(12.0)
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(fill)
                            .stroke(if is_newer {
                                Stroke::NONE
                            } else {
                                Stroke::new(1.0, BORDER_DIM)
                            })
                            .corner_radius(CornerRadius::same(7))
                            .min_size(Vec2::new(0.0, 30.0));
                            if ui
                                .add_enabled(
                                    !self.installing_update && self.running_child.is_none(),
                                    btn,
                                )
                                .on_disabled_hover_text("Feche o jogo antes de instalar")
                                .clicked()
                            {
                                self.trigger_update_install(rel.clone(), ctx.clone());
                            }
                        } else if ui.button("Abrir página").clicked() {
                            runner::open_path_or_url(&rel.html_url);
                        }
                    });
                });

                let notes = updater::summarize_release_notes(&rel.body, 8);
                if !notes.is_empty() {
                    ui.add_space(8.0);
                    egui::Frame::new()
                        .fill(BG_INPUT)
                        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.label(
                                    RichText::new("O QUE MUDOU NESTA VERSÃO")
                                        .size(10.0)
                                        .strong()
                                        .color(TEXT_DIM),
                                );
                                for line in notes {
                                    ui.label(
                                        RichText::new(line)
                                            .size(11.5)
                                            .color(TEXT_SECONDARY),
                                    );
                                }
                            });
                        });
                }
            }
        });

        ui.add_space(12.0);

        theme::surface_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("PLAY.LOG (ÚLTIMAS 60 LINHAS)")
                        .size(11.0)
                        .strong()
                        .color(TEXT_DIM),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(!self.probing, egui::Button::new("Atualizar"))
                        .clicked()
                    {
                        self.trigger_probe(ctx.clone());
                    }
                    if ui.button("Abrir arquivo").clicked() {
                        let p = self.root.join("logs").join("play.log");
                        runner::open_path_or_url(&p.to_string_lossy());
                    }
                });
            });
            ui.add_space(8.0);
            egui::Frame::new()
                .fill(BG_INPUT)
                .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::both()
                        .max_height(310.0)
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

fn combo_labeled(ui: &mut egui::Ui, id: &str, value: &mut String, options: &[(&str, &str)]) -> bool {
    let mut changed = false;
    let current_label = options
        .iter()
        .find(|(k, _)| value.eq_ignore_ascii_case(k))
        .map(|(_, l)| *l)
        .unwrap_or(value.as_str());

    egui::ComboBox::from_id_salt(id)
        .selected_text(RichText::new(current_label).size(12.0).strong())
        .show_ui(ui, |ui| {
            for &(val, label) in options {
                let sel = value.eq_ignore_ascii_case(val);
                if ui.selectable_label(sel, label).clicked() && !sel {
                    *value = val.to_string();
                    changed = true;
                }
            }
        });
    changed
}
