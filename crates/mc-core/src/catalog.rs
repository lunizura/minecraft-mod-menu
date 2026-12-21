//! Minecraft Item, Enchantment, Attribute, Potion, and GameRule Catalog.
//! Provides comprehensive presets and metadata for Minecraft 1.20+, 1.21, and 26.x.

#[derive(Debug, Clone, Copy)]
pub struct AttributeMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub default: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub desc: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct EnchantmentMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub max_vanilla: i32,
    pub category: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct PotionMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct GameRuleMeta {
    pub key: &'static str,
    pub names: &'static [&'static str],
    pub name: &'static str,
    pub desc: &'static str,
    pub default_bool: bool,
    pub default_int: i32,
    pub is_bool: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct ItemEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub cat: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct ItemPreset {
    pub key: &'static str,
    pub name: &'static str,
    pub short_label: &'static str,
    pub id: &'static str,
    pub count: i32,
    pub unbreakable: bool,
    pub custom_name: &'static str,
    pub lore: &'static str,
    pub enchantments: &'static [(&'static str, i32)],
}

pub const ATTRIBUTES: &[AttributeMeta] = &[
    AttributeMeta {
        id: "minecraft:max_health",
        name: "Max Health",
        default: 20.0,
        min: 1.0,
        max: 200.0,
        step: 2.0,
        desc: "Player maximum hearts (20.0 = 10 Hearts, 200.0 = 100 Hearts)",
    },
    AttributeMeta {
        id: "minecraft:movement_speed",
        name: "Movement Speed",
        default: 0.10,
        min: 0.05,
        max: 0.60,
        step: 0.02,
        desc: "Walking & sprinting velocity multiplier (0.10 = 1x, 0.50 = 5x)",
    },
    AttributeMeta {
        id: "minecraft:attack_damage",
        name: "Attack Damage",
        default: 1.0,
        min: 1.0,
        max: 500.0,
        step: 5.0,
        desc: "Bare fist and base melee strike strength (500.0 = One-Punch)",
    },
    AttributeMeta {
        id: "minecraft:attack_speed",
        name: "Attack Speed",
        default: 4.0,
        min: 1.0,
        max: 40.0,
        step: 1.0,
        desc: "Weapon attack cooldown recovery speed (40.0 = Spam-Click)",
    },
    AttributeMeta {
        id: "minecraft:block_interaction_range",
        name: "Block Reach Range",
        default: 4.5,
        min: 4.5,
        max: 32.0,
        step: 0.5,
        desc: "Distance in blocks for mining and block placement",
    },
    AttributeMeta {
        id: "minecraft:entity_interaction_range",
        name: "Entity Reach (Combat)",
        default: 3.0,
        min: 3.0,
        max: 24.0,
        step: 0.5,
        desc: "Distance in blocks for hitting and interacting with entities",
    },
    AttributeMeta {
        id: "minecraft:block_break_speed",
        name: "Mining Break Speed",
        default: 1.0,
        min: 1.0,
        max: 50.0,
        step: 1.0,
        desc: "Haste-like mining speed multiplier on all block types",
    },
    AttributeMeta {
        id: "minecraft:jump_strength",
        name: "Jump Strength",
        default: 0.42,
        min: 0.42,
        max: 2.5,
        step: 0.1,
        desc: "Vertical jump leap force (0.42 = 1.25 blocks, 2.0 = 15+ blocks)",
    },
    AttributeMeta {
        id: "minecraft:safe_fall_distance",
        name: "Safe Fall Distance",
        default: 3.0,
        min: 3.0,
        max: 1000.0,
        step: 10.0,
        desc: "Blocks fallen before taking fall damage (1000.0 = Immune)",
    },
    AttributeMeta {
        id: "minecraft:step_height",
        name: "Step Height",
        default: 0.6,
        min: 0.6,
        max: 3.0,
        step: 0.2,
        desc: "Blocks player walks up without jumping (1.0 = full blocks, 2.0 = fences)",
    },
    AttributeMeta {
        id: "minecraft:scale",
        name: "Player Scale",
        default: 1.0,
        min: 0.1,
        max: 8.0,
        step: 0.1,
        desc: "Player physical entity height and hitbox scale (0.2 = Ant, 4.0 = Titan)",
    },
    AttributeMeta {
        id: "minecraft:armor",
        name: "Innate Armor",
        default: 0.0,
        min: 0.0,
        max: 30.0,
        step: 2.0,
        desc: "Natural defense without wearing armor (30.0 = Full Netherite skin)",
    },
    AttributeMeta {
        id: "minecraft:armor_toughness",
        name: "Innate Armor Toughness",
        default: 0.0,
        min: 0.0,
        max: 30.0,
        step: 2.0,
        desc: "Mitigates heavy boss attacks from piercing armor",
    },
    AttributeMeta {
        id: "minecraft:luck",
        name: "Player Luck",
        default: 0.0,
        min: 0.0,
        max: 100.0,
        step: 5.0,
        desc: "Increases chance of high-tier loot from fishing and dungeon chests",
    },
    AttributeMeta {
        id: "minecraft:oxygen_bonus",
        name: "Oxygen Bonus",
        default: 0.0,
        min: 0.0,
        max: 100.0,
        step: 5.0,
        desc: "Extends underwater breath holding timer indefinitely",
    },
    AttributeMeta {
        id: "minecraft:gravity",
        name: "Gravity Force",
        default: 0.08,
        min: 0.005,
        max: 0.50,
        step: 0.01,
        desc: "Gravity downward acceleration (0.01 = Moon Low-G / Glide, 0.08 = Earth)",
    },
];

