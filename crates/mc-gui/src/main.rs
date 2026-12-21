//! Native GPU-accelerated Minecraft Mod Menu & World Editor desktop GUI.
//! Built with `eframe`/`egui` (`glow` backend) and dark obsidian theme.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod theme;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;

use eframe::egui::{self, Color32, ScrollArea, Vec2};
use mc_core::{
    find_item_preset, scan_all_worlds, search_items, BackupEntry, WorldSave, ATTRIBUTES,
    GAME_RULES, ITEMS_CATALOG, ITEM_PRESETS, POTIONS,
};

const ICON_PNG: &[u8] = include_bytes!("../../../assets/icon.png");

const POPULAR_ENCHANTS: &[(&str, &str)] = &[
    ("Sharpness", "minecraft:sharpness"),
    ("Efficiency", "minecraft:efficiency"),
    ("Fortune", "minecraft:fortune"),
    ("Looting", "minecraft:looting"),
    ("Protection", "minecraft:protection"),
    ("Unbreaking", "minecraft:unbreaking"),
    ("Mending", "minecraft:mending"),
    ("Power", "minecraft:power"),
    ("Density", "minecraft:density"),
    ("Breach", "minecraft:breach"),
    ("Feather Falling", "minecraft:feather_falling"),
    ("Fire Aspect", "minecraft:fire_aspect"),
];

const DIMENSIONS: &[&str] = &[
    "minecraft:overworld",
    "minecraft:the_nether",
    "minecraft:the_end",
];

