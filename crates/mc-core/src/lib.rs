//! `mc-core` — Lossless NBT engine, Minecraft 26.x / 1.21 catalog, and world save controller.

pub mod catalog;
pub mod nbt;
pub mod world;

pub use catalog::{
    find_attribute, find_game_rule, find_item_preset, search_items, AttributeMeta, EnchantmentMeta,
    GameRuleMeta, ItemEntry, ItemPreset, PotionMeta, ATTRIBUTES, ENCHANTMENTS, GAME_RULES,
    ITEMS_CATALOG, ITEM_PRESETS, POTIONS,
};
pub use nbt::{
    get_compound_path, set_compound_path, NbtError, NbtFile, NbtTag, TAG_BYTE, TAG_BYTE_ARRAY,
    TAG_COMPOUND, TAG_DOUBLE, TAG_END, TAG_FLOAT, TAG_INT, TAG_INT_ARRAY, TAG_LIST, TAG_LONG,
    TAG_LONG_ARRAY, TAG_SHORT, TAG_STRING,
};
pub use world::{
    decode_mc_uuid, find_world, get_default_save_dirs, scan_all_worlds, BackupEntry, DeathLocation,
    InventoryItem, PotionEffect, Vitals, Waypoint, WorldError, WorldSave,
};

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::ZlibEncoder;
    use flate2::Compression;
    use indexmap::IndexMap;
    use std::fs;
    use std::io::Write;
    use tempfile::TempDir;
    use uuid::Uuid;

    #[test]
    fn test_nbt_all_primitive_tags_roundtrip() {
        let mut root = IndexMap::new();
        root.insert("byte".into(), NbtTag::Byte(120));
        root.insert("byte_neg".into(), NbtTag::Byte(-15));
        root.insert("short".into(), NbtTag::Short(32000));
        root.insert("int".into(), NbtTag::Int(2_000_000_000));
        root.insert("long".into(), NbtTag::Long(9_000_000_000_000_000_000));
        root.insert("float".into(), NbtTag::Float(std::f32::consts::PI));
        root.insert("double".into(), NbtTag::Double(std::f64::consts::E));
        root.insert("string".into(), NbtTag::String("Minecraft Mod Menu".into()));
        root.insert(
            "byte_array".into(),
            NbtTag::ByteArray(vec![0, 1, 2, 3, 255]),
        );
        root.insert("int_array".into(), NbtTag::IntArray(vec![10, -20, 30, -40]));
        root.insert(
            "long_array".into(),
            NbtTag::LongArray(vec![10_000_000_000, -20_000_000_000]),
        );

        let file = NbtFile::new(root, "TestRoot", true);
        let bytes = file.to_bytes(None).unwrap();
        let reloaded = NbtFile::load_bytes(&bytes).unwrap();

        assert_eq!(reloaded.name, "TestRoot");
        assert!(reloaded.compressed);
        assert_eq!(reloaded.root.get("byte"), Some(&NbtTag::Byte(120)));
        assert_eq!(reloaded.root.get("byte_neg"), Some(&NbtTag::Byte(-15)));
        assert_eq!(reloaded.root.get("short"), Some(&NbtTag::Short(32000)));
        assert_eq!(reloaded.root.get("int"), Some(&NbtTag::Int(2_000_000_000)));
        assert_eq!(
            reloaded.root.get("long"),
            Some(&NbtTag::Long(9_000_000_000_000_000_000))
        );
        assert!((reloaded.root["float"].as_f32().unwrap() - std::f32::consts::PI).abs() < 1e-5);
        assert!((reloaded.root["double"].as_f64().unwrap() - std::f64::consts::E).abs() < 1e-10);
        assert_eq!(reloaded.root["string"].as_str(), Some("Minecraft Mod Menu"));
        assert_eq!(
            reloaded.root.get("byte_array"),
            Some(&NbtTag::ByteArray(vec![0, 1, 2, 3, 255]))
        );
        assert_eq!(
            reloaded.root.get("int_array"),
            Some(&NbtTag::IntArray(vec![10, -20, 30, -40]))
        );
        assert_eq!(
            reloaded.root.get("long_array"),
            Some(&NbtTag::LongArray(vec![10_000_000_000, -20_000_000_000]))
        );
    }

    #[test]
    fn test_nbt_nested_compounds_and_zlib() {
        let mut root = IndexMap::new();
        let mut sub = IndexMap::new();
        sub.insert("level".into(), NbtTag::Int(255));
        sub.insert("active".into(), NbtTag::Byte(1));
        root.insert("sub_compound".into(), NbtTag::Compound(sub));
        root.insert(
            "strings".into(),
            NbtTag::list_of(
                TAG_STRING,
                vec![
                    NbtTag::String("alpha".into()),
                    NbtTag::String("beta".into()),
                ],
            ),
        );
        root.insert("empty".into(), NbtTag::list_of(TAG_END, vec![]));

        let file = NbtFile::new(root, "", false);
        let raw = file.to_bytes(Some(false)).unwrap();
        let reloaded = NbtFile::load_bytes(&raw).unwrap();
        assert!(!reloaded.compressed);
        assert_eq!(
            reloaded
                .get_path("sub_compound/level")
                .and_then(NbtTag::as_i32),
            Some(255)
        );
        assert_eq!(
            reloaded
                .get_path("sub_compound/active")
                .and_then(NbtTag::as_i8),
            Some(1)
        );
        assert_eq!(reloaded.root["empty"].as_list().unwrap().len(), 0);

        // Also test zlib stream detection
        let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&raw).unwrap();
        let zbytes = enc.finish().unwrap();
        let zreloaded = NbtFile::load_bytes(&zbytes).unwrap();
        assert!(zreloaded.compressed);
        assert_eq!(
            zreloaded
                .get_path("sub_compound/level")
                .and_then(NbtTag::as_i32),
            Some(255)
        );
    }

    #[test]
    fn test_nbt_path_navigation() {
        let mut file = NbtFile::default();
        file.set_path("Data/Player/abilities/mayfly", NbtTag::Byte(1));
        assert_eq!(
            file.get_path("Data/Player/abilities/mayfly"),
            Some(&NbtTag::Byte(1))
        );
        assert_eq!(file.get_path("Data/Player/abilities/nonexistent"), None);
    }

    #[test]
    fn test_nbt_tag_equality() {
        let mut c1 = IndexMap::new();
        c1.insert("x".into(), NbtTag::Int(10));
        c1.insert("y".into(), NbtTag::String("test".into()));
        let mut c2 = c1.clone();
        let mut c3 = IndexMap::new();
        c3.insert("x".into(), NbtTag::Int(20));

        assert_eq!(NbtTag::Compound(c1), NbtTag::Compound(c2.clone()));
        c2.insert("x".into(), NbtTag::Int(99));
        assert_ne!(NbtTag::Compound(c2), NbtTag::Compound(c3));
    }

    #[test]
    fn test_catalog_completeness() {
        assert_eq!(ATTRIBUTES.len(), 16);
        assert_eq!(ENCHANTMENTS.len(), 40);
        assert_eq!(POTIONS.len(), 17);
        assert_eq!(GAME_RULES.len(), 17);
        assert_eq!(ITEMS_CATALOG.len(), 54);
        assert_eq!(ITEM_PRESETS.len(), 5);

        let swords = search_items("sword");
        assert!(swords.iter().any(|i| i.id == "minecraft:netherite_sword"));
        assert!(swords.iter().any(|i| i.id == "minecraft:diamond_sword"));

        let maces = search_items("mace");
        assert!(maces.iter().any(|i| i.id == "minecraft:mace"));

        assert!(find_attribute("minecraft:gravity").is_some());
        assert!(find_game_rule("do_daylight_cycle")
            .unwrap()
            .names
            .contains(&"minecraft:advance_time"));
        assert!(find_game_rule("do_weather_cycle")
            .unwrap()
            .names
            .contains(&"minecraft:advance_weather"));
        assert!(find_game_rule("do_insomnia")
            .unwrap()
            .names
            .contains(&"minecraft:spawn_phantoms"));
    }

    fn build_synthetic_26x_world() -> (TempDir, String) {
        let dir = TempDir::new().unwrap();
        let players_dir = dir.path().join("players").join("data");
        let mc_data_dir = dir.path().join("data").join("minecraft");
        fs::create_dir_all(&players_dir).unwrap();
        fs::create_dir_all(&mc_data_dir).unwrap();

        let target_uuid = "11111111-2222-3333-4444-555555555555";
        let ub = Uuid::parse_str(target_uuid).unwrap().into_bytes();
        let u_ints = vec![
            i32::from_be_bytes([ub[0], ub[1], ub[2], ub[3]]),
            i32::from_be_bytes([ub[4], ub[5], ub[6], ub[7]]),
            i32::from_be_bytes([ub[8], ub[9], ub[10], ub[11]]),
            i32::from_be_bytes([ub[12], ub[13], ub[14], ub[15]]),
        ];

        let mut level_data = IndexMap::new();
        level_data.insert("LevelName".into(), NbtTag::String("Test Realm".into()));
        level_data.insert("DataVersion".into(), NbtTag::Int(5023));
        level_data.insert("GameType".into(), NbtTag::Int(0));
        level_data.insert("allowCommands".into(), NbtTag::Byte(0));
        level_data.insert("singleplayer_uuid".into(), NbtTag::IntArray(u_ints));

        let mut diff = IndexMap::new();
        diff.insert("difficulty".into(), NbtTag::String("hard".into()));
        diff.insert("hardcore".into(), NbtTag::Byte(0));
        diff.insert("locked".into(), NbtTag::Byte(1));
        level_data.insert("difficulty_settings".into(), NbtTag::Compound(diff));

        let mut spawn = IndexMap::new();
        spawn.insert("pos".into(), NbtTag::IntArray(vec![100, 70, -200]));
        spawn.insert(
            "dimension".into(),
            NbtTag::String("minecraft:overworld".into()),
        );
        level_data.insert("spawn".into(), NbtTag::Compound(spawn));

        let mut level_root = IndexMap::new();
        level_root.insert("Data".into(), NbtTag::Compound(level_data));
        NbtFile::new(level_root, "", true)
            .save_path(&dir.path().join("level.dat"), Some(true))
            .unwrap();

        // Decoy player sorting alphabetically first
        let mut decoy = IndexMap::new();
        decoy.insert("Health".into(), NbtTag::Float(1.0));
        NbtFile::new(decoy, "", true)
            .save_path(
                &players_dir.join("00000000-0000-0000-0000-000000000000.dat"),
                Some(true),
            )
            .unwrap();

        // Target player
        let mut player = IndexMap::new();
        player.insert("Health".into(), NbtTag::Float(10.0));
        player.insert("foodLevel".into(), NbtTag::Int(14));
        player.insert("foodSaturationLevel".into(), NbtTag::Float(5.0));
        player.insert("AbsorptionAmount".into(), NbtTag::Float(0.0));
        player.insert("XpLevel".into(), NbtTag::Int(5));
        player.insert("Invulnerable".into(), NbtTag::Byte(0));
        player.insert(
            "Pos".into(),
            NbtTag::list_of(
                TAG_DOUBLE,
                vec![
                    NbtTag::Double(105.5),
                    NbtTag::Double(71.0),
                    NbtTag::Double(-195.5),
                ],
            ),
        );
        player.insert("fall_distance".into(), NbtTag::Double(45.5));

        let mut ab = IndexMap::new();
        ab.insert("invulnerable".into(), NbtTag::Byte(0));
        ab.insert("mayfly".into(), NbtTag::Byte(0));
        ab.insert("flying".into(), NbtTag::Byte(0));
        ab.insert("instabuild".into(), NbtTag::Byte(0));
        player.insert("abilities".into(), NbtTag::Compound(ab));

        let mut ldl = IndexMap::new();
        ldl.insert("pos".into(), NbtTag::IntArray(vec![50, 64, 1800]));
        ldl.insert(
            "dimension".into(),
            NbtTag::String("minecraft:overworld".into()),
        );
        player.insert("LastDeathLocation".into(), NbtTag::Compound(ldl));

        player.insert("attributes".into(), NbtTag::list_of(TAG_COMPOUND, vec![]));
        player.insert("Inventory".into(), NbtTag::list_of(TAG_COMPOUND, vec![]));
        player.insert("EnderItems".into(), NbtTag::list_of(TAG_COMPOUND, vec![]));
        player.insert(
            "active_effects".into(),
            NbtTag::list_of(TAG_COMPOUND, vec![]),
        );

        NbtFile::new(player, "", true)
            .save_path(&players_dir.join(format!("{target_uuid}.dat")), Some(true))
            .unwrap();

        // game_rules.dat
        let mut gr = IndexMap::new();
        gr.insert("minecraft:keep_inventory".into(), NbtTag::Byte(0));
        gr.insert("minecraft:mob_griefing".into(), NbtTag::Byte(1));
        gr.insert("minecraft:advance_time".into(), NbtTag::Byte(1));
        gr.insert("minecraft:advance_weather".into(), NbtTag::Byte(1));
        gr.insert("minecraft:spawn_phantoms".into(), NbtTag::Byte(1));
        let mut gr_root = IndexMap::new();
        gr_root.insert("data".into(), NbtTag::Compound(gr));
        NbtFile::new(gr_root, "", true)
            .save_path(&mc_data_dir.join("game_rules.dat"), Some(true))
            .unwrap();

        // weather.dat
        let mut wd = IndexMap::new();
        wd.insert("raining".into(), NbtTag::Byte(0));
        wd.insert("thundering".into(), NbtTag::Byte(0));
        wd.insert("rain_time".into(), NbtTag::Int(0));
        let mut wd_root = IndexMap::new();
        wd_root.insert("data".into(), NbtTag::Compound(wd));
        NbtFile::new(wd_root, "", true)
            .save_path(&mc_data_dir.join("weather.dat"), Some(true))
            .unwrap();

        (dir, target_uuid.to_string())
    }

    #[test]
    fn test_26x_uuid_resolution_and_hacks() {
        let (dir, target_uuid) = build_synthetic_26x_world();
        let mut w = WorldSave::new(dir.path(), "Vanilla");
        w.load().unwrap();

        assert!(w.is_26x);
        assert!(w
            .player_path
            .as_ref()
            .unwrap()
            .ends_with(format!("{target_uuid}.dat")));

        w.set_god_mode(true);
        w.set_mayfly(true);
        assert!(w.get_god_mode());
        assert!(w.get_mayfly());

        w.refill_vitals(200.0, 20, 20.0, 40.0);
        let v = w.get_vitals();
        assert_eq!(v.health, 200.0);
        assert_eq!(v.food, 20);
        assert_eq!(v.absorption, 40.0);
        assert_eq!(
            w.player_data().unwrap()["fall_distance"].as_f64(),
            Some(0.0)
        );

        w.set_xp_level(100);
        assert_eq!(w.get_vitals().xp_level, 100);

        assert!(w.teleport_to_last_death());
        let pos = w.get_player_pos();
        assert_eq!(pos, (50.5, 65.0, 1800.5));
    }

    #[test]
    fn test_26x_attributes_items_potions_and_rules() {
        let (dir, _) = build_synthetic_26x_world();
        let mut w = WorldSave::new(dir.path(), "Vanilla");
        w.load().unwrap();

        // Attributes
        w.set_attribute("minecraft:movement_speed", 0.35);
        w.set_attribute("minecraft:attack_damage", 500.0);
        w.set_attribute("minecraft:scale", 2.5);
        assert!((w.get_attribute("minecraft:movement_speed") - 0.35).abs() < 1e-6);
        assert_eq!(w.get_attribute("minecraft:attack_damage"), 500.0);
        assert_eq!(w.get_attribute("minecraft:scale"), 2.5);

        // Kit + Ender Chest + Repair
        w.inject_kit("god_netherite");
        let items = w.get_items(false);
        assert!(items.len() >= 15);
        let sword = items.iter().find(|i| i.slot == 0).unwrap();
        assert_eq!(sword.id, "minecraft:netherite_sword");
        assert!(sword.unbreakable);
        assert_eq!(sword.enchantments.get("minecraft:sharpness"), Some(&255));
        assert_eq!(sword.custom_name, r#"{"text":"Void Cleaver"}"#);
        assert_eq!(sword.lore.len(), 2);

        w.set_item(
            0,
            "minecraft:elytra",
            1,
            Some(&[("minecraft:unbreaking", 255), ("minecraft:mending", 1)]),
            true,
            0,
            "Skywalker",
            "Wings of the Void\nFlies forever",
            true,
        );
        let ender = w.get_items(true);
        assert_eq!(ender.len(), 1);
        assert_eq!(ender[0].lore.len(), 2);

        w.set_item(
            5,
            "minecraft:diamond_pickaxe",
            1,
            None,
            false,
            150,
            "",
            "",
            false,
        );
        assert_eq!(w.repair_all_items(), 1);

        // Potions
        w.inject_god_buffs();
        let effects = w.get_effects();
        assert_eq!(effects.len(), 12);
        let haste = effects.iter().find(|e| e.id == "minecraft:haste").unwrap();
        assert_eq!(haste.amplifier, 4);
        assert_eq!(haste.duration, -1);
        assert!(!haste.show_particles);

        // Weather
        w.set_weather("rain");
        assert_eq!(w.get_weather(), "rain");
        w.set_weather("thunder");
        assert_eq!(w.get_weather(), "thunder");
        w.set_weather("clear");
        assert_eq!(w.get_weather(), "clear");

        // Gamerules + Cheats + Save/Reload + Backups
        w.set_cheats_enabled(true);
        w.set_game_rule_bool("do_daylight_cycle", false);
        w.set_game_rule_bool("do_weather_cycle", false);
        w.set_game_rule_bool("do_insomnia", false);
        w.save_all().unwrap();

        let backups = w.list_backups();
        assert!(!backups.is_empty());

        let mut w2 = WorldSave::new(dir.path(), "Vanilla");
        w2.load().unwrap();
        assert!(w2.get_cheats_enabled());
        assert!(!w2.get_game_rule_bool("do_daylight_cycle"));
        assert!(!w2.get_game_rule_bool("do_weather_cycle"));
        assert!(!w2.get_game_rule_bool("do_insomnia"));
        assert_eq!(w2.get_items(false).len(), items.len());
    }

    #[test]
    fn test_hardcore_revive_waypoints_and_zip_export() {
        let (dir, _) = build_synthetic_26x_world();
        let mut w = WorldSave::new(dir.path(), "Vanilla");
        w.load().unwrap();

        w.set_hardcore(true);
        w.set_gamemode(3);
        w.player_data_mut()
            .unwrap()
            .insert("Health".into(), NbtTag::Float(0.0));
        assert!(w.hardcore_revive(true, true));
        assert_eq!(w.get_gamemode(), 0);
        assert!(w.get_vitals().health >= 20.0);
        assert!(w.get_god_mode());
        assert!(!w.get_hardcore());

        let wp = w
            .set_waypoint(
                "nether_fortress",
                100.0,
                64.0,
                -200.0,
                Some("minecraft:the_nether"),
            )
            .unwrap();
        assert_eq!(wp.name, "nether_fortress");
        assert!(w.teleport_to_waypoint("nether_fortress"));
        assert_eq!(w.get_player_pos(), (100.0, 64.0, -200.0));
        assert_eq!(w.get_player_dimension(), "minecraft:the_nether");
        assert!(w.delete_waypoint("nether_fortress").unwrap());

        let out_dir = TempDir::new().unwrap();
        let zip_path = out_dir.path().join("export.zip");
        w.export_world_zip(Some(&zip_path)).unwrap();
        assert!(zip_path.is_file());
        assert!(fs::metadata(&zip_path).unwrap().len() > 100);
    }

    #[test]
    fn test_legacy_1_20_support() {
        let dir = TempDir::new().unwrap();
        let pd_dir = dir.path().join("playerdata");
        fs::create_dir_all(&pd_dir).unwrap();

        let mut level_data = IndexMap::new();
        level_data.insert("LevelName".into(), NbtTag::String("Legacy 1.20".into()));
        level_data.insert("DataVersion".into(), NbtTag::Int(3460));
        level_data.insert("GameType".into(), NbtTag::Int(0));
        level_data.insert("SpawnX".into(), NbtTag::Int(10));
        level_data.insert("SpawnY".into(), NbtTag::Int(64));
        level_data.insert("SpawnZ".into(), NbtTag::Int(20));

        let mut gr = IndexMap::new();
        gr.insert("keepInventory".into(), NbtTag::String("false".into()));
        level_data.insert("GameRules".into(), NbtTag::Compound(gr));

        let mut level_root = IndexMap::new();
        level_root.insert("Data".into(), NbtTag::Compound(level_data));
        NbtFile::new(level_root, "", true)
            .save_path(&dir.path().join("level.dat"), Some(true))
            .unwrap();

        let mut player = IndexMap::new();
        player.insert("Health".into(), NbtTag::Float(20.0));
        player.insert("FallDistance".into(), NbtTag::Float(10.0));
        player.insert("Inventory".into(), NbtTag::list_of(TAG_COMPOUND, vec![]));
        player.insert(
            "ActiveEffects".into(),
            NbtTag::list_of(TAG_COMPOUND, vec![]),
        );
        NbtFile::new(player, "", true)
            .save_path(
                &pd_dir.join("99999999-8888-7777-6666-555555555555.dat"),
                Some(true),
            )
            .unwrap();

        let mut w = WorldSave::new(dir.path(), "Legacy");
        w.load().unwrap();
        assert!(!w.is_26x);

        w.set_item(
            0,
            "minecraft:diamond_sword",
            1,
            Some(&[("sharpness", 5)]),
            true,
            0,
            "Excalibur",
            "",
            false,
        );
        let items = w.get_items(false);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "minecraft:diamond_sword");
        assert!(items[0].unbreakable);
        assert_eq!(items[0].enchantments.get("minecraft:sharpness"), Some(&5));

        assert!(!w.get_game_rule_bool("keep_inventory"));
        w.set_game_rule_bool("keep_inventory", true);
        assert!(w.get_game_rule_bool("keep_inventory"));
        w.save_all().unwrap();
    }
}