pub const ENCHANTMENTS: &[EnchantmentMeta] = &[
    EnchantmentMeta {
        id: "minecraft:sharpness",
        name: "Sharpness",
        max_vanilla: 5,
        category: "Weapon",
    },
    EnchantmentMeta {
        id: "minecraft:smite",
        name: "Smite",
        max_vanilla: 5,
        category: "Weapon",
    },
    EnchantmentMeta {
        id: "minecraft:bane_of_arthropods",
        name: "Bane of Arthropods",
        max_vanilla: 5,
        category: "Weapon",
    },
    EnchantmentMeta {
        id: "minecraft:knockback",
        name: "Knockback",
        max_vanilla: 2,
        category: "Weapon",
    },
    EnchantmentMeta {
        id: "minecraft:fire_aspect",
        name: "Fire Aspect",
        max_vanilla: 2,
        category: "Weapon",
    },
    EnchantmentMeta {
        id: "minecraft:looting",
        name: "Looting",
        max_vanilla: 3,
        category: "Weapon",
    },
    EnchantmentMeta {
        id: "minecraft:sweeping_edge",
        name: "Sweeping Edge",
        max_vanilla: 3,
        category: "Weapon",
    },
    EnchantmentMeta {
        id: "minecraft:unbreaking",
        name: "Unbreaking",
        max_vanilla: 3,
        category: "Universal",
    },
    EnchantmentMeta {
        id: "minecraft:mending",
        name: "Mending",
        max_vanilla: 1,
        category: "Universal",
    },
    EnchantmentMeta {
        id: "minecraft:efficiency",
        name: "Efficiency",
        max_vanilla: 5,
        category: "Tool",
    },
    EnchantmentMeta {
        id: "minecraft:silk_touch",
        name: "Silk Touch",
        max_vanilla: 1,
        category: "Tool",
    },
    EnchantmentMeta {
        id: "minecraft:fortune",
        name: "Fortune",
        max_vanilla: 3,
        category: "Tool",
    },
    EnchantmentMeta {
        id: "minecraft:power",
        name: "Power",
        max_vanilla: 5,
        category: "Bow",
    },
    EnchantmentMeta {
        id: "minecraft:punch",
        name: "Punch",
        max_vanilla: 2,
        category: "Bow",
    },
    EnchantmentMeta {
        id: "minecraft:flame",
        name: "Flame",
        max_vanilla: 1,
        category: "Bow",
    },
    EnchantmentMeta {
        id: "minecraft:infinity",
        name: "Infinity",
        max_vanilla: 1,
        category: "Bow",
    },
    EnchantmentMeta {
        id: "minecraft:luck_of_the_sea",
        name: "Luck of the Sea",
        max_vanilla: 3,
        category: "Tool",
    },
    EnchantmentMeta {
        id: "minecraft:lure",
        name: "Lure",
        max_vanilla: 3,
        category: "Tool",
    },
    EnchantmentMeta {
        id: "minecraft:protection",
        name: "Protection",
        max_vanilla: 4,
        category: "Armor",
    },
    EnchantmentMeta {
        id: "minecraft:fire_protection",
        name: "Fire Protection",
        max_vanilla: 4,
        category: "Armor",
    },
    EnchantmentMeta {
        id: "minecraft:feather_falling",
        name: "Feather Falling",
        max_vanilla: 4,
        category: "Armor",
    },
    EnchantmentMeta {
        id: "minecraft:blast_protection",
        name: "Blast Protection",
        max_vanilla: 4,
        category: "Armor",
    },
    EnchantmentMeta {
        id: "minecraft:projectile_protection",
        name: "Projectile Protection",
        max_vanilla: 4,
        category: "Armor",
    },
    EnchantmentMeta {
        id: "minecraft:respiration",
        name: "Respiration",
        max_vanilla: 3,
        category: "Armor",
    },
    EnchantmentMeta {
        id: "minecraft:aqua_affinity",
        name: "Aqua Affinity",
        max_vanilla: 1,
        category: "Armor",
    },
    EnchantmentMeta {
        id: "minecraft:thorns",
        name: "Thorns",
        max_vanilla: 3,
        category: "Armor",
    },
    EnchantmentMeta {
        id: "minecraft:depth_strider",
        name: "Depth Strider",
        max_vanilla: 3,
        category: "Armor",
    },
    EnchantmentMeta {
        id: "minecraft:frost_walker",
        name: "Frost Walker",
        max_vanilla: 2,
        category: "Armor",
    },
    EnchantmentMeta {
        id: "minecraft:soul_speed",
        name: "Soul Speed",
        max_vanilla: 3,
        category: "Armor",
    },
    EnchantmentMeta {
        id: "minecraft:swift_sneak",
        name: "Swift Sneak",
        max_vanilla: 3,
        category: "Armor",
    },
    EnchantmentMeta {
        id: "minecraft:loyalty",
        name: "Loyalty",
        max_vanilla: 3,
        category: "Trident",
    },
    EnchantmentMeta {
        id: "minecraft:impaling",
        name: "Impaling",
        max_vanilla: 5,
        category: "Trident",
    },
    EnchantmentMeta {
        id: "minecraft:riptide",
        name: "Riptide",
        max_vanilla: 3,
        category: "Trident",
    },
    EnchantmentMeta {
        id: "minecraft:channeling",
        name: "Channeling",
        max_vanilla: 1,
        category: "Trident",
    },
    EnchantmentMeta {
        id: "minecraft:multishot",
        name: "Multishot",
        max_vanilla: 1,
        category: "Crossbow",
    },
    EnchantmentMeta {
        id: "minecraft:quick_charge",
        name: "Quick Charge",
        max_vanilla: 3,
        category: "Crossbow",
    },
    EnchantmentMeta {
        id: "minecraft:piercing",
        name: "Piercing",
        max_vanilla: 4,
        category: "Crossbow",
    },
    EnchantmentMeta {
        id: "minecraft:density",
        name: "Density",
        max_vanilla: 5,
        category: "Mace",
    },
    EnchantmentMeta {
        id: "minecraft:breach",
        name: "Breach",
        max_vanilla: 4,
        category: "Mace",
    },
    EnchantmentMeta {
        id: "minecraft:wind_burst",
        name: "Wind Burst",
        max_vanilla: 3,
        category: "Mace",
    },
];