const GAMEMODES: &[&str] = &["Survival", "Creative", "Adventure", "Spectator"];
const DIFFICULTIES: &[&str] = &["peaceful", "easy", "normal", "hard"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Player,
    Attributes,
    Items,
    Potions,
    World,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ContainerKind {
    Inventory,
    EnderChest,
}

enum BgMessage {
    ScanDone(Vec<WorldSave>),
    SaveDone(String),
    ExportDone(String),
    Error(String),
}

struct ModMenuApp {
    tx: Sender<BgMessage>,
    rx: Receiver<BgMessage>,

    worlds: Vec<WorldSave>,
    selected_idx: Option<usize>,
    active_tab: Tab,
    dirty: bool,
    busy: bool,

    status: String,
    status_error: bool,

    // Player tab inputs
    custom_xp: String,
    tp_x: String,
    tp_y: String,
    tp_z: String,
    tp_dim: String,
    wp_name: String,

    // Item Forge tab state
    container: ContainerKind,
    item_search: String,
    selected_item_id: String,
    forge_slot: String,
    forge_count: String,
    forge_unbreakable: bool,
    forge_name: String,
    forge_lore: String,
    forge_enchants: BTreeMap<&'static str, bool>,
    confirm_clear_items: bool,

    // Backups modal state
    show_backups: bool,
    backups_cache: Vec<BackupEntry>,
    confirm_restore: Option<PathBuf>,
}

impl ModMenuApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply_theme(&cc.egui_ctx);
        #[cfg(windows)]
        theme::apply_windows_dark_titlebar(cc);

        let (tx, rx) = channel();
        let mut forge_enchants = BTreeMap::new();
        for &(_, eid) in POPULAR_ENCHANTS {
            forge_enchants.insert(eid, false);
        }

        let mut app = Self {
            tx,
            rx,
            worlds: Vec::new(),
            selected_idx: None,
            active_tab: Tab::Player,
            dirty: false,
            busy: false,
            status: "Initializing...".to_string(),
            status_error: false,
            custom_xp: "500".to_string(),
            tp_x: "0".to_string(),
            tp_y: "80".to_string(),
            tp_z: "0".to_string(),
            tp_dim: DIMENSIONS[0].to_string(),
            wp_name: String::new(),
            container: ContainerKind::Inventory,
            item_search: String::new(),
            selected_item_id: ITEMS_CATALOG[0].id.to_string(),
            forge_slot: "0".to_string(),
            forge_count: "1".to_string(),
            forge_unbreakable: true,
            forge_name: String::new(),
            forge_lore: String::new(),
            forge_enchants,
            confirm_clear_items: false,
            show_backups: false,
            backups_cache: Vec::new(),
            confirm_restore: None,
        };
        app.start_scan(&cc.egui_ctx);
        app
    }

    fn set_status(&mut self, msg: impl Into<String>, is_error: bool) {
        self.status = msg.into();
        self.status_error = is_error;
    }

    fn active_world(&self) -> Option<&WorldSave> {
        self.selected_idx.and_then(|i| self.worlds.get(i))
    }

    fn active_world_mut(&mut self) -> Option<&mut WorldSave> {
        self.selected_idx.and_then(|i| self.worlds.get_mut(i))
    }

    fn start_scan(&mut self, ctx: &egui::Context) {
        self.busy = true;
        self.set_status("Scanning launchers for Minecraft worlds...", false);
        let tx = self.tx.clone();
        let repaint_ctx = ctx.clone();
        thread::spawn(move || {
            let worlds = scan_all_worlds();
            let _ = tx.send(BgMessage::ScanDone(worlds));
            repaint_ctx.request_repaint();
        });
    }

    fn open_custom_folder(&mut self) {
        let Some(folder) = rfd::FileDialog::new()
            .set_title("Select Minecraft World Folder (containing level.dat)")
            .pick_folder()
        else {
            return;
        };
        let mut ws = WorldSave::new(&folder, "Custom");
        match ws.load() {
            Ok(()) => {
                let name = ws.world_name.clone();
                if let Some(pos) = self.worlds.iter().position(|w| w.world_dir == ws.world_dir) {
                    self.worlds[pos] = ws;
                    self.selected_idx = Some(pos);
                } else {
                    self.worlds.insert(0, ws);
                    self.selected_idx = Some(0);
                }
                self.dirty = false;
                self.sync_tp_inputs_from_world();
                self.set_status(format!("Loaded custom world: {name}"), false);
            }
            Err(e) => {
                self.set_status(format!("Failed to open world: {e}"), true);
            }
        }
    }

    fn start_save(&mut self, ctx: &egui::Context) {
        let Some(world) = self.active_world().cloned() else {
            self.set_status("Select a world save first.", true);
            return;
        };
        self.busy = true;
        self.set_status(
            format!("Saving '{}' (creating safety backup)...", world.world_name),
            false,
        );
        let tx = self.tx.clone();
        let repaint_ctx = ctx.clone();
        thread::spawn(move || {
            let res = world.save_all();
            match res {
                Ok(()) => {
                    let _ = tx.send(BgMessage::SaveDone(world.world_name));
                }
                Err(e) => {
                    let _ = tx.send(BgMessage::Error(format!("Save failed: {e}")));
                }
            }
            repaint_ctx.request_repaint();
        });
    }

    fn start_export_zip(&mut self, ctx: &egui::Context) {
        let Some(world) = self.active_world().cloned() else {
            return;
        };
        let default_name = format!(
            "{}.zip",
            world
                .world_name
                .chars()
                .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
                .collect::<String>()
                .trim()
        );
        let chosen = rfd::FileDialog::new()
            .set_title("Export World to ZIP")
            .set_file_name(default_name)
            .add_filter("ZIP Archive", &["zip"])
            .save_file();
        let Some(out_path) = chosen else {
            return;
        };
        self.busy = true;
        self.set_status("Exporting world to ZIP archive...", false);
        let tx = self.tx.clone();
        let repaint_ctx = ctx.clone();
        thread::spawn(move || {
            match world.export_world_zip(Some(&out_path)) {
                Ok(p) => {
                    let _ = tx.send(BgMessage::ExportDone(p.display().to_string()));
                }
                Err(e) => {
                    let _ = tx.send(BgMessage::Error(format!("Export failed: {e}")));
                }
            }
            repaint_ctx.request_repaint();
        });
    }

    fn sync_tp_inputs_from_world(&mut self) {
        if let Some(w) = self.active_world() {
            let (x, y, z) = w.get_player_pos();
            let dim = w.get_player_dimension();
            self.tp_x = format!("{x:.1}");
            self.tp_y = format!("{y:.1}");
            self.tp_z = format!("{z:.1}");
            self.tp_dim = dim;
        }
    }

    fn poll_bg_messages(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            self.busy = false;
            match msg {
                BgMessage::ScanDone(worlds) => {
                    let count = worlds.len();
                    self.worlds = worlds;
                    if count > 0 {
                        self.selected_idx = Some(0);
                        self.dirty = false;
                        let name = self.worlds[0].world_name.clone();
                        self.sync_tp_inputs_from_world();
                        self.set_status(format!("Discovered {count} saves. Loaded: {name}"), false);
                    } else {
                        self.selected_idx = None;
                        self.set_status(
                            "No Minecraft saves found in default directories. Use 'Open Folder' to browse.",
                            false,
                        );
                    }
                }
                BgMessage::SaveDone(name) => {
                    self.dirty = false;
                    self.set_status(
                        format!("Saved '{name}' successfully. Safety backup archived in .mc_mod_backups."),
                        false,
                    );
                }
                BgMessage::ExportDone(path) => {
                    self.set_status(format!("Exported world ZIP to {path}"), false);
                }
                BgMessage::Error(err) => {
                    self.set_status(err, true);
                }
            }
        }
    }

    fn draw_top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_bar")
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_MAIN)
                    .inner_margin(egui::Margin::symmetric(14, 10)),
            )
            .show(ctx, |ui| {
                theme::card_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("MINECRAFT MOD MENU")
                                .size(16.0)
                                .strong()
                                .color(theme::TEXT_PRIMARY),
                        );
                        theme::pill_badge(
                            ui,
                            "26.x & 1.21",
                            theme::ACCENT_AMETHYST,
                            Color32::WHITE,
                        );
                        theme::pill_badge(ui, "RUST", theme::INPUT_BG, theme::ACCENT_CYAN);

                        ui.add_space(10.0);
                        ui.label(egui::RichText::new("Save:").color(theme::TEXT_SECONDARY));

                        let current_label = self
                            .active_world()
                            .map(|w| w.display_label.clone())
                            .unwrap_or_else(|| {
                                if self.busy {
                                    "Scanning saves...".to_string()
                                } else {
                                    "No saves found".to_string()
                                }
                            });

                        let mut new_selection: Option<usize> = None;
                        egui::ComboBox::from_id_salt("world_selector")
                            .width(260.0)
                            .selected_text(current_label)
                            .show_ui(ui, |ui| {
                                for (i, w) in self.worlds.iter().enumerate() {
                                    let selected = self.selected_idx == Some(i);
                                    if ui.selectable_label(selected, &w.display_label).clicked() {
                                        new_selection = Some(i);
                                    }
                                }
                            });
                        if let Some(i) = new_selection {
                            self.selected_idx = Some(i);
                            self.dirty = false;
                            let name = self.worlds[i].world_name.clone();
                            self.sync_tp_inputs_from_world();
                            self.set_status(format!("Loaded world: {name}"), false);
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let save_label = if self.dirty {
                                "Save to World *"
                            } else {
                                "Save to World"
                            };
                            let save_color = if self.dirty {
                                theme::ACCENT_GOLD
                            } else {
                                theme::ACCENT_EMERALD
                            };
                            let save_text = if self.dirty {
                                theme::TEXT_DARK
                            } else {
                                Color32::WHITE
                            };
                            if ui
                                .add_enabled(
                                    !self.busy && self.selected_idx.is_some(),
                                    theme::accent_button(save_label, save_color, save_text),
                                )
                                .clicked()
                            {
                                self.start_save(ctx);
                            }

                            if ui
                                .add_enabled(
                                    self.selected_idx.is_some(),
                                    egui::Button::new("Backups"),
                                )
                                .clicked()
                            {
                                if let Some(w) = self.active_world() {
                                    self.backups_cache = w.list_backups();
                                }
                                self.confirm_restore = None;
                                self.show_backups = true;
                            }

                            if ui.button("Open Folder").clicked() {
                                self.open_custom_folder();
                            }

                            if ui
                                .add_enabled(!self.busy, egui::Button::new("Rescan"))
                                .clicked()
                            {
                                self.start_scan(ctx);
                            }
                        });
                    });
                });
            });
    }

    fn draw_status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_MAIN)
                    .inner_margin(egui::Margin::symmetric(16, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let color = if self.status_error {
                        theme::ACCENT_RED
                    } else {
                        theme::TEXT_SECONDARY
                    };
                    ui.label(egui::RichText::new(&self.status).size(11.5).color(color));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "Auto-Backups: Active  |  v{}",
                                env!("CARGO_PKG_VERSION")
                            ))
                            .size(11.5)
                            .color(theme::ACCENT_EMERALD),
                        );
                    });
                });
            });
    }

    fn draw_tab_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let tabs = [
                (Tab::Player, "Player Hacks & Vitals"),
                (Tab::Attributes, "Attribute Matrix"),
                (Tab::Items, "God-Item Forge"),
                (Tab::Potions, "Infinite Buffs"),
                (Tab::World, "World & Rules"),
            ];
            for (tab, label) in tabs {
                let active = self.active_tab == tab;
                let fill = if active {
                    theme::ACCENT_EMERALD
                } else {
                    theme::INPUT_BG
                };
                let fg = if active {
                    Color32::WHITE
                } else {
                    theme::TEXT_SECONDARY
                };
                if ui.add(theme::accent_button(label, fill, fg)).clicked() {
                    self.active_tab = tab;
                }
            }
        });
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(6.0);
    }

    fn draw_tab_player(&mut self, ui: &mut egui::Ui) {
        if self.active_world().is_none() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    egui::RichText::new("Select or open a Minecraft world to edit player hacks.")
                        .color(theme::TEXT_MUTED),
                );
            });
            return;
        }

        ScrollArea::vertical()
            .id_salt("player_scroll")
            .show(ui, |ui| {
                // Core Hacks Card
                theme::inner_card_frame().show(ui, |ui| {
                    ui.label(
                        egui::RichText::new("CORE HACKS & ABILITIES")
                            .size(13.0)
                            .strong()
                            .color(theme::TEXT_PRIMARY),
                    );
                    ui.add_space(6.0);

                    let (mut god, mut mayfly, mut flying, mut instabuild) = {
                        let w = self.active_world().unwrap();
                        (
                            w.get_god_mode(),
                            w.get_mayfly(),
                            w.get_flying(),
                            w.get_instabuild(),
                        )
                    };

                    egui::Grid::new("core_hacks_grid")
                        .num_columns(2)
                        .spacing([40.0, 10.0])
                        .show(ui, |ui| {
                            if theme::toggle_switch(
                                ui,
                                &mut god,
                                "God Mode (Invulnerable)",
                                theme::ACCENT_EMERALD,
                            ) {
                                if let Some(w) = self.active_world_mut() {
                                    w.set_god_mode(god);
                                }
                                self.dirty = true;
                            }
                            if theme::toggle_switch(
                                ui,
                                &mut mayfly,
                                "Survival Creative Flight (mayfly)",
                                theme::ACCENT_EMERALD,
                            ) {
                                if let Some(w) = self.active_world_mut() {
                                    w.set_mayfly(mayfly);
                                }
                                self.dirty = true;
                            }
                            ui.end_row();
                            if theme::toggle_switch(
                                ui,
                                &mut flying,
                                "Currently Flying in Air",
                                theme::ACCENT_CYAN,
                            ) {
                                if let Some(w) = self.active_world_mut() {
                                    w.set_flying(flying);
                                }
                                self.dirty = true;
                            }
                            if theme::toggle_switch(
                                ui,
                                &mut instabuild,
                                "Instant Mine & Build (instabuild)",
                                theme::ACCENT_CYAN,
                            ) {
                                if let Some(w) = self.active_world_mut() {
                                    w.set_instabuild(instabuild);
                                }
                                self.dirty = true;
                            }
                            ui.end_row();
                        });
                });

                ui.add_space(8.0);

                // Vitals & XP Card
                theme::inner_card_frame().show(ui, |ui| {
                    let vitals = self.active_world().unwrap().get_vitals();
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("VITALS, HEARTS & XP LEVEL")
                                .size(13.0)
                                .strong()
                                .color(theme::TEXT_PRIMARY),
                        );
                        ui.add_space(12.0);
                        ui.label(
                            egui::RichText::new(format!(
                                "HP: {:.1}  |  Food: {}  |  Absorb: {:.1}  |  XP Lvl: {}",
                                vitals.health, vitals.food, vitals.absorption, vitals.xp_level
                            ))
                            .size(12.0)
                            .color(theme::ACCENT_CYAN),
                        );
                    });
                    ui.add_space(6.0);

                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add(theme::accent_button(
                                "Max Health & Full Hunger",
                                theme::ACCENT_EMERALD,
                                Color32::WHITE,
                            ))
                            .clicked()
                        {
                            let max_h = self
                                .active_world()
                                .unwrap()
                                .get_attribute("minecraft:max_health")
                                .max(20.0) as f32;
                            if let Some(w) = self.active_world_mut() {
                                w.refill_vitals(max_h, 20, 20.0, 0.0);
                            }
                            self.dirty = true;
                            self.set_status(
                                format!("Refilled health to {max_h:.1} and full hunger."),
                                false,
                            );
                        }
                        if ui
                            .add(theme::accent_button(
                                "+40 Golden Hearts (Absorption)",
                                theme::ACCENT_GOLD,
                                theme::TEXT_DARK,
                            ))
                            .clicked()
                        {
                            let curr_h = vitals.health.max(20.0);
                            if let Some(w) = self.active_world_mut() {
                                w.refill_vitals(curr_h, 20, 20.0, 40.0);
                            }
                            self.dirty = true;
                            self.set_status("Added +40 Absorption golden hearts.", false);
                        }
                        if ui
                            .add(theme::accent_button(
                                "Revive if Dead (Reset Timers)",
                                theme::ACCENT_AMETHYST,
                                Color32::WHITE,
                            ))
                            .clicked()
                        {
                            let max_h = self
                                .active_world()
                                .unwrap()
                                .get_attribute("minecraft:max_health")
                                .max(20.0) as f32;
                            if let Some(w) = self.active_world_mut() {
                                w.refill_vitals(max_h, 20, 20.0, 0.0);
                                w.set_god_mode(true);
                            }
                            self.dirty = true;
                            self.set_status(
                                "Revived player with full health and enabled God Mode.",
                                false,
                            );
                        }
                    });

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Inject XP Level:").strong());
                        for lvl in [30, 100, 1000, 10000] {
                            if ui.button(format!("Lvl {lvl}")).clicked() {
                                if let Some(w) = self.active_world_mut() {
                                    w.set_xp_level(lvl);
                                }
                                self.dirty = true;
                                self.set_status(format!("Player XP level set to {lvl}."), false);
                            }
                        }
                        ui.add(egui::TextEdit::singleline(&mut self.custom_xp).desired_width(70.0));
                        if ui.button("Set").clicked() {
                            match self.custom_xp.trim().parse::<i32>() {
                                Ok(lvl) => {
                                    if let Some(w) = self.active_world_mut() {
                                        w.set_xp_level(lvl);
                                    }
                                    self.dirty = true;
                                    self.set_status(
                                        format!("Player XP level set to {lvl}."),
                                        false,
                                    );
                                }
                                Err(_) => {
                                    self.set_status("Enter a valid integer for XP level.", true)
                                }
                            }
                        }
                    });
                });

                ui.add_space(8.0);

                // Teleport & Death Recovery Card
                theme::inner_card_frame().show(ui, |ui| {
                    ui.label(
                        egui::RichText::new("TELEPORT & DEATH RECOVERY")
                            .size(13.0)
                            .strong()
                            .color(theme::TEXT_PRIMARY),
                    );
                    let ldl = self.active_world().unwrap().get_last_death_location();
                    if let Some(ref d) = ldl {
                        ui.label(
                            egui::RichText::new(format!(
                                "Last Death: X: {}, Y: {}, Z: {} in {}",
                                d.x, d.y, d.z, d.dimension
                            ))
                            .color(theme::ACCENT_CYAN),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new("Last Death: None recorded")
                                .color(theme::TEXT_SECONDARY),
                        );
                    }

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(theme::accent_button(
                                "Teleport to Last Death Coordinates",
                                theme::ACCENT_CYAN,
                                theme::TEXT_DARK,
                            ))
                            .clicked()
                        {
                            let ok = self
                                .active_world_mut()
                                .map(WorldSave::teleport_to_last_death)
                                .unwrap_or(false);
                            if ok {
                                self.dirty = true;
                                self.sync_tp_inputs_from_world();
                                self.set_status(
                                    "Teleported to last death coordinates (fall distance reset).",
                                    false,
                                );
                            } else {
                                self.set_status(
                                    "No LastDeathLocation recorded on this player.",
                                    true,
                                );
                            }
                        }
                        if ui.button("Teleport to World Spawn (+2 Blocks)").clicked() {
                            if let Some(w) = self.active_world_mut() {
                                w.teleport_to_spawn();
                            }
                            self.dirty = true;
                            self.sync_tp_inputs_from_world();
                            self.set_status("Teleported player to world spawn.", false);
                        }
                    });

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label("X:");
                        ui.add(egui::TextEdit::singleline(&mut self.tp_x).desired_width(70.0));
                        ui.label("Y:");
                        ui.add(egui::TextEdit::singleline(&mut self.tp_y).desired_width(60.0));
                        ui.label("Z:");
                        ui.add(egui::TextEdit::singleline(&mut self.tp_z).desired_width(70.0));
                        ui.label("Dim:");
                        egui::ComboBox::from_id_salt("tp_dim_combo")
                            .width(160.0)
                            .selected_text(&self.tp_dim)
                            .show_ui(ui, |ui| {
                                for &d in DIMENSIONS {
                                    ui.selectable_value(&mut self.tp_dim, d.to_string(), d);
                                }
                            });
                        if ui
                            .add(theme::accent_button(
                                "Teleport Now",
                                theme::ACCENT_EMERALD,
                                Color32::WHITE,
                            ))
                            .clicked()
                        {
                            match (
                                self.tp_x.trim().parse::<f64>(),
                                self.tp_y.trim().parse::<f64>(),
                                self.tp_z.trim().parse::<f64>(),
                            ) {
                                (Ok(x), Ok(y), Ok(z)) => {
                                    let dim = self.tp_dim.clone();
                                    if let Some(w) = self.active_world_mut() {
                                        w.teleport_player(x, y, z, Some(&dim));
                                    }
                                    self.dirty = true;
                                    self.set_status(
                                        format!("Teleported to ({x}, {y}, {z}) in {dim}."),
                                        false,
                                    );
                                }
                                _ => self.set_status(
                                    "Enter valid numeric coordinates for X, Y, Z.",
                                    true,
                                ),
                            }
                        }
                    });
                });

                ui.add_space(8.0);

                // Waypoints Card
                theme::inner_card_frame().show(ui, |ui| {
                    ui.label(
                        egui::RichText::new("WAYPOINTS")
                            .size(13.0)
                            .strong()
                            .color(theme::TEXT_PRIMARY),
                    );
                    ui.horizontal(|ui| {
                        ui.label("Name:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.wp_name)
                                .desired_width(180.0)
                                .hint_text("e.g. Base, Fortress..."),
                        );
                        if ui
                            .add(theme::accent_button(
                                "Save Current Pos",
                                theme::ACCENT_AMETHYST,
                                Color32::WHITE,
                            ))
                            .clicked()
                        {
                            let name = self.wp_name.trim().to_string();
                            if name.is_empty() {
                                self.set_status("Enter a waypoint name first.", true);
                            } else if let Some(w) = self.active_world() {
                                let (x, y, z) = w.get_player_pos();
                                let dim = w.get_player_dimension();
                                match w.set_waypoint(&name, x, y, z, Some(&dim)) {
                                    Ok(_) => {
                                        self.wp_name.clear();
                                        self.set_status(format!("Saved waypoint '{name}'."), false);
                                    }
                                    Err(e) => self.set_status(format!("Waypoint error: {e}"), true),
                                }
                            }
                        }
                    });

                    let waypoints = self.active_world().unwrap().get_waypoints();
                    if waypoints.is_empty() {
                        ui.label(
                            egui::RichText::new("No saved waypoints for this world.")
                                .size(12.0)
                                .color(theme::TEXT_MUTED),
                        );
                    } else {
                        let mut tp_target = None;
                        let mut del_target = None;
                        for (name, wp) in &waypoints {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(name)
                                        .strong()
                                        .color(theme::ACCENT_EMERALD),
                                );
                                ui.label(
                                    egui::RichText::new(format!(
                                        "({:.1}, {:.1}, {:.1})  {}",
                                        wp.x, wp.y, wp.z, wp.dimension
                                    ))
                                    .size(11.5)
                                    .color(theme::TEXT_SECONDARY),
                                );
                                if ui.small_button("TP").clicked() {
                                    tp_target = Some(name.clone());
                                }
                                if ui.add(theme::danger_button("Del")).clicked() {
                                    del_target = Some(name.clone());
                                }
                            });
                        }
                        if let Some(name) = tp_target {
                            if let Some(w) = self.active_world_mut() {
                                if w.teleport_to_waypoint(&name) {
                                    self.dirty = true;
                                    self.sync_tp_inputs_from_world();
                                    self.set_status(
                                        format!("Teleported to waypoint '{name}'."),
                                        false,
                                    );
                                }
                            }
                        }
                        if let Some(name) = del_target {
                            if let Some(w) = self.active_world() {
                                let _ = w.delete_waypoint(&name);
                            }
                            self.set_status(format!("Deleted waypoint '{name}'."), false);
                        }
                    }
                });
            });
    }

    fn draw_tab_attributes(&mut self, ui: &mut egui::Ui) {
        if self.active_world().is_none() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    egui::RichText::new("Select or open a Minecraft world to edit attributes.")
                        .color(theme::TEXT_MUTED),
                );
            });
            return;
        }

        theme::inner_card_frame().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("Attribute Presets:").strong());
                if ui
                    .add(theme::accent_button(
                        "Super Soldier",
                        theme::ACCENT_EMERALD,
                        Color32::WHITE,
                    ))
                    .clicked()
                {
                    if let Some(w) = self.active_world_mut() {
                        w.set_attribute("minecraft:max_health", 200.0);
                        w.set_attribute("minecraft:movement_speed", 0.35);
                        w.set_attribute("minecraft:attack_damage", 500.0);
                        w.set_attribute("minecraft:attack_speed", 40.0);
                        w.set_attribute("minecraft:block_interaction_range", 16.0);
                        w.set_attribute("minecraft:entity_interaction_range", 12.0);
                        w.set_attribute("minecraft:block_break_speed", 25.0);
                        w.set_attribute("minecraft:safe_fall_distance", 1000.0);
                        w.set_attribute("minecraft:step_height", 1.5);
                        w.set_attribute("minecraft:scale", 1.0);
                    }
                    self.dirty = true;
                    self.set_status("Applied Super Soldier attribute matrix.", false);
                }
                if ui
                    .add(theme::accent_button(
                        "Giant Morph (3.5x)",
                        theme::ACCENT_AMETHYST,
                        Color32::WHITE,
                    ))
                    .clicked()
                {
                    if let Some(w) = self.active_world_mut() {
                        w.set_attribute("minecraft:scale", 3.5);
                        w.set_attribute("minecraft:max_health", 150.0);
                        w.set_attribute("minecraft:step_height", 3.0);
                        w.set_attribute("minecraft:block_interaction_range", 20.0);
                        w.set_attribute("minecraft:entity_interaction_range", 18.0);
                        w.set_attribute("minecraft:attack_damage", 150.0);
                    }
                    self.dirty = true;
                    self.set_status("Applied Giant Morph preset (3.5x scale).", false);
                }
                if ui
                    .add(theme::accent_button(
                        "Ant Morph (0.2x)",
                        theme::ACCENT_CYAN,
                        theme::TEXT_DARK,
                    ))
                    .clicked()
                {
                    if let Some(w) = self.active_world_mut() {
                        w.set_attribute("minecraft:scale", 0.20);
                        w.set_attribute("minecraft:movement_speed", 0.45);
                        w.set_attribute("minecraft:step_height", 1.0);
                    }
                    self.dirty = true;
                    self.set_status("Applied Ant Morph preset (0.2x scale).", false);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Reset to Vanilla Defaults").clicked() {
                        if let Some(w) = self.active_world_mut() {
                            w.reset_attributes();
                        }
                        self.dirty = true;
                        self.set_status("Reset all attributes to vanilla defaults.", false);
                    }
                });
            });
        });

        ui.add_space(6.0);

        ScrollArea::vertical()
            .id_salt("attrs_scroll")
            .show(ui, |ui| {
                for meta in ATTRIBUTES {
                    let mut val = self.active_world().unwrap().get_attribute(meta.id);
                    theme::inner_card_frame().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(meta.name).strong().size(13.0));
                            ui.label(
                                egui::RichText::new(format!("({})", meta.desc))
                                    .size(11.0)
                                    .color(theme::TEXT_MUTED),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(format!("{val:.2}"))
                                            .strong()
                                            .color(theme::ACCENT_EMERALD),
                                    );
                                },
                            );
                        });
                        ui.horizontal(|ui| {
                            let resp = ui.add_sized(
                                [ui.available_width() - 80.0, 20.0],
                                egui::Slider::new(&mut val, meta.min..=meta.max)
                                    .step_by(meta.step)
                                    .show_value(false),
                            );
                            if resp.changed() {
                                if let Some(w) = self.active_world_mut() {
                                    w.set_attribute(meta.id, val);
                                }
                                self.dirty = true;
                            }
                            if ui.small_button("Default").clicked() {
                                if let Some(w) = self.active_world_mut() {
                                    w.set_attribute(meta.id, meta.default);
                                }
                                self.dirty = true;
                            }
                        });
                    });
                    ui.add_space(4.0);
                }
            });
    }

    fn draw_tab_items(&mut self, ui: &mut egui::Ui) {
        if self.active_world().is_none() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    egui::RichText::new("Select or open a Minecraft world to forge items.")
                        .color(theme::TEXT_MUTED),
                );
            });
            return;
        }

        // Kits bar
        theme::inner_card_frame().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("One-Click Kits:").strong());
                if ui
                    .add(theme::accent_button(
                        "Full God Netherite Kit (Lvl 255)",
                        theme::ACCENT_EMERALD,
                        Color32::WHITE,
                    ))
                    .clicked()
                {
                    if let Some(w) = self.active_world_mut() {
                        w.inject_kit("god_netherite");
                    }
                    self.dirty = true;
                    self.set_status(
                        "Injected Full God Netherite Kit (Level 255 enchants).",
                        false,
                    );
                }
                if ui
                    .add(theme::accent_button(
                        "Builder Megakit",
                        theme::ACCENT_AMETHYST,
                        Color32::WHITE,
                    ))
                    .clicked()
                {
                    if let Some(w) = self.active_world_mut() {
                        w.inject_kit("builder");
                    }
                    self.dirty = true;
                    self.set_status("Injected Builder Megakit.", false);
                }
                if ui
                    .add(theme::accent_button(
                        "Repair All Items",
                        theme::ACCENT_CYAN,
                        theme::TEXT_DARK,
                    ))
                    .clicked()
                {
                    let count = self
                        .active_world_mut()
                        .map(WorldSave::repair_all_items)
                        .unwrap_or(0);
                    if count > 0 {
                        self.dirty = true;
                    }
                    self.set_status(format!("Repaired {count} damaged item(s)."), false);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.confirm_clear_items {
                        if ui.add(theme::danger_button("Confirm Clear")).clicked() {
                            let is_ender = self.container == ContainerKind::EnderChest;
                            if let Some(w) = self.active_world_mut() {
                                w.clear_inventory(is_ender);
                            }
                            self.dirty = true;
                            self.confirm_clear_items = false;
                            self.set_status("Cleared active container.", false);
                        }
                        if ui.button("Cancel").clicked() {
                            self.confirm_clear_items = false;
                        }
                    } else if ui.add(theme::danger_button("Clear Container")).clicked() {
                        self.confirm_clear_items = true;
                    }
                });
            });
        });

        ui.add_space(6.0);

        ui.columns(2, |cols| {
            // Left column: Forge form
            theme::inner_card_frame().show(&mut cols[0], |ui| {
                ui.label(
                    egui::RichText::new("GOD-ITEM FORGE & SPAWNER")
                        .size(13.0)
                        .strong(),
                );
                ScrollArea::vertical()
                    .id_salt("forge_scroll")
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new("Presets:").size(11.5).strong());
                            for preset in ITEM_PRESETS {
                                if ui.small_button(preset.short_label).clicked() {
                                    if let Some(p) = find_item_preset(preset.key) {
                                        self.selected_item_id = p.id.to_string();
                                        self.forge_count = p.count.to_string();
                                        self.forge_unbreakable = p.unbreakable;
                                        self.forge_name = p.custom_name.to_string();
                                        self.forge_lore = p.lore.replace('\n', " | ");
                                        for val in self.forge_enchants.values_mut() {
                                            *val = false;
                                        }
                                        for &(eid, _) in p.enchantments {
                                            if let Some(v) = self.forge_enchants.get_mut(eid) {
                                                *v = true;
                                            }
                                        }
                                        self.set_status(
                                            format!("Loaded preset: {}", p.name),
                                            false,
                                        );
                                    }
                                }
                            }
                        });

                        ui.add_space(4.0);
                        ui.label("Search & Select Item:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.item_search)
                                .desired_width(f32::INFINITY)
                                .hint_text("Filter items (sword, mace, apple)..."),
                        );

                        let matches = search_items(&self.item_search);
                        let display_sel = matches
                            .iter()
                            .find(|i| i.id == self.selected_item_id)
                            .or_else(|| matches.first())
                            .map(|i| format!("{} ({})", i.name, i.id))
                            .unwrap_or_else(|| "No items match".to_string());
                        if let Some(first) = matches.first() {
                            if !matches.iter().any(|i| i.id == self.selected_item_id) {
                                self.selected_item_id = first.id.to_string();
                            }
                        }

                        egui::ComboBox::from_id_salt("item_picker")
                            .width(ui.available_width())
                            .selected_text(display_sel)
                            .show_ui(ui, |ui| {
                                for it in matches {
                                    let lbl = format!("{} ({})", it.name, it.id);
                                    ui.selectable_value(
                                        &mut self.selected_item_id,
                                        it.id.to_string(),
                                        lbl,
                                    );
                                }
                            });

                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Slot:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.forge_slot)
                                    .desired_width(50.0),
                            );
                            ui.label("Count:");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.forge_count)
                                    .desired_width(50.0),
                            );
                            ui.checkbox(&mut self.forge_unbreakable, "Unbreakable");
                        });

                        ui.label("Custom Display Name:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.forge_name)
                                .desired_width(f32::INFINITY)
                                .hint_text("e.g. Void Slicer 32k"),
                        );

                        ui.label("Custom Lore (separate lines with '|'):");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.forge_lore)
                                .desired_width(f32::INFINITY)
                                .hint_text("Forged in cosmic fire | Absolute destruction"),
                        );

                        ui.add_space(4.0);
                        ui.label(egui::RichText::new("God Enchantments (Level 255):").strong());
                        egui::Grid::new("ench_grid")
                            .num_columns(2)
                            .spacing([12.0, 4.0])
                            .show(ui, |ui| {
                                for (idx, &(lbl, eid)) in POPULAR_ENCHANTS.iter().enumerate() {
                                    if let Some(flag) = self.forge_enchants.get_mut(eid) {
                                        ui.checkbox(flag, format!("{lbl} 255"));
                                    }
                                    if idx % 2 == 1 {
                                        ui.end_row();
                                    }
                                }
                            });

                        ui.add_space(8.0);
                        if ui
                            .add_sized(
                                [ui.available_width(), 32.0],
                                theme::accent_button(
                                    "Inject Forged Item into Target Slot",
                                    theme::ACCENT_EMERALD,
                                    Color32::WHITE,
                                ),
                            )
                            .clicked()
                        {
                            match (
                                self.forge_slot.trim().parse::<i8>(),
                                self.forge_count.trim().parse::<i32>(),
                            ) {
                                (Ok(slot), Ok(count)) => {
                                    let enchs: Vec<(&str, i32)> = self
                                        .forge_enchants
                                        .iter()
                                        .filter(|(_, &on)| on)
                                        .map(|(&eid, _)| (eid, 255))
                                        .collect();
                                    let item_id = self.selected_item_id.clone();
                                    let cname = self.forge_name.trim().to_string();
                                    let clore = self.forge_lore.trim().replace('|', "\n");
                                    let unbrk = self.forge_unbreakable;
                                    let is_ender = self.container == ContainerKind::EnderChest;
                                    if let Some(w) = self.active_world_mut() {
                                        w.set_item(
                                            slot,
                                            &item_id,
                                            count.max(1),
                                            if enchs.is_empty() { None } else { Some(&enchs) },
                                            unbrk,
                                            0,
                                            &cname,
                                            &clore,
                                            is_ender,
                                        );
                                    }
                                    self.dirty = true;
                                    let dest = if is_ender { "Ender Chest" } else { "Inventory" };
                                    self.set_status(
                                        format!("Forged {item_id} into {dest} Slot {slot}."),
                                        false,
                                    );
                                }
                                _ => self.set_status(
                                    "Slot (-128..127) and Count must be integers.",
                                    true,
                                ),
                            }
                        }
                    });
            });

            // Right column: Container viewer
            theme::inner_card_frame().show(&mut cols[1], |ui| {
                ui.label(egui::RichText::new("CONTAINER VIEWER").size(13.0).strong());
                ui.horizontal(|ui| {
                    let inv_active = self.container == ContainerKind::Inventory;
                    if ui
                        .add(theme::accent_button(
                            "Player Inventory",
                            if inv_active {
                                theme::ACCENT_EMERALD
                            } else {
                                theme::INPUT_BG
                            },
                            if inv_active {
                                Color32::WHITE
                            } else {
                                theme::TEXT_SECONDARY
                            },
                        ))
                        .clicked()
                    {
                        self.container = ContainerKind::Inventory;
                        self.confirm_clear_items = false;
                    }
                    let ec_active = self.container == ContainerKind::EnderChest;
                    if ui
                        .add(theme::accent_button(
                            "Ender Chest",
                            if ec_active {
                                theme::ACCENT_AMETHYST
                            } else {
                                theme::INPUT_BG
                            },
                            if ec_active {
                                Color32::WHITE
                            } else {
                                theme::TEXT_SECONDARY
                            },
                        ))
                        .clicked()
                    {
                        self.container = ContainerKind::EnderChest;
                        self.confirm_clear_items = false;
                    }
                });

                ui.add_space(6.0);
                let is_ender = self.container == ContainerKind::EnderChest;
                let items = self.active_world().unwrap().get_items(is_ender);
                let mut delete_slot = None;

                ScrollArea::vertical()
                    .id_salt("container_scroll")
                    .show(ui, |ui| {
                        if items.is_empty() {
                            ui.label(
                                egui::RichText::new(if is_ender {
                                    "Ender Chest is empty."
                                } else {
                                    "Inventory is empty."
                                })
                                .color(theme::TEXT_MUTED),
                            );
                        } else {
                            for it in &items {
                                egui::Frame::new()
                                    .fill(theme::INPUT_BG)
                                    .corner_radius(egui::CornerRadius::same(6))
                                    .inner_margin(egui::Margin::symmetric(8, 5))
                                    .show(ui, |ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(
                                                egui::RichText::new(format!("Slot {}:", it.slot))
                                                    .strong()
                                                    .color(theme::ACCENT_EMERALD),
                                            );
                                            let nice = it
                                                .id
                                                .trim_start_matches("minecraft:")
                                                .replace('_', " ");
                                            ui.label(egui::RichText::new(nice).strong());
                                            ui.label(
                                                egui::RichText::new(format!("x{}", it.count))
                                                    .color(theme::TEXT_SECONDARY),
                                            );
                                            if it.unbreakable {
                                                theme::pill_badge(
                                                    ui,
                                                    "Unbrk",
                                                    theme::BG_CARD,
                                                    theme::ACCENT_CYAN,
                                                );
                                            }
                                            if !it.enchantments.is_empty() {
                                                theme::pill_badge(
                                                    ui,
                                                    &format!("{} Ench", it.enchantments.len()),
                                                    theme::BG_CARD,
                                                    theme::ACCENT_AMETHYST,
                                                );
                                            }
                                            if !it.lore.is_empty() {
                                                theme::pill_badge(
                                                    ui,
                                                    &format!("{}L Lore", it.lore.len()),
                                                    theme::BG_CARD,
                                                    theme::ACCENT_GOLD,
                                                );
                                            }
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui.add(theme::danger_button("Del")).clicked()
                                                    {
                                                        delete_slot = Some(it.slot);
                                                    }
                                                },
                                            );
                                        });
                                    });
                                ui.add_space(3.0);
                            }
                        }
                    });

                if let Some(slot) = delete_slot {
                    if let Some(w) = self.active_world_mut() {
                        w.remove_item(slot, is_ender);
                    }
                    self.dirty = true;
                    self.set_status(format!("Removed item from Slot {slot}."), false);
                }
            });
        });
    }

    fn draw_tab_potions(&mut self, ui: &mut egui::Ui) {
        if self.active_world().is_none() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    egui::RichText::new("Select or open a Minecraft world to edit potion buffs.")
                        .color(theme::TEXT_MUTED),
                );
            });
            return;
        }

        theme::inner_card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("One-Click God Status:").strong());
                if ui
                    .add(theme::accent_button(
                        "Inject All God Buffs (Zero Particles)",
                        theme::ACCENT_EMERALD,
                        Color32::WHITE,
                    ))
                    .clicked()
                {
                    if let Some(w) = self.active_world_mut() {
                        w.inject_god_buffs();
                    }
                    self.dirty = true;
                    self.set_status(
                        "Injected 12 permanent god buffs with zero particles.",
                        false,
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(theme::danger_button("Clear All Effects")).clicked() {
                        if let Some(w) = self.active_world_mut() {
                            w.clear_effects();
                        }
                        self.dirty = true;
                        self.set_status("Cleared all active potion effects.", false);
                    }
                });
            });
        });

        ui.add_space(6.0);

        let active_effects = self.active_world().unwrap().get_effects();
        ScrollArea::vertical()
            .id_salt("potions_scroll")
            .show(ui, |ui| {
                for meta in POTIONS {
                    let is_active = active_effects.iter().any(|e| e.id == meta.id);
                    theme::inner_card_frame().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(meta.name).strong().size(13.0));
                                    if is_active {
                                        theme::pill_badge(
                                            ui,
                                            "ACTIVE",
                                            theme::ACCENT_EMERALD,
                                            Color32::WHITE,
                                        );
                                    }
                                });
                                ui.label(
                                    egui::RichText::new(meta.desc)
                                        .size(11.0)
                                        .color(theme::TEXT_MUTED),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button("Remove").clicked() {
                                        if let Some(w) = self.active_world_mut() {
                                            w.remove_effect(meta.id);
                                        }
                                        self.dirty = true;
                                        self.set_status(format!("Removed {}.", meta.name), false);
                                    }
                                    if ui
                                        .add(theme::accent_button(
                                            "Apply Infinite (Lvl 5)",
                                            theme::ACCENT_EMERALD,
                                            Color32::WHITE,
                                        ))
                                        .clicked()
                                    {
                                        if let Some(w) = self.active_world_mut() {
                                            w.add_effect(meta.id, 4, -1, false, false);
                                        }
                                        self.dirty = true;
                                        self.set_status(
                                            format!("Applied infinite {} (Lvl 5).", meta.name),
                                            false,
                                        );
                                    }
                                },
                            );
                        });
                    });
                    ui.add_space(4.0);
                }
            });
    }

    fn draw_tab_world(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        if self.active_world().is_none() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    egui::RichText::new("Select or open a Minecraft world to edit rules.")
                        .color(theme::TEXT_MUTED),
                );
            });
            return;
        }

        ScrollArea::vertical()
            .id_salt("world_scroll")
            .show(ui, |ui| {
                // Mode & Cheats
                theme::inner_card_frame().show(ui, |ui| {
                    ui.label(
                        egui::RichText::new("WORLD MODE & CHEATS CONTROLLER")
                            .size(13.0)
                            .strong(),
                    );
                    ui.add_space(4.0);

                    let (mut gm, mut diff, mut cheats, mut hardcore, weather) = {
                        let w = self.active_world().unwrap();
                        (
                            w.get_gamemode(),
                            w.get_difficulty(),
                            w.get_cheats_enabled(),
                            w.get_hardcore(),
                            w.get_weather(),
                        )
                    };

                    ui.horizontal(|ui| {
                        ui.label("Game Mode:");
                        let gm_lbl = GAMEMODES
                            .get(gm.clamp(0, 3) as usize)
                            .copied()
                            .unwrap_or("Survival");
                        let mut picked_gm = None;
                        egui::ComboBox::from_id_salt("gm_combo")
                            .selected_text(gm_lbl)
                            .show_ui(ui, |ui| {
                                for (i, &name) in GAMEMODES.iter().enumerate() {
                                    if ui.selectable_label(gm == i as i32, name).clicked() {
                                        picked_gm = Some(i as i32);
                                    }
                                }
                            });
                        if let Some(new_gm) = picked_gm {
                            gm = new_gm;
                            if let Some(w) = self.active_world_mut() {
                                w.set_gamemode(gm);
                            }
                            self.dirty = true;
                        }

                        ui.add_space(16.0);
                        ui.label("Difficulty:");
                        let mut picked_diff = None;
                        egui::ComboBox::from_id_salt("diff_combo")
                            .selected_text(&diff)
                            .show_ui(ui, |ui| {
                                for &d in DIFFICULTIES {
                                    if ui.selectable_label(diff == d, d).clicked() {
                                        picked_diff = Some(d.to_string());
                                    }
                                }
                            });
                        if let Some(new_diff) = picked_diff {
                            diff = new_diff;
                            if let Some(w) = self.active_world_mut() {
                                w.set_difficulty(&diff);
                            }
                            self.dirty = true;
                        }
                    });

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if theme::toggle_switch(
                            ui,
                            &mut cheats,
                            "Allow Commands / Cheats (allowCommands: 1b)",
                            theme::ACCENT_EMERALD,
                        ) {
                            if let Some(w) = self.active_world_mut() {
                                w.set_cheats_enabled(cheats);
                            }
                            self.dirty = true;
                        }
                        ui.add_space(20.0);
                        if theme::toggle_switch(
                            ui,
                            &mut hardcore,
                            "Hardcore Mode",
                            theme::ACCENT_RED,
                        ) {
                            if let Some(w) = self.active_world_mut() {
                                w.set_hardcore(hardcore);
                            }
                            self.dirty = true;
                        }
                    });

                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add(theme::accent_button(
                                "Hardcore Revive (Survival + Full Health + God)",
                                theme::ACCENT_AMETHYST,
                                Color32::WHITE,
                            ))
                            .clicked()
                        {
                            let ok = self
                                .active_world_mut()
                                .map(|w| w.hardcore_revive(true, false))
                                .unwrap_or(false);
                            if ok {
                                self.dirty = true;
                                self.set_status(
                                    "Hardcore world revived to Survival with God Mode.",
                                    false,
                                );
                            } else {
                                self.set_status("Failed to revive hardcore world.", true);
                            }
                        }
                        if ui
                            .add(theme::accent_button(
                                "Unlock Cheats & Commands",
                                theme::ACCENT_EMERALD,
                                Color32::WHITE,
                            ))
                            .clicked()
                        {
                            if let Some(w) = self.active_world_mut() {
                                w.set_cheats_enabled(true);
                            }
                            self.dirty = true;
                            self.set_status(
                                "Unlocked commands & cheats (allowCommands: 1b).",
                                false,
                            );
                        }
                        if ui
                            .add_enabled(!self.busy, egui::Button::new("Export World ZIP"))
                            .clicked()
                        {
                            self.start_export_zip(ctx);
                        }
                    });

                    let _ = weather;
                });

                ui.add_space(8.0);

                // Weather Controller
                theme::inner_card_frame().show(ui, |ui| {
                    let cw = self.active_world().unwrap().get_weather();
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("WEATHER CONTROLLER (weather.dat / level.dat)")
                                .size(13.0)
                                .strong(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new(format!("Current: {}", cw.to_uppercase()))
                                    .color(theme::ACCENT_CYAN)
                                    .strong(),
                            );
                        });
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(theme::accent_button(
                                "Clear Sky",
                                theme::ACCENT_CYAN,
                                theme::TEXT_DARK,
                            ))
                            .clicked()
                        {
                            if let Some(w) = self.active_world_mut() {
                                w.set_weather("clear");
                            }
                            self.dirty = true;
                            self.set_status("Weather set to Clear Sky.", false);
                        }
                        if ui.button("Rain").clicked() {
                            if let Some(w) = self.active_world_mut() {
                                w.set_weather("rain");
                            }
                            self.dirty = true;
                            self.set_status("Weather set to Rain.", false);
                        }
                        if ui
                            .add(theme::accent_button(
                                "Thunderstorm",
                                theme::ACCENT_AMETHYST,
                                Color32::WHITE,
                            ))
                            .clicked()
                        {
                            if let Some(w) = self.active_world_mut() {
                                w.set_weather("thunder");
                            }
                            self.dirty = true;
                            self.set_status("Weather set to Thunderstorm.", false);
                        }
                    });
                });

                ui.add_space(8.0);

                // Game Rules Switchboard
                theme::inner_card_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("GAME RULES SWITCHBOARD")
                                .size(13.0)
                                .strong(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(theme::accent_button(
                                    "Safe Exploration Preset",
                                    theme::ACCENT_EMERALD,
                                    Color32::WHITE,
                                ))
                                .clicked()
                            {
                                let safe: &[(&str, bool)] = &[
                                    ("keep_inventory", true),
                                    ("mob_griefing", false),
                                    ("fall_damage", false),
                                    ("fire_damage", false),
                                    ("drowning_damage", false),
                                    ("freeze_damage", false),
                                    ("do_insomnia", false),
                                    ("immediate_respawn", true),
                                    ("natural_regeneration", true),
                                ];
                                if let Some(w) = self.active_world_mut() {
                                    for &(k, v) in safe {
                                        w.set_game_rule_bool(k, v);
                                    }
                                }
                                self.dirty = true;
                                self.set_status(
                                    "Applied Safe Exploration game rules preset.",
                                    false,
                                );
                            }
                        });
                    });

                    ui.add_space(6.0);
                    egui::Grid::new("gamerules_grid")
                        .num_columns(2)
                        .spacing([36.0, 8.0])
                        .show(ui, |ui| {
                            let bool_rules: Vec<_> =
                                GAME_RULES.iter().filter(|g| g.is_bool).collect();
                            for (idx, meta) in bool_rules.iter().enumerate() {
                                let mut val =
                                    self.active_world().unwrap().get_game_rule_bool(meta.key);
                                if theme::toggle_switch(
                                    ui,
                                    &mut val,
                                    meta.name,
                                    theme::ACCENT_EMERALD,
                                ) {
                                    if let Some(w) = self.active_world_mut() {
                                        w.set_game_rule_bool(meta.key, val);
                                    }
                                    self.dirty = true;
                                    self.set_status(
                                        format!("Game rule '{}' set to {val}.", meta.key),
                                        false,
                                    );
                                }
                                if idx % 2 == 1 {
                                    ui.end_row();
                                }
                            }
                        });

                    ui.add_space(8.0);
                    let mut sleep_pct = self
                        .active_world()
                        .unwrap()
                        .get_game_rule_int("players_sleeping_percentage");
                    ui.horizontal(|ui| {
                        ui.label("Sleeping Percentage (0 = 1 player skips night):");
                        if ui
                            .add(egui::Slider::new(&mut sleep_pct, 0..=100).suffix("%"))
                            .changed()
                        {
                            if let Some(w) = self.active_world_mut() {
                                w.set_game_rule_int("players_sleeping_percentage", sleep_pct);
                            }
                            self.dirty = true;
                        }
                    });
                });
            });
    }

    fn draw_backups_modal(&mut self, ctx: &egui::Context) {
        if !self.show_backups {
            return;
        }
        let mut open = self.show_backups;
        let title = self
            .active_world()
            .map(|w| format!("Archived Backups — {}", w.world_name))
            .unwrap_or_else(|| "Archived Backups".to_string());

        egui::Window::new(title)
            .open(&mut open)
            .resizable(true)
            .default_size(Vec2::new(620.0, 400.0))
            .collapsible(false)
            .show(ctx, |ui| {
                if self.backups_cache.is_empty() {
                    ui.label(
                        egui::RichText::new(
                            "No backups yet. Timestamped .bak copies are automatically created before every save.",
                        )
                        .color(theme::TEXT_SECONDARY),
                    );
                    return;
                }

                let mut to_restore = None;
                ScrollArea::vertical().id_salt("backups_scroll").show(ui, |ui| {
                    for entry in &self.backups_cache {
                        egui::Frame::new()
                            .fill(theme::INPUT_BG)
                            .corner_radius(egui::CornerRadius::same(6))
                            .inner_margin(egui::Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(egui::RichText::new(&entry.filename).strong());
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{}  •  {:.1} KB",
                                                entry.date,
                                                entry.size as f64 / 1024.0
                                            ))
                                            .size(11.0)
                                            .color(theme::TEXT_SECONDARY),
                                        );
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if self.confirm_restore.as_ref() == Some(&entry.path) {
                                                if ui
                                                    .add(theme::danger_button("Confirm Restore"))
                                                    .clicked()
                                                {
                                                    to_restore = Some(entry.path.clone());
                                                }
                                                if ui.button("Cancel").clicked() {
                                                    self.confirm_restore = None;
                                                }
                                            } else if ui
                                                .add(theme::accent_button(
                                                    "Restore",
                                                    theme::ACCENT_AMETHYST,
                                                    Color32::WHITE,
                                                ))
                                                .clicked()
                                            {
                                                self.confirm_restore = Some(entry.path.clone());
                                            }
                                        },
                                    );
                                });
                            });
                        ui.add_space(4.0);
                    }
                });

                if let Some(bp) = to_restore {
                    let res = self
                        .active_world_mut()
                        .map(|w| w.restore_backup(&bp))
                        .unwrap_or(Ok(false));
                    match res {
                        Ok(true) => {
                            self.dirty = false;
                            self.confirm_restore = None;
                            self.show_backups = false;
                            self.sync_tp_inputs_from_world();
                            self.set_status("Backup restored successfully.", false);
                        }
                        Ok(false) => self.set_status("Backup could not be restored.", true),
                        Err(e) => self.set_status(format!("Restore error: {e}"), true),
                    }
                }
            });
        self.show_backups = open;
    }
}

