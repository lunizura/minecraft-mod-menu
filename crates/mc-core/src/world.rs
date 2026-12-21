//! Minecraft World Scanner, Backup Manager & High-Level State Controller.
//! Supports both modern Minecraft 26.x worlds (separate players/data, game_rules.dat, weather.dat)
//! and legacy 1.20/1.21 worlds (playerdata and embedded level.dat structures).

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::catalog::{find_attribute, find_game_rule, ATTRIBUTES};
use crate::nbt::{NbtError, NbtFile, NbtTag, TAG_COMPOUND, TAG_DOUBLE, TAG_STRING};

#[derive(Debug, Error)]
pub enum WorldError {
    #[error("Missing level.dat in {0}")]
    MissingLevelDat(String),
    #[error("Invalid level.dat: missing Data compound")]
    InvalidLevelDat,
    #[error("No player data loaded")]
    NoPlayerData,
    #[error("NBT error: {0}")]
    Nbt(#[from] NbtError),
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),
    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Vitals {
    pub health: f32,
    pub food: i32,
    pub saturation: f32,
    pub absorption: f32,
    pub xp_level: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeathLocation {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub dimension: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InventoryItem {
    pub slot: i8,
    pub id: String,
    pub count: i32,
    pub damage: i32,
    pub unbreakable: bool,
    pub enchantments: IndexMap<String, i32>,
    pub custom_name: String,
    pub lore: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PotionEffect {
    pub id: String,
    pub amplifier: i8,
    pub duration: i32,
    pub ambient: bool,
    pub show_particles: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BackupEntry {
    pub filename: String,
    pub path: PathBuf,
    pub date: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Waypoint {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub dimension: String,
    pub created_at: String,
}

/// Convert Minecraft UUID representation (`TAG_Int_Array` of 4 ints or `TAG_String`)
/// to a standard dashed lowercase UUID string.
pub fn decode_mc_uuid(tag: &NbtTag) -> Option<String> {
    match tag {
        NbtTag::String(s) => {
            let clean = s.trim().to_lowercase();
            if clean.len() == 32 || clean.len() == 36 {
                if let Ok(u) = Uuid::parse_str(&clean) {
                    return Some(u.hyphenated().to_string());
                }
            }
            if clean.is_empty() {
                None
            } else {
                Some(clean)
            }
        }
        NbtTag::IntArray(vals) if vals.len() == 4 => {
            let mut bytes = [0u8; 16];
            for (i, v) in vals.iter().enumerate() {
                bytes[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
            }
            Some(Uuid::from_bytes(bytes).hyphenated().to_string())
        }
        NbtTag::List { items, .. } if items.len() == 4 => {
            let mut bytes = [0u8; 16];
            for (i, item) in items.iter().enumerate() {
                let v = item.as_i32()?;
                bytes[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
            }
            Some(Uuid::from_bytes(bytes).hyphenated().to_string())
        }
        _ => None,
    }
}

fn push_unique_dir(dirs: &mut Vec<(PathBuf, String)>, path: PathBuf, label: String) {
    if path.is_dir() && !dirs.iter().any(|(p, _)| p == &path) {
        dirs.push((path, label));
    }
}

fn discover_profile_saves(
    base: &Path,
    sub: Option<&str>,
    prefix: &str,
    dirs: &mut Vec<(PathBuf, String)>,
) {
    let Ok(entries) = fs::read_dir(base) else {
        return;
    };
    for entry in entries.flatten() {
        let profile_dir = entry.path();
        if !profile_dir.is_dir() {
            continue;
        }
        let saves_dir = match sub {
            Some(s) => profile_dir.join(s).join("saves"),
            None => profile_dir.join("saves"),
        };
        if saves_dir.is_dir() {
            let name = entry.file_name().to_string_lossy().to_string();
            push_unique_dir(dirs, saves_dir, format!("{prefix}: {name}"));
        }
    }
}

/// Find default Minecraft, ModrinthApp, CurseForge, and PrismLauncher save roots.
pub fn get_default_save_dirs() -> Vec<(PathBuf, String)> {
    let mut dirs = Vec::new();

    if let Some(appdata) = std::env::var_os("APPDATA") {
        let ad = PathBuf::from(appdata);
        push_unique_dir(
            &mut dirs,
            ad.join(".minecraft").join("saves"),
            "Vanilla".to_string(),
        );
        discover_profile_saves(
            &ad.join("ModrinthApp").join("profiles"),
            None,
            "Modrinth",
            &mut dirs,
        );
        discover_profile_saves(
            &ad.join("CurseForge").join("minecraft").join("Instances"),
            None,
            "CurseForge",
            &mut dirs,
        );
        discover_profile_saves(
            &ad.join("PrismLauncher").join("instances"),
            Some(".minecraft"),
            "Prism",
            &mut dirs,
        );
    }

    if let Some(home) = std::env::var_os("HOME") {
        let h = PathBuf::from(home);
        push_unique_dir(
            &mut dirs,
            h.join(".minecraft").join("saves"),
            "Vanilla".to_string(),
        );
    }

    dirs
}

fn newest_dat_in_dir(dir: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    let mut candidates: Vec<(std::time::SystemTime, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let fname = e.file_name().to_string_lossy().to_string();
            if p.is_file() && fname.ends_with(".dat") && !fname.ends_with("_old.dat") {
                let mtime = e
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                Some((mtime, p))
            } else {
                None
            }
        })
        .collect();
    candidates.sort_by_key(|a| std::cmp::Reverse(a.0));
    candidates.into_iter().next().map(|(_, p)| p)
}

fn extract_data_compound(file: &mut NbtFile) -> &mut IndexMap<String, NbtTag> {
    let has_data = matches!(file.root.get("data"), Some(NbtTag::Compound(_)));
    if has_data {
        file.root
            .get_mut("data")
            .and_then(NbtTag::as_compound_mut)
            .expect("checked compound")
    } else {
        &mut file.root
    }
}

fn extract_data_compound_ref(file: &NbtFile) -> &IndexMap<String, NbtTag> {
    file.root
        .get("data")
        .and_then(NbtTag::as_compound)
        .unwrap_or(&file.root)
}

#[derive(Debug, Clone)]
pub struct WorldSave {
    pub world_dir: PathBuf,
    pub profile_name: String,
    pub folder_name: String,
    pub world_name: String,
    pub level_path: PathBuf,
    pub player_path: Option<PathBuf>,
    pub game_rules_path: Option<PathBuf>,
    pub weather_path: Option<PathBuf>,
    pub is_26x: bool,
    pub data_version: i32,
    pub display_label: String,
    pub backup_dir: PathBuf,

    pub level_file: Option<NbtFile>,
    pub player_file: Option<NbtFile>,
    player_embedded_in_level: bool,
    pub game_rules_file: Option<NbtFile>,
    game_rules_embedded_in_level: bool,
    pub weather_file: Option<NbtFile>,
    weather_embedded_in_level: bool,
}

impl WorldSave {
    pub fn new(world_dir: impl AsRef<Path>, profile_name: impl Into<String>) -> Self {
        let raw_dir = world_dir.as_ref();
        let abs_dir = fs::canonicalize(raw_dir).unwrap_or_else(|_| raw_dir.to_path_buf());
        // Strip Windows extended-length prefix \\?\ for cleaner UI display and ZIP paths
        let clean_dir = strip_verbatim_prefix(abs_dir);
        let folder_name = clean_dir
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "world".to_string());
        let profile = profile_name.into();
        let level_path = clean_dir.join("level.dat");
        let backup_dir = clean_dir.join(".mc_mod_backups");
        let display_label = format!("{folder_name} [{folder_name}] - {profile}");

        Self {
            world_dir: clean_dir,
            profile_name: profile,
            folder_name: folder_name.clone(),
            world_name: folder_name,
            level_path,
            player_path: None,
            game_rules_path: None,
            weather_path: None,
            is_26x: false,
            data_version: 0,
            display_label,
            backup_dir,
            level_file: None,
            player_file: None,
            player_embedded_in_level: false,
            game_rules_file: None,
            game_rules_embedded_in_level: false,
            weather_file: None,
            weather_embedded_in_level: false,
        }
    }

    /// Load level.dat, player data, game rules, and weather files.
    pub fn load(&mut self) -> Result<(), WorldError> {
        if !self.level_path.is_file() {
            return Err(WorldError::MissingLevelDat(
                self.world_dir.display().to_string(),
            ));
        }

        let level_file = NbtFile::load_path(&self.level_path)?;
        let Some(level_data) = level_file.root.get("Data").and_then(NbtTag::as_compound) else {
            return Err(WorldError::InvalidLevelDat);
        };

        self.world_name = level_data
            .get("LevelName")
            .and_then(NbtTag::as_str)
            .map(|s| s.to_string())
            .unwrap_or_else(|| self.folder_name.clone());
        self.data_version = level_data
            .get("DataVersion")
            .and_then(NbtTag::as_i32)
            .unwrap_or(0);

        let players_dir = self.world_dir.join("players").join("data");
        let legacy_playerdata_dir = self.world_dir.join("playerdata");
        let rules_26x_path = self
            .world_dir
            .join("data")
            .join("minecraft")
            .join("game_rules.dat");
        let weather_26x_path = self
            .world_dir
            .join("data")
            .join("minecraft")
            .join("weather.dat");

        self.is_26x = players_dir.is_dir() || rules_26x_path.is_file() || self.data_version >= 4500;

        // 1. Resolve singleplayer player .dat file
        let sp_uuid_str = level_data.get("singleplayer_uuid").and_then(decode_mc_uuid);
        let search_dir = if players_dir.is_dir() {
            Some(players_dir.as_path())
        } else if legacy_playerdata_dir.is_dir() {
            Some(legacy_playerdata_dir.as_path())
        } else {
            None
        };

        let mut target_player_path: Option<PathBuf> = None;
        if let Some(dir) = search_dir {
            if let Some(ref uuid_str) = sp_uuid_str {
                let candidate = dir.join(format!("{uuid_str}.dat"));
                if candidate.is_file() {
                    target_player_path = Some(candidate);
                }
            }
            if target_player_path.is_none() {
                target_player_path = newest_dat_in_dir(dir);
            }
        }

        self.player_file = None;
        self.player_path = None;
        self.player_embedded_in_level = false;

        if let Some(p_path) = target_player_path {
            self.player_file = Some(NbtFile::load_path(&p_path)?);
            self.player_path = Some(p_path);
        } else if matches!(level_data.get("Player"), Some(NbtTag::Compound(_))) {
            self.player_path = Some(self.level_path.clone());
            self.player_embedded_in_level = true;
        }

        // 2. Resolve game rules
        self.game_rules_file = None;
        self.game_rules_path = None;
        self.game_rules_embedded_in_level = false;

        if rules_26x_path.is_file() {
            self.game_rules_file = Some(NbtFile::load_path(&rules_26x_path)?);
            self.game_rules_path = Some(rules_26x_path);
        } else if matches!(level_data.get("GameRules"), Some(NbtTag::Compound(_))) {
            self.game_rules_path = Some(self.level_path.clone());
            self.game_rules_embedded_in_level = true;
        }

        // 3. Resolve weather
        self.weather_file = None;
        self.weather_path = None;
        self.weather_embedded_in_level = false;

        if weather_26x_path.is_file() {
            self.weather_file = Some(NbtFile::load_path(&weather_26x_path)?);
            self.weather_path = Some(weather_26x_path);
        } else {
            self.weather_path = Some(self.level_path.clone());
            self.weather_embedded_in_level = true;
        }

        self.level_file = Some(level_file);

        let ver_label = if self.is_26x { "26.x" } else { "1.20/1.21" };
        self.display_label = format!(
            "{} [{}] - {} ({ver_label})",
            self.world_name, self.folder_name, self.profile_name
        );

        Ok(())
    }

    fn level_data(&self) -> Option<&IndexMap<String, NbtTag>> {
        self.level_file
            .as_ref()?
            .root
            .get("Data")
            .and_then(NbtTag::as_compound)
    }

    fn level_data_mut(&mut self) -> Option<&mut IndexMap<String, NbtTag>> {
        self.level_file
            .as_mut()?
            .root
            .get_mut("Data")
            .and_then(NbtTag::as_compound_mut)
    }

    pub fn player_data(&self) -> Option<&IndexMap<String, NbtTag>> {
        if self.player_embedded_in_level {
            self.level_data()?
                .get("Player")
                .and_then(NbtTag::as_compound)
        } else {
            self.player_file.as_ref().map(|f| &f.root)
        }
    }

    pub fn player_data_mut(&mut self) -> Option<&mut IndexMap<String, NbtTag>> {
        if self.player_embedded_in_level {
            self.level_data_mut()?
                .get_mut("Player")
                .and_then(NbtTag::as_compound_mut)
        } else {
            self.player_file.as_mut().map(|f| &mut f.root)
        }
    }

    pub fn game_rules_data(&self) -> Option<&IndexMap<String, NbtTag>> {
        if self.game_rules_embedded_in_level {
            self.level_data()?
                .get("GameRules")
                .and_then(NbtTag::as_compound)
        } else {
            self.game_rules_file.as_ref().map(extract_data_compound_ref)
        }
    }

    fn game_rules_data_mut(&mut self) -> Option<&mut IndexMap<String, NbtTag>> {
        if self.game_rules_embedded_in_level {
            self.level_data_mut()?
                .get_mut("GameRules")
                .and_then(NbtTag::as_compound_mut)
        } else {
            self.game_rules_file.as_mut().map(extract_data_compound)
        }
    }

    fn weather_data(&self) -> Option<&IndexMap<String, NbtTag>> {
        if self.weather_embedded_in_level {
            self.level_data()
        } else {
            self.weather_file.as_ref().map(extract_data_compound_ref)
        }
    }

    fn weather_data_mut(&mut self) -> Option<&mut IndexMap<String, NbtTag>> {
        if self.weather_embedded_in_level {
            self.level_data_mut()
        } else {
            self.weather_file.as_mut().map(extract_data_compound)
        }
    }

    // ==========================================
    // BACKUPS & ATOMIC SAVE
    // ==========================================

    pub fn create_backup(&self, target_filepath: &Path) -> Result<PathBuf, WorldError> {
        fs::create_dir_all(&self.backup_dir)?;
        let timestamp = Local::now().format("%Y%m%d_%H%M%S_%6f");
        let base_name = target_filepath
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "file.dat".to_string());
        let backup_path = self.backup_dir.join(format!("{base_name}.{timestamp}.bak"));
        if target_filepath.is_file() {
            fs::copy(target_filepath, &backup_path)?;
        }
        Ok(backup_path)
    }

    pub fn list_backups(&self) -> Vec<BackupEntry> {
        let Ok(entries) = fs::read_dir(&self.backup_dir) else {
            return Vec::new();
        };
        let mut items: Vec<BackupEntry> = entries
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                let filename = e.file_name().to_string_lossy().to_string();
                if !filename.ends_with(".bak") || !p.is_file() {
                    return None;
                }
                let meta = e.metadata().ok()?;
                let date = meta
                    .modified()
                    .ok()
                    .map(|t| {
                        let dt: DateTime<Local> = t.into();
                        dt.format("%Y-%m-%d %H:%M:%S").to_string()
                    })
                    .unwrap_or_default();
                Some(BackupEntry {
                    filename,
                    path: p,
                    date,
                    size: meta.len(),
                })
            })
            .collect();
        items.sort_by(|a, b| b.filename.cmp(&a.filename));
        items
    }

    pub fn restore_backup(&mut self, backup_filepath: &Path) -> Result<bool, WorldError> {
        if !backup_filepath.is_file() {
            return Ok(false);
        }
        let Some(base) = backup_filepath.file_name().and_then(|n| n.to_str()) else {
            return Ok(false);
        };
        let parts: Vec<&str> = base.split('.').collect();
        if parts.len() < 3 || parts[parts.len() - 1] != "bak" {
            return Ok(false);
        }
        let orig_name = format!("{}.{}", parts[0], parts[1]);
        let dest = if orig_name == "level.dat" {
            self.level_path.clone()
        } else if orig_name == "game_rules.dat" {
            self.game_rules_path.clone().unwrap_or_else(|| {
                self.world_dir
                    .join("data")
                    .join("minecraft")
                    .join("game_rules.dat")
            })
        } else if orig_name == "weather.dat" {
            self.weather_path.clone().unwrap_or_else(|| {
                self.world_dir
                    .join("data")
                    .join("minecraft")
                    .join("weather.dat")
            })
        } else if self
            .player_path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            == Some(orig_name.as_str())
        {
            self.player_path.clone().unwrap()
        } else if self.is_26x && orig_name.ends_with(".dat") {
            self.world_dir.join("players").join("data").join(&orig_name)
        } else {
            self.world_dir.join("playerdata").join(&orig_name)
        };

        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(backup_filepath, &dest)?;
        self.load()?;
        Ok(true)
    }

    fn atomic_save(&self, nbt: &NbtFile, file_path: &Path) -> Result<(), WorldError> {
        self.create_backup(file_path)?;
        let tmp_name = format!(
            "{}.tmp",
            file_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default()
        );
        let tmp_path = file_path.with_file_name(tmp_name);
        nbt.save_path(&tmp_path, Some(nbt.compressed))?;
        fs::rename(&tmp_path, file_path)?;
        Ok(())
    }

    pub fn save_all(&self) -> Result<(), WorldError> {
        if let Some(ref level_file) = self.level_file {
            self.atomic_save(level_file, &self.level_path)?;
        }
        if !self.player_embedded_in_level {
            if let (Some(ref pf), Some(ref pp)) = (&self.player_file, &self.player_path) {
                if pp != &self.level_path {
                    self.atomic_save(pf, pp)?;
                }
            }
        }
        if !self.game_rules_embedded_in_level {
            if let (Some(ref gf), Some(ref gp)) = (&self.game_rules_file, &self.game_rules_path) {
                if gp != &self.level_path {
                    self.atomic_save(gf, gp)?;
                }
            }
        }
        if !self.weather_embedded_in_level {
            if let (Some(ref wf), Some(ref wp)) = (&self.weather_file, &self.weather_path) {
                if wp != &self.level_path {
                    self.atomic_save(wf, wp)?;
                }
            }
        }
        Ok(())
    }

    // ==========================================
    // TAB 1: PLAYER HACKS & VITALS
    // ==========================================

    fn ensure_abilities(&mut self) -> Result<&mut IndexMap<String, NbtTag>, WorldError> {
        let pd = self.player_data_mut().ok_or(WorldError::NoPlayerData)?;
        if !matches!(pd.get("abilities"), Some(NbtTag::Compound(_))) {
            pd.insert("abilities".to_string(), NbtTag::empty_compound());
        }
        Ok(pd
            .get_mut("abilities")
            .and_then(NbtTag::as_compound_mut)
            .expect("just inserted"))
    }

    pub fn get_god_mode(&self) -> bool {
        let Some(pd) = self.player_data() else {
            return false;
        };
        let invul = pd.get("Invulnerable").and_then(NbtTag::as_i8) == Some(1);
        let ab_invul = pd
            .get("abilities")
            .and_then(NbtTag::as_compound)
            .and_then(|ab| ab.get("invulnerable"))
            .and_then(NbtTag::as_i8)
            == Some(1);
        invul || ab_invul
    }

    pub fn set_god_mode(&mut self, enabled: bool) {
        let val = NbtTag::Byte(if enabled { 1 } else { 0 });
        if let Some(pd) = self.player_data_mut() {
            pd.insert("Invulnerable".to_string(), val.clone());
        } else {
            return;
        }
        if let Ok(ab) = self.ensure_abilities() {
            ab.insert("invulnerable".to_string(), val);
        }
        if enabled && self.get_vitals().health <= 0.0 {
            self.refill_vitals(20.0, 20, 20.0, 0.0);
        }
    }

    fn get_ability(&self, key: &str) -> bool {
        self.player_data()
            .and_then(|pd| pd.get("abilities"))
            .and_then(NbtTag::as_compound)
            .and_then(|ab| ab.get(key))
            .and_then(NbtTag::as_i8)
            == Some(1)
    }

    fn set_ability(&mut self, key: &str, enabled: bool) {
        if let Ok(ab) = self.ensure_abilities() {
            ab.insert(key.to_string(), NbtTag::Byte(if enabled { 1 } else { 0 }));
        }
    }

    pub fn get_mayfly(&self) -> bool {
        self.get_ability("mayfly")
    }

    pub fn set_mayfly(&mut self, enabled: bool) {
        self.set_ability("mayfly", enabled);
    }

    pub fn get_flying(&self) -> bool {
        self.get_ability("flying")
    }

    pub fn set_flying(&mut self, enabled: bool) {
        self.set_ability("flying", enabled);
    }

    pub fn get_instabuild(&self) -> bool {
        self.get_ability("instabuild")
    }

    pub fn set_instabuild(&mut self, enabled: bool) {
        self.set_ability("instabuild", enabled);
    }

    pub fn get_vitals(&self) -> Vitals {
        let Some(pd) = self.player_data() else {
            return Vitals {
                health: 20.0,
                food: 20,
                saturation: 20.0,
                absorption: 0.0,
                xp_level: 0,
            };
        };
        Vitals {
            health: pd.get("Health").and_then(NbtTag::as_f32).unwrap_or(20.0),
            food: pd.get("foodLevel").and_then(NbtTag::as_i32).unwrap_or(20),
            saturation: pd
                .get("foodSaturationLevel")
                .and_then(NbtTag::as_f32)
                .unwrap_or(20.0),
            absorption: pd
                .get("AbsorptionAmount")
                .and_then(NbtTag::as_f32)
                .unwrap_or(0.0),
            xp_level: pd.get("XpLevel").and_then(NbtTag::as_i32).unwrap_or(0),
        }
    }

    pub fn refill_vitals(&mut self, health: f32, food: i32, saturation: f32, absorption: f32) {
        if self.player_data().is_none() {
            return;
        }
        let curr_max = self.get_attribute("minecraft:max_health");
        if (health as f64) > curr_max {
            self.set_attribute("minecraft:max_health", health as f64);
        }
        if let Some(pd) = self.player_data_mut() {
            pd.insert("Health".to_string(), NbtTag::Float(health));
            pd.insert("foodLevel".to_string(), NbtTag::Int(food));
            pd.insert("foodSaturationLevel".to_string(), NbtTag::Float(saturation));
            pd.insert("foodTickTimer".to_string(), NbtTag::Int(0));
            pd.insert("foodExhaustionLevel".to_string(), NbtTag::Float(0.0));
            pd.insert("AbsorptionAmount".to_string(), NbtTag::Float(absorption));
            pd.insert("DeathTime".to_string(), NbtTag::Short(0));
            pd.insert("HurtTime".to_string(), NbtTag::Short(0));
            pd.insert("Fire".to_string(), NbtTag::Short(-20));
            pd.insert("Air".to_string(), NbtTag::Short(300));
            pd.insert("SleepTimer".to_string(), NbtTag::Short(0));
            // Clear fall distance in BOTH modern 26.x (double) and legacy (float) formats
            pd.insert("fall_distance".to_string(), NbtTag::Double(0.0));
            pd.insert("FallDistance".to_string(), NbtTag::Float(0.0));
        }
    }

    pub fn set_xp_level(&mut self, level: i32) {
        let level_f = level.max(0) as f64;
        let total = if level <= 16 {
            (level as i64) * (level as i64) + 6 * (level as i64)
        } else if level <= 31 {
            (2.5 * level_f * level_f - 40.5 * level_f + 360.0) as i64
        } else {
            (4.5 * level_f * level_f - 162.5 * level_f + 2220.0) as i64
        };
        let total_clamped = total.clamp(0, i32::MAX as i64) as i32;
        if let Some(pd) = self.player_data_mut() {
            pd.insert("XpLevel".to_string(), NbtTag::Int(level));
            pd.insert("XpP".to_string(), NbtTag::Float(0.0));
            pd.insert("XpTotal".to_string(), NbtTag::Int(total_clamped));
        }
    }

    pub fn get_player_pos(&self) -> (f64, f64, f64) {
        let Some(pos) = self
            .player_data()
            .and_then(|pd| pd.get("Pos"))
            .and_then(NbtTag::as_list)
        else {
            return (0.0, 64.0, 0.0);
        };
        if pos.len() >= 3 {
            (
                pos[0].as_f64().unwrap_or(0.0),
                pos[1].as_f64().unwrap_or(64.0),
                pos[2].as_f64().unwrap_or(0.0),
            )
        } else {
            (0.0, 64.0, 0.0)
        }
    }

    pub fn get_last_death_location(&self) -> Option<DeathLocation> {
        let pd = self.player_data()?;
        let ldl = pd
            .get("LastDeathLocation")
            .or_else(|| pd.get("last_death_location"))
            .and_then(NbtTag::as_compound)?;
        let dimension = ldl
            .get("dimension")
            .or_else(|| ldl.get("Dimension"))
            .and_then(NbtTag::as_str)
            .unwrap_or("minecraft:overworld")
            .to_string();
        let pos_tag = ldl.get("pos").or_else(|| ldl.get("Pos"))?;
        let coords: Vec<i32> = match pos_tag {
            NbtTag::IntArray(v) => v.clone(),
            NbtTag::List { items, .. } => items.iter().filter_map(NbtTag::as_i32).collect(),
            _ => return None,
        };
        if coords.len() >= 3 {
            Some(DeathLocation {
                x: coords[0],
                y: coords[1],
                z: coords[2],
                dimension,
            })
        } else {
            None
        }
    }

    pub fn get_world_spawn(&self) -> (f64, f64, f64, String) {
        let Some(ld) = self.level_data() else {
            return (0.0, 64.0, 0.0, "minecraft:overworld".to_string());
        };
        if let Some(spawn) = ld.get("spawn").and_then(NbtTag::as_compound) {
            let dim = spawn
                .get("dimension")
                .and_then(NbtTag::as_str)
                .unwrap_or("minecraft:overworld")
                .to_string();
            if let Some(pos) = spawn.get("pos").and_then(NbtTag::as_int_array) {
                if pos.len() >= 3 {
                    return (pos[0] as f64, pos[1] as f64, pos[2] as f64, dim);
                }
            }
        }
        let sx = ld.get("SpawnX").and_then(NbtTag::as_i32).unwrap_or(0) as f64;
        let sy = ld.get("SpawnY").and_then(NbtTag::as_i32).unwrap_or(64) as f64;
        let sz = ld.get("SpawnZ").and_then(NbtTag::as_i32).unwrap_or(0) as f64;
        (sx, sy, sz, "minecraft:overworld".to_string())
    }

    pub fn teleport_player(&mut self, x: f64, y: f64, z: f64, dimension: Option<&str>) {
        let Some(pd) = self.player_data_mut() else {
            return;
        };
        pd.insert(
            "Pos".to_string(),
            NbtTag::list_of(
                TAG_DOUBLE,
                vec![NbtTag::Double(x), NbtTag::Double(y), NbtTag::Double(z)],
            ),
        );
        pd.insert(
            "Motion".to_string(),
            NbtTag::list_of(
                TAG_DOUBLE,
                vec![
                    NbtTag::Double(0.0),
                    NbtTag::Double(0.0),
                    NbtTag::Double(0.0),
                ],
            ),
        );
        pd.insert("fall_distance".to_string(), NbtTag::Double(0.0));
        pd.insert("FallDistance".to_string(), NbtTag::Float(0.0));
        pd.insert("OnGround".to_string(), NbtTag::Byte(1));

        if let Some(dim) = dimension {
            let is_int = matches!(pd.get("Dimension"), Some(NbtTag::Int(_)));
            if is_int {
                let mapped = match dim {
                    "minecraft:the_nether" => -1,
                    "minecraft:the_end" => 1,
                    _ => 0,
                };
                pd.insert("Dimension".to_string(), NbtTag::Int(mapped));
            } else {
                pd.insert("Dimension".to_string(), NbtTag::String(dim.to_string()));
            }
        }
    }

    pub fn teleport_to_last_death(&mut self) -> bool {
        let Some(ldl) = self.get_last_death_location() else {
            return false;
        };
        if self.get_vitals().health <= 0.0 {
            self.refill_vitals(20.0, 20, 20.0, 0.0);
        }
        self.teleport_player(
            ldl.x as f64 + 0.5,
            ldl.y as f64 + 1.0,
            ldl.z as f64 + 0.5,
            Some(&ldl.dimension),
        );
        true
    }

    pub fn teleport_to_spawn(&mut self) {
        let (sx, sy, sz, dim) = self.get_world_spawn();
        self.teleport_player(sx + 0.5, sy + 2.0, sz + 0.5, Some(&dim));
    }

    pub fn get_player_dimension(&self) -> String {
        let Some(dim) = self.player_data().and_then(|pd| pd.get("Dimension")) else {
            return "minecraft:overworld".to_string();
        };
        match dim {
            NbtTag::Int(-1) => "minecraft:the_nether".to_string(),
            NbtTag::Int(1) => "minecraft:the_end".to_string(),
            NbtTag::Int(_) => "minecraft:overworld".to_string(),
            NbtTag::String(s) => s.clone(),
            _ => "minecraft:overworld".to_string(),
        }
    }

    // ==========================================
    // WAYPOINTS & ZIP EXPORT
    // ==========================================

    fn waypoints_path(&self) -> PathBuf {
        self.world_dir.join(".mc_waypoints.json")
    }

    pub fn get_waypoints(&self) -> BTreeMap<String, Waypoint> {
        let p = self.waypoints_path();
        let Ok(raw) = fs::read_to_string(p) else {
            return BTreeMap::new();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn set_waypoint(
        &self,
        name: &str,
        x: f64,
        y: f64,
        z: f64,
        dimension: Option<&str>,
    ) -> Result<Waypoint, WorldError> {
        let mut waypoints = self.get_waypoints();
        let key = name.trim().to_string();
        let entry = Waypoint {
            name: key.clone(),
            x: (x * 100.0).round() / 100.0,
            y: (y * 100.0).round() / 100.0,
            z: (z * 100.0).round() / 100.0,
            dimension: dimension
                .map(|d| d.to_string())
                .unwrap_or_else(|| self.get_player_dimension()),
            created_at: Local::now().to_rfc3339(),
        };
        waypoints.insert(key, entry.clone());
        let json = serde_json::to_string_pretty(&waypoints)?;
        fs::write(self.waypoints_path(), json)?;
        Ok(entry)
    }

    pub fn delete_waypoint(&self, name: &str) -> Result<bool, WorldError> {
        let mut waypoints = self.get_waypoints();
        if waypoints.remove(name).is_some() {
            let json = serde_json::to_string_pretty(&waypoints)?;
            fs::write(self.waypoints_path(), json)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn teleport_to_waypoint(&mut self, name: &str) -> bool {
        let waypoints = self.get_waypoints();
        let Some(wp) = waypoints.get(name) else {
            return false;
        };
        self.teleport_player(wp.x, wp.y, wp.z, Some(&wp.dimension));
        true
    }

    pub fn export_world_zip(&self, output_path: Option<&Path>) -> Result<PathBuf, WorldError> {
        let out_file = match output_path {
            Some(p) => p.to_path_buf(),
            None => {
                let ts = Local::now().format("%Y%m%d_%H%M%S");
                let safe_name: String = self
                    .world_name
                    .chars()
                    .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
                    .collect();
                let safe_name = safe_name.trim();
                let prefix = if safe_name.is_empty() {
                    "world"
                } else {
                    safe_name
                };
                self.world_dir
                    .parent()
                    .unwrap_or_else(|| Path::new("."))
                    .join(format!("{prefix}_{ts}.zip"))
            }
        };

        if let Some(parent) = out_file.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }

        let file = File::create(&out_file)?;
        let mut zip = ZipWriter::new(file);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        add_dir_to_zip(&self.world_dir, &self.world_dir, &mut zip, opts)?;
        zip.finish()?;
        Ok(out_file)
    }

    // ==========================================
    // TAB 2: BASE ATTRIBUTES MATRIX
    // ==========================================

    fn ensure_attributes(&mut self) -> Result<&mut Vec<NbtTag>, WorldError> {
        let is_26x = self.is_26x;
        let pd = self.player_data_mut().ok_or(WorldError::NoPlayerData)?;
        let key = if pd.contains_key("attributes") || is_26x {
            "attributes"
        } else {
            "Attributes"
        };
        if !matches!(pd.get(key), Some(NbtTag::List { .. })) {
            pd.insert(key.to_string(), NbtTag::list_of(TAG_COMPOUND, Vec::new()));
        }
        Ok(pd
            .get_mut(key)
            .and_then(NbtTag::as_list_mut)
            .expect("just inserted"))
    }

    fn attr_matches(item_id: &str, attr_id: &str) -> bool {
        let generic_mc = attr_id.replace("minecraft:", "minecraft:generic.");
        let generic_bare = attr_id.replace("minecraft:", "generic.");
        item_id == attr_id || item_id == generic_mc || item_id == generic_bare
    }

    pub fn get_attribute(&self, attr_id: &str) -> f64 {
        let default = find_attribute(attr_id).map(|m| m.default).unwrap_or(0.0);
        let Some(pd) = self.player_data() else {
            return default;
        };
        let Some(attrs) = pd
            .get("attributes")
            .or_else(|| pd.get("Attributes"))
            .and_then(NbtTag::as_list)
        else {
            return default;
        };
        for item in attrs {
            let Some(comp) = item.as_compound() else {
                continue;
            };
            let item_id = comp
                .get("id")
                .or_else(|| comp.get("Name"))
                .and_then(NbtTag::as_str)
                .unwrap_or("");
            if Self::attr_matches(item_id, attr_id) {
                if let Some(base) = comp
                    .get("base")
                    .or_else(|| comp.get("Base"))
                    .and_then(NbtTag::as_f64)
                {
                    return base;
                }
            }
        }
        default
    }

    pub fn set_attribute(&mut self, attr_id: &str, base_val: f64) {
        let Ok(attrs) = self.ensure_attributes() else {
            return;
        };
        for item in attrs.iter_mut() {
            let Some(comp) = item.as_compound_mut() else {
                continue;
            };
            let item_id = comp
                .get("id")
                .or_else(|| comp.get("Name"))
                .and_then(NbtTag::as_str)
                .unwrap_or("")
                .to_string();
            if Self::attr_matches(&item_id, attr_id) {
                if comp.contains_key("Base") {
                    comp.insert("Base".to_string(), NbtTag::Double(base_val));
                } else {
                    comp.insert("base".to_string(), NbtTag::Double(base_val));
                }
                return;
            }
        }
        let mut comp = IndexMap::new();
        comp.insert("id".to_string(), NbtTag::String(attr_id.to_string()));
        comp.insert("base".to_string(), NbtTag::Double(base_val));
        attrs.push(NbtTag::Compound(comp));
    }

    pub fn get_all_attributes(&self) -> IndexMap<String, f64> {
        ATTRIBUTES
            .iter()
            .map(|m| (m.id.to_string(), self.get_attribute(m.id)))
            .collect()
    }

    pub fn reset_attributes(&mut self) {
        for meta in ATTRIBUTES {
            self.set_attribute(meta.id, meta.default);
        }
    }

    // ==========================================
    // TAB 3: GOD-ITEM FORGE, INVENTORY & ENDER CHEST
    // ==========================================

    fn ensure_inventory_list(&mut self, is_ender: bool) -> Result<&mut Vec<NbtTag>, WorldError> {
        let pd = self.player_data_mut().ok_or(WorldError::NoPlayerData)?;
        let key = if is_ender { "EnderItems" } else { "Inventory" };
        if !matches!(pd.get(key), Some(NbtTag::List { .. })) {
            pd.insert(key.to_string(), NbtTag::list_of(TAG_COMPOUND, Vec::new()));
        }
        Ok(pd
            .get_mut(key)
            .and_then(NbtTag::as_list_mut)
            .expect("just inserted"))
    }

    pub fn get_items(&self, is_ender: bool) -> Vec<InventoryItem> {
        let Some(pd) = self.player_data() else {
            return Vec::new();
        };
        let key = if is_ender { "EnderItems" } else { "Inventory" };
        let Some(raw_list) = pd.get(key).and_then(NbtTag::as_list) else {
            return Vec::new();
        };

        let mut results = Vec::new();
        for it in raw_list {
            let Some(comp) = it.as_compound() else {
                continue;
            };
            let slot = comp.get("Slot").and_then(NbtTag::as_i8).unwrap_or(0);
            let id = comp
                .get("id")
                .and_then(NbtTag::as_str)
                .unwrap_or("")
                .to_string();
            let count = comp
                .get("count")
                .or_else(|| comp.get("Count"))
                .and_then(NbtTag::as_i32)
                .unwrap_or(1);

            let mut damage = 0;
            let mut enchantments = IndexMap::new();
            let mut unbreakable = false;
            let mut custom_name = String::new();
            let mut lore = Vec::new();

            if let Some(components) = comp.get("components").and_then(NbtTag::as_compound) {
                damage = components
                    .get("minecraft:damage")
                    .and_then(NbtTag::as_i32)
                    .unwrap_or(0);
                unbreakable = components.contains_key("minecraft:unbreakable");
                if let Some(ench) = components
                    .get("minecraft:enchantments")
                    .and_then(NbtTag::as_compound)
                {
                    for (eid, elvl) in ench {
                        if let Some(lvl) = elvl.as_i32() {
                            enchantments.insert(eid.clone(), lvl);
                        }
                    }
                }
                if let Some(cn) = components
                    .get("minecraft:custom_name")
                    .and_then(NbtTag::as_str)
                {
                    custom_name = cn.to_string();
                }
                if let Some(lore_list) = components.get("minecraft:lore").and_then(NbtTag::as_list)
                {
                    lore = lore_list
                        .iter()
                        .filter_map(NbtTag::as_str)
                        .map(|s| s.to_string())
                        .collect();
                }
            } else if let Some(legacy_tag) = comp.get("tag").and_then(NbtTag::as_compound) {
                damage = legacy_tag
                    .get("Damage")
                    .and_then(NbtTag::as_i32)
                    .unwrap_or(0);
                unbreakable = legacy_tag.get("Unbreakable").and_then(NbtTag::as_i8) == Some(1);
                if let Some(ench_list) = legacy_tag.get("Enchantments").and_then(NbtTag::as_list) {
                    for e in ench_list {
                        if let Some(ec) = e.as_compound() {
                            let eid = ec
                                .get("id")
                                .and_then(NbtTag::as_str)
                                .unwrap_or("")
                                .to_string();
                            let elvl = ec.get("lvl").and_then(NbtTag::as_i32).unwrap_or(1);
                            enchantments.insert(eid, elvl);
                        }
                    }
                }
                if let Some(display) = legacy_tag.get("display").and_then(NbtTag::as_compound) {
                    if let Some(cn) = display.get("Name").and_then(NbtTag::as_str) {
                        custom_name = cn.to_string();
                    }
                    if let Some(lore_list) = display.get("Lore").and_then(NbtTag::as_list) {
                        lore = lore_list
                            .iter()
                            .filter_map(NbtTag::as_str)
                            .map(|s| s.to_string())
                            .collect();
                    }
                }
            }

            results.push(InventoryItem {
                slot,
                id,
                count,
                damage,
                unbreakable,
                enchantments,
                custom_name,
                lore,
            });
        }

        results.sort_by_key(|i| i.slot);
        results
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_item(
        &mut self,
        slot: i8,
        item_id: &str,
        count: i32,
        enchantments: Option<&[(&str, i32)]>,
        unbreakable: bool,
        damage: i32,
        custom_name: &str,
        custom_lore: &str,
        is_ender: bool,
    ) {
        let is_legacy_format = (self.data_version > 0 && self.data_version < 3837) && !self.is_26x;
        let Ok(inv) = self.ensure_inventory_list(is_ender) else {
            return;
        };

        inv.retain(|it| {
            it.as_compound()
                .and_then(|c| c.get("Slot"))
                .and_then(NbtTag::as_i8)
                != Some(slot)
        });

        let mut item_comp = IndexMap::new();
        item_comp.insert("Slot".to_string(), NbtTag::Byte(slot));
        item_comp.insert("id".to_string(), NbtTag::String(item_id.to_string()));

        if is_legacy_format {
            item_comp.insert("Count".to_string(), NbtTag::Byte(count.clamp(1, 127) as i8));
            let mut legacy_tag = IndexMap::new();

            if damage > 0 {
                legacy_tag.insert("Damage".to_string(), NbtTag::Int(damage));
            }
            if unbreakable {
                legacy_tag.insert("Unbreakable".to_string(), NbtTag::Byte(1));
            }
            if let Some(enchs) = enchantments {
                if !enchs.is_empty() {
                    let mut ench_list = Vec::with_capacity(enchs.len());
                    for &(raw_id, lvl) in enchs {
                        let eid = normalize_mc_id(raw_id);
                        let mut ec = IndexMap::new();
                        ec.insert("id".to_string(), NbtTag::String(eid));
                        ec.insert("lvl".to_string(), NbtTag::Short(lvl.clamp(1, 32767) as i16));
                        ench_list.push(NbtTag::Compound(ec));
                    }
                    legacy_tag.insert(
                        "Enchantments".to_string(),
                        NbtTag::list_of(TAG_COMPOUND, ench_list),
                    );
                }
            }

            let mut display = IndexMap::new();
            if !custom_name.is_empty() {
                display.insert(
                    "Name".to_string(),
                    NbtTag::String(serde_json::json!({ "text": custom_name }).to_string()),
                );
            }
            if !custom_lore.is_empty() {
                let lines: Vec<NbtTag> = custom_lore
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(|l| NbtTag::String(serde_json::json!({ "text": l }).to_string()))
                    .collect();
                if !lines.is_empty() {
                    display.insert("Lore".to_string(), NbtTag::list_of(TAG_STRING, lines));
                }
            }
            if !display.is_empty() {
                legacy_tag.insert("display".to_string(), NbtTag::Compound(display));
            }
            if !legacy_tag.is_empty() {
                item_comp.insert("tag".to_string(), NbtTag::Compound(legacy_tag));
            }
        } else {
            item_comp.insert("count".to_string(), NbtTag::Int(count));
            let mut comps = IndexMap::new();

            if damage > 0 {
                comps.insert("minecraft:damage".to_string(), NbtTag::Int(damage));
            }
            if unbreakable {
                comps.insert(
                    "minecraft:unbreakable".to_string(),
                    NbtTag::empty_compound(),
                );
            }
            if let Some(enchs) = enchantments {
                if !enchs.is_empty() {
                    let mut ench_map = IndexMap::new();
                    for &(raw_id, lvl) in enchs {
                        ench_map.insert(normalize_mc_id(raw_id), NbtTag::Int(lvl));
                    }
                    comps.insert(
                        "minecraft:enchantments".to_string(),
                        NbtTag::Compound(ench_map),
                    );
                }
            }
            if !custom_name.is_empty() {
                comps.insert(
                    "minecraft:custom_name".to_string(),
                    NbtTag::String(serde_json::json!({ "text": custom_name }).to_string()),
                );
            }
            if !custom_lore.is_empty() {
                let lines: Vec<NbtTag> = custom_lore
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(|l| NbtTag::String(serde_json::json!({ "text": l }).to_string()))
                    .collect();
                if !lines.is_empty() {
                    comps.insert(
                        "minecraft:lore".to_string(),
                        NbtTag::list_of(TAG_STRING, lines),
                    );
                }
            }
            if count > 64 {
                comps.insert("minecraft:max_stack_size".to_string(), NbtTag::Int(99));
            }
            if !comps.is_empty() {
                item_comp.insert("components".to_string(), NbtTag::Compound(comps));
            }
        }

        inv.push(NbtTag::Compound(item_comp));
    }

    pub fn remove_item(&mut self, slot: i8, is_ender: bool) {
        if let Ok(inv) = self.ensure_inventory_list(is_ender) {
            inv.retain(|it| {
                it.as_compound()
                    .and_then(|c| c.get("Slot"))
                    .and_then(NbtTag::as_i8)
                    != Some(slot)
            });
        }
    }

    pub fn clear_inventory(&mut self, is_ender: bool) {
        if let Ok(inv) = self.ensure_inventory_list(is_ender) {
            inv.clear();
        }
    }

    pub fn repair_all_items(&mut self) -> usize {
        let mut repaired = 0;
        for is_ender in [false, true] {
            if let Ok(inv) = self.ensure_inventory_list(is_ender) {
                for raw in inv.iter_mut() {
                    let Some(comp) = raw.as_compound_mut() else {
                        continue;
                    };
                    let mut item_repaired = false;
                    if let Some(comps) =
                        comp.get_mut("components").and_then(NbtTag::as_compound_mut)
                    {
                        if comps
                            .get("minecraft:damage")
                            .and_then(NbtTag::as_i32)
                            .unwrap_or(0)
                            > 0
                        {
                            comps.insert("minecraft:damage".to_string(), NbtTag::Int(0));
                            item_repaired = true;
                        }
                    }
                    if let Some(legacy) = comp.get_mut("tag").and_then(NbtTag::as_compound_mut) {
                        if legacy.get("Damage").and_then(NbtTag::as_i32).unwrap_or(0) > 0 {
                            legacy.insert("Damage".to_string(), NbtTag::Int(0));
                            item_repaired = true;
                        }
                    }
                    if item_repaired {
                        repaired += 1;
                    }
                }
            }
        }
        repaired
    }

    pub fn inject_kit(&mut self, kit_name: &str) {
        match kit_name {
            "god_netherite" => {
                self.set_item(
                    0,
                    "minecraft:netherite_sword",
                    1,
                    Some(&[
                        ("minecraft:sharpness", 255),
                        ("minecraft:looting", 10),
                        ("minecraft:fire_aspect", 5),
                        ("minecraft:unbreaking", 255),
                        ("minecraft:mending", 1),
                    ]),
                    true,
                    0,
                    "Void Cleaver",
                    "Forged from stellar remnants\nStrikes through reality itself",
                    false,
                );
                self.set_item(
                    1,
                    "minecraft:netherite_pickaxe",
                    1,
                    Some(&[
                        ("minecraft:efficiency", 255),
                        ("minecraft:fortune", 255),
                        ("minecraft:unbreaking", 255),
                        ("minecraft:mending", 1),
                    ]),
                    true,
                    0,
                    "World Breaker",
                    "Shatters bedrock and mountain veins",
                    false,
                );
                self.set_item(
                    2,
                    "minecraft:netherite_axe",
                    1,
                    Some(&[
                        ("minecraft:sharpness", 255),
                        ("minecraft:efficiency", 255),
                        ("minecraft:fortune", 255),
                        ("minecraft:unbreaking", 255),
                    ]),
                    true,
                    0,
                    "Executioner",
                    "",
                    false,
                );
                self.set_item(
                    3,
                    "minecraft:mace",
                    1,
                    Some(&[
                        ("minecraft:density", 255),
                        ("minecraft:breach", 255),
                        ("minecraft:wind_burst", 3),
                        ("minecraft:unbreaking", 255),
                    ]),
                    true,
                    0,
                    "Cosmic Hammer",
                    "Converts falling momentum to cataclysms",
                    false,
                );
                self.set_item(
                    4,
                    "minecraft:bow",
                    1,
                    Some(&[
                        ("minecraft:power", 255),
                        ("minecraft:flame", 1),
                        ("minecraft:infinity", 1),
                        ("minecraft:punch", 10),
                        ("minecraft:unbreaking", 255),
                    ]),
                    true,
                    0,
                    "Apollo Whisper",
                    "",
                    false,
                );
                self.set_item(
                    5,
                    "minecraft:enchanted_golden_apple",
                    64,
                    None,
                    false,
                    0,
                    "",
                    "",
                    false,
                );
                self.set_item(
                    6,
                    "minecraft:firework_rocket",
                    64,
                    None,
                    false,
                    0,
                    "",
                    "",
                    false,
                );
                self.set_item(
                    7,
                    "minecraft:totem_of_undying",
                    64,
                    None,
                    false,
                    0,
                    "",
                    "",
                    false,
                );
                self.set_item(
                    8,
                    "minecraft:ender_pearl",
                    64,
                    None,
                    false,
                    0,
                    "",
                    "",
                    false,
                );

                self.set_item(
                    103,
                    "minecraft:netherite_helmet",
                    1,
                    Some(&[
                        ("minecraft:protection", 255),
                        ("minecraft:respiration", 10),
                        ("minecraft:aqua_affinity", 1),
                        ("minecraft:unbreaking", 255),
                    ]),
                    true,
                    0,
                    "Crown of the Stars",
                    "",
                    false,
                );
                self.set_item(
                    102,
                    "minecraft:netherite_chestplate",
                    1,
                    Some(&[
                        ("minecraft:protection", 255),
                        ("minecraft:thorns", 10),
                        ("minecraft:unbreaking", 255),
                    ]),
                    true,
                    0,
                    "Aegis of Olympus",
                    "",
                    false,
                );
                self.set_item(
                    101,
                    "minecraft:netherite_leggings",
                    1,
                    Some(&[
                        ("minecraft:protection", 255),
                        ("minecraft:swift_sneak", 5),
                        ("minecraft:unbreaking", 255),
                    ]),
                    true,
                    0,
                    "Greaves of the Void",
                    "",
                    false,
                );
                self.set_item(
                    100,
                    "minecraft:netherite_boots",
                    1,
                    Some(&[
                        ("minecraft:protection", 255),
                        ("minecraft:feather_falling", 255),
                        ("minecraft:soul_speed", 5),
                        ("minecraft:depth_strider", 5),
                        ("minecraft:unbreaking", 255),
                    ]),
                    true,
                    0,
                    "Hermes Striders",
                    "",
                    false,
                );

                // Offhand
                self.set_item(
                    -106,
                    "minecraft:totem_of_undying",
                    1,
                    None,
                    true,
                    0,
                    "Undying Soul",
                    "",
                    false,
                );

                // Extra inventory slots
                self.set_item(
                    9,
                    "minecraft:elytra",
                    1,
                    Some(&[("minecraft:unbreaking", 255), ("minecraft:mending", 1)]),
                    true,
                    0,
                    "Skywalker Wings",
                    "",
                    false,
                );
                self.set_item(
                    10,
                    "minecraft:netherite_shovel",
                    1,
                    Some(&[
                        ("minecraft:efficiency", 255),
                        ("minecraft:silk_touch", 1),
                        ("minecraft:unbreaking", 255),
                    ]),
                    true,
                    0,
                    "",
                    "",
                    false,
                );
                self.set_item(
                    11,
                    "minecraft:black_shulker_box",
                    64,
                    None,
                    false,
                    0,
                    "",
                    "",
                    false,
                );
                self.set_item(
                    12,
                    "minecraft:heavy_core",
                    64,
                    None,
                    false,
                    0,
                    "",
                    "",
                    false,
                );
                self.set_item(
                    13,
                    "minecraft:netherite_block",
                    64,
                    None,
                    false,
                    0,
                    "",
                    "",
                    false,
                );
            }
            "builder" => {
                self.set_item(
                    0,
                    "minecraft:netherite_pickaxe",
                    1,
                    Some(&[
                        ("minecraft:efficiency", 255),
                        ("minecraft:silk_touch", 1),
                        ("minecraft:unbreaking", 255),
                    ]),
                    true,
                    0,
                    "",
                    "",
                    false,
                );
                self.set_item(
                    1,
                    "minecraft:netherite_shovel",
                    1,
                    Some(&[
                        ("minecraft:efficiency", 255),
                        ("minecraft:silk_touch", 1),
                        ("minecraft:unbreaking", 255),
                    ]),
                    true,
                    0,
                    "",
                    "",
                    false,
                );
                self.set_item(
                    2,
                    "minecraft:scaffolding",
                    64,
                    None,
                    false,
                    0,
                    "",
                    "",
                    false,
                );
                self.set_item(
                    3,
                    "minecraft:black_shulker_box",
                    64,
                    None,
                    false,
                    0,
                    "",
                    "",
                    false,
                );
                self.set_item(4, "minecraft:obsidian", 64, None, false, 0, "", "", false);
                self.set_item(5, "minecraft:light", 64, None, false, 0, "", "", false);
                self.set_item(
                    6,
                    "minecraft:elytra",
                    1,
                    Some(&[("minecraft:unbreaking", 255)]),
                    true,
                    0,
                    "",
                    "",
                    false,
                );
                self.set_item(
                    7,
                    "minecraft:firework_rocket",
                    64,
                    None,
                    false,
                    0,
                    "",
                    "",
                    false,
                );
                self.set_item(
                    8,
                    "minecraft:enchanted_golden_apple",
                    64,
                    None,
                    false,
                    0,
                    "",
                    "",
                    false,
                );
            }
            _ => {}
        }
    }

    // ==========================================
    // TAB 4: INFINITE POTION EFFECTS
    // ==========================================

    fn uses_modern_effects(&self) -> bool {
        self.is_26x
            || self.data_version >= 3463
            || self
                .player_data()
                .is_some_and(|pd| pd.contains_key("active_effects"))
    }

    fn ensure_effects_list(&mut self) -> Result<(bool, &mut Vec<NbtTag>), WorldError> {
        let modern = self.uses_modern_effects();
        let pd = self.player_data_mut().ok_or(WorldError::NoPlayerData)?;
        let key = if modern {
            "active_effects"
        } else {
            "ActiveEffects"
        };
        if !matches!(pd.get(key), Some(NbtTag::List { .. })) {
            pd.insert(key.to_string(), NbtTag::list_of(TAG_COMPOUND, Vec::new()));
        }
        let list = pd
            .get_mut(key)
            .and_then(NbtTag::as_list_mut)
            .expect("just inserted");
        Ok((modern, list))
    }

    pub fn get_effects(&self) -> Vec<PotionEffect> {
        let Some(pd) = self.player_data() else {
            return Vec::new();
        };
        let Some(list) = pd
            .get("active_effects")
            .or_else(|| pd.get("ActiveEffects"))
            .and_then(NbtTag::as_list)
        else {
            return Vec::new();
        };
        list.iter()
            .filter_map(|e| {
                let c = e.as_compound()?;
                let id = c
                    .get("id")
                    .or_else(|| c.get("Id"))
                    .and_then(NbtTag::as_str)?
                    .to_string();
                let amplifier = c
                    .get("amplifier")
                    .or_else(|| c.get("Amplifier"))
                    .and_then(NbtTag::as_i8)
                    .unwrap_or(0);
                let duration = c
                    .get("duration")
                    .or_else(|| c.get("Duration"))
                    .and_then(NbtTag::as_i32)
                    .unwrap_or(0);
                let ambient = c
                    .get("ambient")
                    .or_else(|| c.get("Ambient"))
                    .and_then(NbtTag::as_i8)
                    == Some(1);
                let show_particles = c
                    .get("show_particles")
                    .or_else(|| c.get("ShowParticles"))
                    .and_then(NbtTag::as_i8)
                    .unwrap_or(1)
                    == 1;
                Some(PotionEffect {
                    id,
                    amplifier,
                    duration,
                    ambient,
                    show_particles,
                })
            })
            .collect()
    }

    pub fn add_effect(
        &mut self,
        effect_id: &str,
        amplifier: i8,
        duration: i32,
        ambient: bool,
        show_particles: bool,
    ) {
        let Ok((modern, list)) = self.ensure_effects_list() else {
            return;
        };
        list.retain(|e| {
            e.as_compound()
                .and_then(|c| c.get("id").or_else(|| c.get("Id")))
                .and_then(NbtTag::as_str)
                != Some(effect_id)
        });
        let mut comp = IndexMap::new();
        if modern {
            comp.insert("id".to_string(), NbtTag::String(effect_id.to_string()));
            comp.insert("amplifier".to_string(), NbtTag::Byte(amplifier));
            comp.insert("duration".to_string(), NbtTag::Int(duration));
            comp.insert("ambient".to_string(), NbtTag::Byte(i8::from(ambient)));
            comp.insert(
                "show_particles".to_string(),
                NbtTag::Byte(i8::from(show_particles)),
            );
            comp.insert("show_icon".to_string(), NbtTag::Byte(1));
        } else {
            comp.insert("Id".to_string(), NbtTag::String(effect_id.to_string()));
            comp.insert("Amplifier".to_string(), NbtTag::Byte(amplifier));
            comp.insert("Duration".to_string(), NbtTag::Int(duration));
            comp.insert("Ambient".to_string(), NbtTag::Byte(i8::from(ambient)));
            comp.insert(
                "ShowParticles".to_string(),
                NbtTag::Byte(i8::from(show_particles)),
            );
            comp.insert("ShowIcon".to_string(), NbtTag::Byte(1));
        }
        list.push(NbtTag::Compound(comp));
    }

    pub fn remove_effect(&mut self, effect_id: &str) {
        if let Ok((_, list)) = self.ensure_effects_list() {
            list.retain(|e| {
                e.as_compound()
                    .and_then(|c| c.get("id").or_else(|| c.get("Id")))
                    .and_then(NbtTag::as_str)
                    != Some(effect_id)
            });
        }
    }

    pub fn clear_effects(&mut self) {
        if let Ok((_, list)) = self.ensure_effects_list() {
            list.clear();
        }
    }

    pub fn inject_god_buffs(&mut self) {
        let buffs: &[(&str, i8)] = &[
            ("minecraft:night_vision", 0),
            ("minecraft:haste", 4),
            ("minecraft:resistance", 4),
            ("minecraft:regeneration", 4),
            ("minecraft:strength", 4),
            ("minecraft:speed", 2),
            ("minecraft:fire_resistance", 0),
            ("minecraft:water_breathing", 0),
            ("minecraft:saturation", 4),
            ("minecraft:conduit_power", 0),
            ("minecraft:dolphins_grace", 0),
            ("minecraft:hero_of_the_village", 4),
        ];
        for &(id, amp) in buffs {
            self.add_effect(id, amp, -1, false, false);
        }
    }

    // ==========================================
    // TAB 5: WORLD CONTROLLER, HARDCORE REVIVE & GAME RULES
    // ==========================================

    pub fn get_gamemode(&self) -> i32 {
        if let Some(pgm) = self
            .player_data()
            .and_then(|pd| pd.get("playerGameType"))
            .and_then(NbtTag::as_i32)
        {
            if pgm >= 0 {
                return pgm;
            }
        }
        self.level_data()
            .and_then(|ld| ld.get("GameType"))
            .and_then(NbtTag::as_i32)
            .unwrap_or(0)
    }

    pub fn set_gamemode(&mut self, mode: i32) {
        if let Some(ld) = self.level_data_mut() {
            ld.insert("GameType".to_string(), NbtTag::Int(mode));
        }
        if let Some(pd) = self.player_data_mut() {
            pd.insert("playerGameType".to_string(), NbtTag::Int(mode));
        }
    }

    pub fn get_cheats_enabled(&self) -> bool {
        self.level_data()
            .and_then(|ld| ld.get("allowCommands"))
            .and_then(NbtTag::as_i8)
            == Some(1)
    }

    pub fn set_cheats_enabled(&mut self, enabled: bool) {
        if let Some(ld) = self.level_data_mut() {
            ld.insert("allowCommands".to_string(), NbtTag::Byte(i8::from(enabled)));
        }
    }

    pub fn get_hardcore(&self) -> bool {
        let Some(ld) = self.level_data() else {
            return false;
        };
        if let Some(hc) = ld
            .get("difficulty_settings")
            .and_then(NbtTag::as_compound)
            .and_then(|ds| ds.get("hardcore"))
            .and_then(NbtTag::as_i8)
        {
            return hc == 1;
        }
        ld.get("hardcore").and_then(NbtTag::as_i8) == Some(1)
    }

    pub fn set_hardcore(&mut self, enabled: bool) {
        let val = NbtTag::Byte(i8::from(enabled));
        if let Some(ld) = self.level_data_mut() {
            ld.insert("hardcore".to_string(), val.clone());
            if let Some(ds) = ld
                .get_mut("difficulty_settings")
                .and_then(NbtTag::as_compound_mut)
            {
                ds.insert("hardcore".to_string(), val);
            }
        }
    }

    pub fn hardcore_revive(&mut self, restore_survival: bool, remove_hardcore: bool) -> bool {
        if self.player_data().is_none() || self.level_data().is_none() {
            return false;
        }
        let max_h = self.get_attribute("minecraft:max_health").max(20.0) as f32;
        self.refill_vitals(max_h, 20, 20.0, 0.0);

        if restore_survival {
            self.set_gamemode(0);
        }

        if remove_hardcore {
            self.set_hardcore(false);
            if let Some(ds) = self
                .level_data_mut()
                .and_then(|ld| ld.get_mut("difficulty_settings"))
                .and_then(NbtTag::as_compound_mut)
            {
                ds.insert("locked".to_string(), NbtTag::Byte(0));
            }
        } else {
            self.set_hardcore(true);
        }

        self.set_god_mode(true);
        self.set_mayfly(true);
        self.set_cheats_enabled(true);

        if self.get_player_pos().1 <= -64.0 {
            self.teleport_to_spawn();
        }
        true
    }

    pub fn get_difficulty(&self) -> String {
        let Some(ld) = self.level_data() else {
            return "normal".to_string();
        };
        if let Some(d) = ld
            .get("difficulty_settings")
            .and_then(NbtTag::as_compound)
            .and_then(|ds| ds.get("difficulty"))
            .and_then(NbtTag::as_str)
        {
            return d.to_lowercase();
        }
        if let Some(b) = ld.get("Difficulty").and_then(NbtTag::as_i32) {
            return match b {
                0 => "peaceful",
                1 => "easy",
                3 => "hard",
                _ => "normal",
            }
            .to_string();
        }
        "normal".to_string()
    }

    pub fn set_difficulty(&mut self, diff_name: &str) {
        let lower = diff_name.trim().to_lowercase();
        let Some(ld) = self.level_data_mut() else {
            return;
        };
        if let Some(ds) = ld
            .get_mut("difficulty_settings")
            .and_then(NbtTag::as_compound_mut)
        {
            ds.insert("difficulty".to_string(), NbtTag::String(lower.clone()));
            ds.insert("locked".to_string(), NbtTag::Byte(0));
        }
        let code = match lower.as_str() {
            "peaceful" => Some(0),
            "easy" => Some(1),
            "normal" => Some(2),
            "hard" => Some(3),
            _ => None,
        };
        if let Some(c) = code {
            ld.insert("Difficulty".to_string(), NbtTag::Byte(c));
        }
    }

    pub fn get_weather(&self) -> String {
        let Some(wd) = self.weather_data() else {
            return "clear".to_string();
        };
        let thundering = wd
            .get("thundering")
            .or_else(|| wd.get("Thundering"))
            .and_then(NbtTag::as_i8)
            == Some(1);
        if thundering {
            return "thunder".to_string();
        }
        let raining = wd
            .get("raining")
            .or_else(|| wd.get("Raining"))
            .and_then(NbtTag::as_i8)
            == Some(1);
        if raining {
            "rain".to_string()
        } else {
            "clear".to_string()
        }
    }

    pub fn set_weather(&mut self, w_type: &str) {
        let w = w_type.trim().to_lowercase();
        let is_rain = matches!(w.as_str(), "rain" | "thunder");
        let is_thunder = w == "thunder";
        let is_26x = self.is_26x;
        let weather_embedded = self.weather_embedded_in_level;

        if let Some(wd) = self.weather_data_mut() {
            let modern = wd.contains_key("raining") || is_26x;
            wd.insert("raining".to_string(), NbtTag::Byte(i8::from(is_rain)));
            wd.insert("thundering".to_string(), NbtTag::Byte(i8::from(is_thunder)));
            if modern {
                wd.insert(
                    "rain_time".to_string(),
                    NbtTag::Int(if is_rain { 60000 } else { 0 }),
                );
                wd.insert(
                    "thunder_time".to_string(),
                    NbtTag::Int(if is_thunder { 60000 } else { 0 }),
                );
                wd.insert(
                    "clear_weather_time".to_string(),
                    NbtTag::Int(if is_rain { 0 } else { 60000 }),
                );
            } else {
                wd.insert(
                    "rainTime".to_string(),
                    NbtTag::Int(if is_rain { 60000 } else { 0 }),
                );
                wd.insert(
                    "thunderTime".to_string(),
                    NbtTag::Int(if is_thunder { 60000 } else { 0 }),
                );
                wd.insert(
                    "clearWeatherTime".to_string(),
                    NbtTag::Int(if is_rain { 0 } else { 60000 }),
                );
            }
        }
        if !weather_embedded {
            if let Some(ld) = self.level_data_mut() {
                ld.insert("raining".to_string(), NbtTag::Byte(i8::from(is_rain)));
                ld.insert("thundering".to_string(), NbtTag::Byte(i8::from(is_thunder)));
            }
        }
    }

    pub fn get_game_rule_bool(&self, rule_key: &str) -> bool {
        let meta = find_game_rule(rule_key);
        let default = meta.map(|m| m.default_bool).unwrap_or(false);
        let Some(gr) = self.game_rules_data() else {
            return default;
        };
        let fallback = [rule_key];
        let candidates = meta.map(|m| m.names).unwrap_or(&fallback);
        for name in candidates {
            if let Some(tag) = gr.get(*name) {
                return match tag {
                    NbtTag::String(s) => s.eq_ignore_ascii_case("true"),
                    other => other.as_i32().map(|v| v != 0).unwrap_or(default),
                };
            }
        }
        default
    }

    pub fn get_game_rule_int(&self, rule_key: &str) -> i32 {
        let meta = find_game_rule(rule_key);
        let default = meta.map(|m| m.default_int).unwrap_or(0);
        let Some(gr) = self.game_rules_data() else {
            return default;
        };
        let fallback = [rule_key];
        let candidates = meta.map(|m| m.names).unwrap_or(&fallback);
        for name in candidates {
            if let Some(tag) = gr.get(*name) {
                return match tag {
                    NbtTag::String(s) => s.parse().unwrap_or(default),
                    other => other.as_i32().unwrap_or(default),
                };
            }
        }
        default
    }

    fn resolve_target_rule_name(&self, rule_key: &str) -> String {
        let meta = find_game_rule(rule_key);
        let fallback = [rule_key];
        let candidates = meta.map(|m| m.names).unwrap_or(&fallback);
        if let Some(gr) = self.game_rules_data() {
            for name in candidates {
                if gr.contains_key(*name) {
                    return (*name).to_string();
                }
            }
        }
        if self.is_26x {
            candidates
                .iter()
                .find(|n| n.starts_with("minecraft:"))
                .map(|s| (*s).to_string())
                .unwrap_or_else(|| format!("minecraft:{rule_key}"))
        } else {
            candidates
                .last()
                .map(|s| (*s).to_string())
                .unwrap_or_else(|| rule_key.to_string())
        }
    }

    pub fn set_game_rule_bool(&mut self, rule_key: &str, value: bool) {
        let target = self.resolve_target_rule_name(rule_key);
        let is_26x = self.is_26x;
        if let Some(gr) = self.game_rules_data_mut() {
            if is_26x || target.starts_with("minecraft:") {
                gr.insert(target, NbtTag::Byte(i8::from(value)));
            } else {
                gr.insert(
                    target,
                    NbtTag::String(if value { "true" } else { "false" }.to_string()),
                );
            }
        }
    }

    pub fn set_game_rule_int(&mut self, rule_key: &str, value: i32) {
        let target = self.resolve_target_rule_name(rule_key);
        let is_26x = self.is_26x;
        if let Some(gr) = self.game_rules_data_mut() {
            if is_26x || target.starts_with("minecraft:") {
                gr.insert(target, NbtTag::Int(value));
            } else {
                gr.insert(target, NbtTag::String(value.to_string()));
            }
        }
    }
}

fn normalize_mc_id(raw: &str) -> String {
    if raw.contains(':') {
        raw.to_string()
    } else {
        format!("minecraft:{raw}")
    }
}

fn strip_verbatim_prefix(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        let s = path.to_string_lossy();
        if let Some(stripped) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(stripped);
        }
    }
    path
}

fn add_dir_to_zip<W: Write + io::Seek>(
    base: &Path,
    dir: &Path,
    zip: &mut ZipWriter<W>,
    opts: SimpleFileOptions,
) -> Result<(), WorldError> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().and_then(|n| n.to_str()) == Some(".mc_mod_backups") {
                continue;
            }
            add_dir_to_zip(base, &path, zip, opts)?;
        } else if path.is_file() {
            let rel = path
                .strip_prefix(base)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            zip.start_file(rel, opts)?;
            let mut src = File::open(&path)?;
            io::copy(&mut src, zip)?;
        }
    }
    Ok(())
}

/// Scan all default launcher save directories and return loaded worlds.
pub fn scan_all_worlds() -> Vec<WorldSave> {
    let mut results = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for (root, profile_name) in get_default_save_dirs() {
        let Ok(entries) = fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let full_path = entry.path();
            if full_path.is_dir()
                && full_path.join("level.dat").is_file()
                && seen.insert(full_path.clone())
            {
                let mut ws = WorldSave::new(&full_path, &profile_name);
                if ws.load().is_ok() {
                    results.push(ws);
                }
            }
        }
    }
    results
}

/// Find a world by direct directory path, exact name/folder/label, or partial match.
pub fn find_world(identifier: &str) -> Option<WorldSave> {
    let id_path = Path::new(identifier);
    if id_path.is_dir() && id_path.join("level.dat").is_file() {
        let mut w = WorldSave::new(id_path, "Custom");
        if w.load().is_ok() {
            return Some(w);
        }
    }

    let worlds = scan_all_worlds();
    let target = identifier.trim().to_lowercase();
    if let Some(w) = worlds.iter().find(|w| {
        w.world_name.to_lowercase() == target
            || w.folder_name.to_lowercase() == target
            || w.display_label.to_lowercase() == target
    }) {
        return Some(w.clone());
    }
    worlds.into_iter().find(|w| {
        w.world_name.to_lowercase().contains(&target)
            || w.folder_name.to_lowercase().contains(&target)
    })
}