pub const POTIONS: &[PotionMeta] = &[
    PotionMeta {
        id: "minecraft:night_vision",
        name: "Night Vision",
        desc: "Total visibility in caves and pitch darkness",
    },
    PotionMeta {
        id: "minecraft:haste",
        name: "Haste",
        desc: "Accelerates mining and attack recovery",
    },
    PotionMeta {
        id: "minecraft:resistance",
        name: "Resistance",
        desc: "Reduces all incoming damage by 20% per level",
    },
    PotionMeta {
        id: "minecraft:regeneration",
        name: "Regeneration",
        desc: "Restores hearts continuously",
    },
    PotionMeta {
        id: "minecraft:strength",
        name: "Strength",
        desc: "Increases melee strike damage output",
    },
    PotionMeta {
        id: "minecraft:speed",
        name: "Speed",
        desc: "Increases field of view and sprint speed",
    },
    PotionMeta {
        id: "minecraft:jump_boost",
        name: "Jump Boost",
        desc: "Allows leaping higher and reduces fall damage",
    },
    PotionMeta {
        id: "minecraft:water_breathing",
        name: "Water Breathing",
        desc: "Prevents drowning underwater",
    },
    PotionMeta {
        id: "minecraft:fire_resistance",
        name: "Fire Resistance",
        desc: "Complete immunity to fire and lava",
    },
    PotionMeta {
        id: "minecraft:conduit_power",
        name: "Conduit Power",
        desc: "Underwater vision, haste, and breathing",
    },
    PotionMeta {
        id: "minecraft:dolphins_grace",
        name: "Dolphin's Grace",
        desc: "Extreme swimming velocity",
    },
    PotionMeta {
        id: "minecraft:hero_of_the_village",
        name: "Hero of the Village",
        desc: "Extreme discounts on villager trades",
    },
    PotionMeta {
        id: "minecraft:luck",
        name: "Luck",
        desc: "Increases fishing and loot table quality",
    },
    PotionMeta {
        id: "minecraft:saturation",
        name: "Saturation",
        desc: "Prevents hunger loss entirely",
    },
    PotionMeta {
        id: "minecraft:invisibility",
        name: "Invisibility",
        desc: "Hidden from mobs and players",
    },
    PotionMeta {
        id: "minecraft:slow_falling",
        name: "Slow Falling",
        desc: "Glide smoothly to ground with zero fall damage",
    },
    PotionMeta {
        id: "minecraft:absorption",
        name: "Absorption",
        desc: "Adds yellow bonus shield hearts",
    },
];