impl eframe::App for ModMenuApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_bg_messages();
        self.draw_top_bar(ctx);
        self.draw_status_bar(ctx);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_MAIN)
                    .inner_margin(egui::Margin::symmetric(14, 4)),
            )
            .show(ctx, |ui| {
                theme::card_frame().show(ui, |ui| {
                    self.draw_tab_bar(ui);
                    match self.active_tab {
                        Tab::Player => self.draw_tab_player(ui),
                        Tab::Attributes => self.draw_tab_attributes(ui),
                        Tab::Items => self.draw_tab_items(ui),
                        Tab::Potions => self.draw_tab_potions(ui),
                        Tab::World => self.draw_tab_world(ctx, ui),
                    }
                });
            });

        self.draw_backups_modal(ctx);
    }
}

fn main() -> eframe::Result<()> {
    let icon = eframe::icon_data::from_png_bytes(ICON_PNG).ok();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Minecraft Mod Menu | Rust Native Editor")
        .with_inner_size([1120.0, 760.0])
        .with_min_inner_size([960.0, 660.0]);
    if let Some(icon_data) = icon {
        viewport = viewport.with_icon(icon_data);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Minecraft Mod Menu",
        options,
        Box::new(|cc| Ok(Box::new(ModMenuApp::new(cc)))),
    )
}