pub const GAME_RULES: &[GameRuleMeta] = &[
    GameRuleMeta {
        key: "keep_inventory",
        names: &[
            "keep_inventory",
            "minecraft:keep_inventory",
            "keepInventory",
        ],
        name: "Keep Inventory on Death",
        desc: "Retain all inventory items, armor, and XP levels when dying",
        default_bool: false,
        default_int: 0,
        is_bool: true,
    },
    GameRuleMeta {
        key: "mob_griefing",
        names: &["mob_griefing", "minecraft:mob_griefing", "mobGriefing"],
        name: "Mob Griefing",
        desc: "Allow Creepers, Endermen, and Ghasts to destroy world blocks",
        default_bool: true,
        default_int: 0,
        is_bool: true,
    },
    GameRuleMeta {
        key: "fall_damage",
        names: &["fall_damage", "minecraft:fall_damage", "fallDamage"],
        name: "Fall Damage",
        desc: "Take kinetic impact damage when hitting the ground",
        default_bool: true,
        default_int: 0,
        is_bool: true,
    },
    GameRuleMeta {
        key: "fire_damage",
        names: &["fire_damage", "minecraft:fire_damage", "fireDamage"],
        name: "Fire Damage",
        desc: "Take damage from fire, lava, and burning",
        default_bool: true,
        default_int: 0,
        is_bool: true,
    },
    GameRuleMeta {
        key: "drowning_damage",
        names: &[
            "drowning_damage",
            "minecraft:drowning_damage",
            "drowningDamage",
        ],
        name: "Drowning Damage",
        desc: "Take damage when running out of oxygen underwater",
        default_bool: true,
        default_int: 0,
        is_bool: true,
    },
    GameRuleMeta {
        key: "freeze_damage",
        names: &["freeze_damage", "minecraft:freeze_damage", "freezeDamage"],
        name: "Freeze Damage",
        desc: "Take freezing damage when caught inside powder snow",
        default_bool: true,
        default_int: 0,
        is_bool: true,
    },
    GameRuleMeta {
        key: "immediate_respawn",
        names: &[
            "immediate_respawn",
            "minecraft:immediate_respawn",
            "doImmediateRespawn",
        ],
        name: "Immediate Respawn",
        desc: "Skip the death screen and instantly respawn",
        default_bool: false,
        default_int: 0,
        is_bool: true,
    },
    GameRuleMeta {
        key: "tnt_explodes",
        names: &["tnt_explodes", "minecraft:tnt_explodes", "tntExplodes"],
        name: "TNT Explodes",
        desc: "Allow ignited TNT and TNT minecarts to detonate",
        default_bool: true,
        default_int: 0,
        is_bool: true,
    },
    GameRuleMeta {
        key: "do_insomnia",
        names: &[
            "minecraft:spawn_phantoms",
            "spawn_phantoms",
            "do_insomnia",
            "minecraft:do_insomnia",
            "doInsomnia",
        ],
        name: "Phantom Spawning (Insomnia)",
        desc: "Spawn Phantoms after player stays awake for 3 in-game days",
        default_bool: true,
        default_int: 0,
        is_bool: true,
    },
    GameRuleMeta {
        key: "spawn_monsters",
        names: &[
            "spawn_monsters",
            "minecraft:spawn_monsters",
            "doMobSpawning",
        ],
        name: "Monster Spawning",
        desc: "Natural hostile mob spawning during the night and in caves",
        default_bool: true,
        default_int: 0,
        is_bool: true,
    },
    GameRuleMeta {
        key: "spawn_wandering_traders",
        names: &[
            "spawn_wandering_traders",
            "minecraft:spawn_wandering_traders",
            "doTraderSpawning",
        ],
        name: "Wandering Trader Spawning",
        desc: "Periodically spawn wandering traders with llamas near players",
        default_bool: true,
        default_int: 0,
        is_bool: true,
    },
    GameRuleMeta {
        key: "do_daylight_cycle",
        names: &[
            "minecraft:advance_time",
            "advance_time",
            "do_daylight_cycle",
            "minecraft:do_daylight_cycle",
            "doDaylightCycle",
        ],
        name: "Daylight Cycle",
        desc: "Sun and moon movement and time progression",
        default_bool: true,
        default_int: 0,
        is_bool: true,
    },
    GameRuleMeta {
        key: "do_weather_cycle",
        names: &[
            "minecraft:advance_weather",
            "advance_weather",
            "do_weather_cycle",
            "minecraft:do_weather_cycle",
            "doWeatherCycle",
        ],
        name: "Weather Cycle",
        desc: "Dynamic rain, thunder, and clear skies",
        default_bool: true,
        default_int: 0,
        is_bool: true,
    },
    GameRuleMeta {
        key: "pvp",
        names: &["minecraft:pvp", "pvp"],
        name: "Player vs Player (PvP)",
        desc: "Allow players to attack and damage each other",
        default_bool: true,
        default_int: 0,
        is_bool: true,
    },
    GameRuleMeta {
        key: "natural_regeneration",
        names: &[
            "minecraft:natural_health_regeneration",
            "natural_health_regeneration",
            "naturalRegeneration",
        ],
        name: "Natural Health Regeneration",
        desc: "Regenerate player hearts continuously when hunger bar is satisfied",
        default_bool: true,
        default_int: 0,
        is_bool: true,
    },
    GameRuleMeta {
        key: "show_death_messages",
        names: &[
            "show_death_messages",
            "minecraft:show_death_messages",
            "showDeathMessages",
        ],
        name: "Show Death Messages",
        desc: "Broadcast death causes to in-game chat",
        default_bool: true,
        default_int: 0,
        is_bool: true,
    },
    GameRuleMeta {
        key: "players_sleeping_percentage",
        names: &[
            "players_sleeping_percentage",
            "minecraft:players_sleeping_percentage",
            "playersSleepingPercentage",
        ],
        name: "Sleeping Percentage",
        desc: "Percentage of players required in bed to skip the night (0 = 1 player)",
        default_bool: false,
        default_int: 100,
        is_bool: false,
    },
];

pub const ITEMS_CATALOG: &[ItemEntry] = &[
    // God Weapons
    ItemEntry {
        id: "minecraft:netherite_sword",
        name: "Netherite Sword",
        cat: "Weapons",
    },
    ItemEntry {
        id: "minecraft:diamond_sword",
        name: "Diamond Sword",
        cat: "Weapons",
    },
    ItemEntry {
        id: "minecraft:mace",
        name: "Mace",
        cat: "Weapons",
    },
    ItemEntry {
        id: "minecraft:bow",
        name: "Bow",
        cat: "Weapons",
    },
    ItemEntry {
        id: "minecraft:crossbow",
        name: "Crossbow",
        cat: "Weapons",
    },
    ItemEntry {
        id: "minecraft:trident",
        name: "Trident",
        cat: "Weapons",
    },
    ItemEntry {
        id: "minecraft:wind_charge",
        name: "Wind Charge",
        cat: "Weapons",
    },
    // God Tools
    ItemEntry {
        id: "minecraft:netherite_pickaxe",
        name: "Netherite Pickaxe",
        cat: "Tools",
    },
    ItemEntry {
        id: "minecraft:diamond_pickaxe",
        name: "Diamond Pickaxe",
        cat: "Tools",
    },
    ItemEntry {
        id: "minecraft:netherite_axe",
        name: "Netherite Axe",
        cat: "Tools",
    },
    ItemEntry {
        id: "minecraft:diamond_axe",
        name: "Diamond Axe",
        cat: "Tools",
    },
    ItemEntry {
        id: "minecraft:netherite_shovel",
        name: "Netherite Shovel",
        cat: "Tools",
    },
    ItemEntry {
        id: "minecraft:diamond_shovel",
        name: "Diamond Shovel",
        cat: "Tools",
    },
    ItemEntry {
        id: "minecraft:netherite_hoe",
        name: "Netherite Hoe",
        cat: "Tools",
    },
    ItemEntry {
        id: "minecraft:shears",
        name: "Shears",
        cat: "Tools",
    },
    ItemEntry {
        id: "minecraft:flint_and_steel",
        name: "Flint and Steel",
        cat: "Tools",
    },
    ItemEntry {
        id: "minecraft:fishing_rod",
        name: "Fishing Rod",
        cat: "Tools",
    },
    // God Armor
    ItemEntry {
        id: "minecraft:netherite_helmet",
        name: "Netherite Helmet",
        cat: "Armor",
    },
    ItemEntry {
        id: "minecraft:netherite_chestplate",
        name: "Netherite Chestplate",
        cat: "Armor",
    },
    ItemEntry {
        id: "minecraft:netherite_leggings",
        name: "Netherite Leggings",
        cat: "Armor",
    },
    ItemEntry {
        id: "minecraft:netherite_boots",
        name: "Netherite Boots",
        cat: "Armor",
    },
    ItemEntry {
        id: "minecraft:diamond_helmet",
        name: "Diamond Helmet",
        cat: "Armor",
    },
    ItemEntry {
        id: "minecraft:diamond_chestplate",
        name: "Diamond Chestplate",
        cat: "Armor",
    },
    ItemEntry {
        id: "minecraft:diamond_leggings",
        name: "Diamond Leggings",
        cat: "Armor",
    },
    ItemEntry {
        id: "minecraft:diamond_boots",
        name: "Diamond Boots",
        cat: "Armor",
    },
    ItemEntry {
        id: "minecraft:elytra",
        name: "Elytra Wings",
        cat: "Armor",
    },
    ItemEntry {
        id: "minecraft:turtle_helmet",
        name: "Turtle Helmet",
        cat: "Armor",
    },
    ItemEntry {
        id: "minecraft:shield",
        name: "Shield",
        cat: "Armor",
    },
    // Valuables & Consumables
    ItemEntry {
        id: "minecraft:enchanted_golden_apple",
        name: "Enchanted Golden Apple",
        cat: "Valuables",
    },
    ItemEntry {
        id: "minecraft:golden_apple",
        name: "Golden Apple",
        cat: "Valuables",
    },
    ItemEntry {
        id: "minecraft:totem_of_undying",
        name: "Totem of Undying",
        cat: "Valuables",
    },
    ItemEntry {
        id: "minecraft:firework_rocket",
        name: "Firework Rocket",
        cat: "Valuables",
    },
    ItemEntry {
        id: "minecraft:ender_pearl",
        name: "Ender Pearl",
        cat: "Valuables",
    },
    ItemEntry {
        id: "minecraft:experience_bottle",
        name: "Bottle o' Enchanting",
        cat: "Valuables",
    },
    ItemEntry {
        id: "minecraft:heavy_core",
        name: "Heavy Core",
        cat: "Valuables",
    },
    ItemEntry {
        id: "minecraft:netherite_ingot",
        name: "Netherite Ingot",
        cat: "Valuables",
    },
    ItemEntry {
        id: "minecraft:netherite_block",
        name: "Netherite Block",
        cat: "Valuables",
    },
    ItemEntry {
        id: "minecraft:diamond",
        name: "Diamond",
        cat: "Valuables",
    },
    ItemEntry {
        id: "minecraft:diamond_block",
        name: "Diamond Block",
        cat: "Valuables",
    },
    ItemEntry {
        id: "minecraft:emerald",
        name: "Emerald",
        cat: "Valuables",
    },
    ItemEntry {
        id: "minecraft:nether_star",
        name: "Nether Star",
        cat: "Valuables",
    },
    ItemEntry {
        id: "minecraft:beacon",
        name: "Beacon",
        cat: "Valuables",
    },
    // Containers & Technical
    ItemEntry {
        id: "minecraft:shulker_box",
        name: "Shulker Box",
        cat: "Utility",
    },
    ItemEntry {
        id: "minecraft:black_shulker_box",
        name: "Black Shulker Box",
        cat: "Utility",
    },
    ItemEntry {
        id: "minecraft:bundle",
        name: "Bundle",
        cat: "Utility",
    },
    ItemEntry {
        id: "minecraft:ender_chest",
        name: "Ender Chest",
        cat: "Utility",
    },
    ItemEntry {
        id: "minecraft:command_block",
        name: "Command Block",
        cat: "Special",
    },
    ItemEntry {
        id: "minecraft:barrier",
        name: "Barrier Block",
        cat: "Special",
    },
    ItemEntry {
        id: "minecraft:structure_block",
        name: "Structure Block",
        cat: "Special",
    },
    ItemEntry {
        id: "minecraft:light",
        name: "Light Block",
        cat: "Special",
    },
    ItemEntry {
        id: "minecraft:bedrock",
        name: "Bedrock",
        cat: "Special",
    },
    ItemEntry {
        id: "minecraft:scaffolding",
        name: "Scaffolding",
        cat: "Building",
    },
    ItemEntry {
        id: "minecraft:obsidian",
        name: "Obsidian",
        cat: "Building",
    },
    ItemEntry {
        id: "minecraft:crying_obsidian",
        name: "Crying Obsidian",
        cat: "Building",
    },
];

pub const ITEM_PRESETS: &[ItemPreset] = &[
    ItemPreset {
        key: "32k_sword",
        name: "32k God Sword",
        short_label: "32k",
        id: "minecraft:netherite_sword",
        count: 1,
        unbreakable: true,
        custom_name: "32k God Sword",
        lore: "Forged in cosmic fire\nStrikes with absolute lethality",
        enchantments: &[
            ("minecraft:sharpness", 255),
            ("minecraft:fire_aspect", 5),
            ("minecraft:looting", 10),
            ("minecraft:knockback", 10),
            ("minecraft:unbreaking", 255),
            ("minecraft:mending", 1),
        ],
    },
    ItemPreset {
        key: "fortune_pickaxe",
        name: "Fortune 255 Pickaxe",
        short_label: "Fortune",
        id: "minecraft:netherite_pickaxe",
        count: 1,
        unbreakable: true,
        custom_name: "Fortune 255 Pickaxe",
        lore: "Splits mountains to dust\nYields boundless diamonds",
        enchantments: &[
            ("minecraft:efficiency", 255),
            ("minecraft:fortune", 255),
            ("minecraft:unbreaking", 255),
            ("minecraft:mending", 1),
        ],
    },
    ItemPreset {
        key: "cosmic_mace",
        name: "Cosmic 255 Mace",
        short_label: "Cosmic",
        id: "minecraft:mace",
        count: 1,
        unbreakable: true,
        custom_name: "Cosmic 255 Mace",
        lore: "Shatters gravity itself\nInfinite kinetic impact",
        enchantments: &[
            ("minecraft:density", 255),
            ("minecraft:breach", 255),
            ("minecraft:wind_burst", 3),
            ("minecraft:unbreaking", 255),
        ],
    },
    ItemPreset {
        key: "god_bow",
        name: "Apollo 255 Bow",
        short_label: "Apollo",
        id: "minecraft:bow",
        count: 1,
        unbreakable: true,
        custom_name: "Apollo 255 Bow",
        lore: "Shoots solar flares\nNever misses its target",
        enchantments: &[
            ("minecraft:power", 255),
            ("minecraft:flame", 1),
            ("minecraft:infinity", 1),
            ("minecraft:punch", 10),
            ("minecraft:unbreaking", 255),
        ],
    },
    ItemPreset {
        key: "titan_armor",
        name: "Titan Aegis",
        short_label: "Titan",
        id: "minecraft:netherite_chestplate",
        count: 1,
        unbreakable: true,
        custom_name: "Titan Aegis",
        lore: "Impenetrable divine armor\nNullifies all incoming damage",
        enchantments: &[
            ("minecraft:protection", 255),
            ("minecraft:thorns", 10),
            ("minecraft:unbreaking", 255),
        ],
    },
];

pub fn find_attribute(id: &str) -> Option<&'static AttributeMeta> {
    ATTRIBUTES.iter().find(|a| a.id == id)
}

pub fn find_game_rule(key: &str) -> Option<&'static GameRuleMeta> {
    GAME_RULES.iter().find(|g| g.key == key)
}

pub fn find_item_preset(key: &str) -> Option<&'static ItemPreset> {
    ITEM_PRESETS.iter().find(|p| p.key == key)
}

/// Filter items catalog by id, friendly name, or category (case-insensitive).
pub fn search_items(query: &str) -> Vec<&'static ItemEntry> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return ITEMS_CATALOG.iter().collect();
    }
    ITEMS_CATALOG
        .iter()
        .filter(|i| {
            i.id.to_lowercase().contains(&q)
                || i.name.to_lowercase().contains(&q)
                || i.cat.to_lowercase().contains(&q)
        })
        .collect()
}
