use std::collections::BTreeSet;
use std::fmt;
use std::sync::LazyLock;

use crate::registry::{BlockKind, Kind, PresetScope, RAW_BLOCK_REGISTRY, REGISTRY, Surface};
use crate::toml::migration::canonical_value;
use crate::toml::{UnifiedDoc, UnifiedValue, ParseIssue, migrate_in_place, parse_tolerant_bool};

#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub name: String,
    pub settings: UnifiedDoc,
    inherit: BTreeSet<(&'static str, &'static str)>,
}

impl Preset {
    pub fn new(name: impl Into<String>, settings: UnifiedDoc) -> Self {
        Self {
            name: name.into(),
            settings,
            inherit: BTreeSet::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportedPreset {
    pub preset: Preset,
    pub stripped_keys: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PresetError {
    Parse(Vec<ParseIssue>),
    InvalidValue { section: String, key: String },
    Empty,
}

impl fmt::Display for PresetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(issues) => match issues.first() {
                Some(issue) => write!(f, "{} on line {}", issue.message, issue.line),
                None => f.write_str("Invalid preset TOML"),
            },
            Self::InvalidValue { section, key } => write!(f, "Invalid value for [{section}] {key}"),
            Self::Empty => f.write_str("Preset contains no portable settings"),
        }
    }
}

impl std::error::Error for PresetError {}

pub static BUILTIN_PRESETS: LazyLock<[Preset; 5]> = LazyLock::new(|| {
    [
        builtin("ps5_pro", "series-x", "balanced", true, true, PS5_PRO_GAME),
        builtin("series_x", "series-x", "quality", false, true, &[]),
        builtin("series_s", "series-s", "balanced", false, false, &[]),
        builtin("low_spec_8gb", "series-s", "quality", false, false, &[]),
        builtin(
            "high_end_pc",
            "series-x",
            "balanced",
            true,
            true,
            HIGH_END_GAME,
        ),
    ]
});

/// Every setting key owned by built-in graphics presets: every `PresetScope::Quality`
/// row in `REGISTRY` plus all 73 `RAW_BLOCK_REGISTRY` keys.
fn all_quality_keys() -> BTreeSet<(&'static str, &'static str)> {
    let mut keys = BTreeSet::new();
    for def in REGISTRY {
        if def.preset_scope == PresetScope::Quality {
            keys.insert((def.section, def.key));
        }
    }
    for raw in RAW_BLOCK_REGISTRY {
        keys.insert(("raw_block", raw.key));
    }
    keys
}

fn builtin(
    name: &str,
    console: &str,
    mode: &str,
    rr: bool,
    boost: bool,
    game: &[(&'static str, &str)],
) -> Preset {
    let mut doc = UnifiedDoc::new();
    let low_spec = name == "low_spec_8gb";
    let beer_rr = matches!(name, "ps5_pro" | "high_end_pc");
    doc.set("meta", "console", console);
    for (key, value) in [
        ("upscaler", "dlss"),
        ("upscaler_mode", mode),
        ("rr_mode", "default"),
        ("fg_backend", "auto"),
        ("fg_multiplier", "2x"),
        (
            "latency_mode",
            if boost { "reflex_boost" } else { "reflex" },
        ),
        ("low_memory", if low_spec { "on" } else { "auto" }),
        ("ui_half", "default"),
        ("vram_limit", if low_spec { "85" } else { "off" }),
        ("rr_rt_blend", "off"),
        ("rt_ultra", if beer_rr { "crisp" } else { "off" }),
        ("dlss_preset", "default"),
    ] {
        doc.set("graphics", key, value);
    }
    for (key, value) in [
        ("ray_reconstruction", rr),
        ("tree_tessellation", false),
        ("rt_gi_ultra", false),
        ("hair_tile_shadows", true),
        ("aniso_16", true),
        ("weather_fix", true),
        ("rain_fix", true),
        ("water_disturber_order", true),
    ] {
        doc.set("graphics", key, UnifiedValue::Bool(value));
    }
    doc.set(
        "graphics",
        "stream_budget",
        UnifiedValue::Int(if low_spec { 3600 } else { 0 }),
    );
    if beer_rr {
        doc.set("graphics", "rr_raw", UnifiedValue::Bool(true));
    }

    // Built-in presets own and reset EVERY PresetScope::Quality row and EVERY
    // RAW_BLOCK_REGISTRY key not explicitly stamped by this preset.
    let mut owned = all_quality_keys();
    for &(key, value) in game {
        let (section, key) = game_location(key);
        let value = validated(section, key, &UnifiedValue::from(value))
            .expect("shipped game setting must match the registry");
        doc.set(section, key, value);
    }
    owned.retain(|&(section, key)| doc.get(section, key).is_none());
    Preset {
        name: name.into(),
        settings: doc,
        inherit: owned,
    }
}

/// One of VIctory Suspect's picture modes: a named set of the engine's own keys, `(section, key, word)`. A word that
/// is its option's default leaves the key out of the file.
#[derive(Clone, Copy, Debug)]
pub struct PictureMode {
    pub key: &'static str,
    pub sets: &'static [(&'static str, &'static str, &'static str)],
}

/// The modes of VIctory Suspect 2.0.0, in the order of the `picture_mode` option's words after `custom`. Frame
/// generation needs an upscaler of the engine's, so a mode without one turns it off.
pub const PICTURE_MODES: &[PictureMode] = &[
    PictureMode {
        key: "series-s-upscaled",
        sets: &[
            ("meta", "console", "series-s"),
            ("display", "resolution", "match_monitor"),
            ("graphics", "upscaler", "dlss"),
            ("graphics", "upscaler_mode", "quality"),
            ("graphics", "scaling_mode", "default"),
        ],
    },
    PictureMode {
        key: "series-s",
        sets: &[
            ("meta", "console", "series-s"),
            ("display", "resolution", "match_monitor"),
            ("graphics", "upscaler", "off"),
            ("graphics", "scaling_mode", "default"),
            ("graphics", "fg_multiplier", "off"),
        ],
    },
    // The scene at 1920x1080 (3/4) by the title's own upscaler.
    PictureMode {
        key: "1080p-to-1440p",
        sets: &[
            ("meta", "console", "series-x"),
            ("display", "resolution", "2560x1440"),
            ("graphics", "upscaler", "off"),
            ("graphics", "scaling_mode", "3/4"),
            ("graphics", "fg_multiplier", "off"),
        ],
    },
    // DLSS, or the FSR or XeSS the player has, at 0.77 into 2560x1440.
    PictureMode {
        key: "1080p-upscaled",
        sets: &[
            ("meta", "console", "series-x"),
            ("display", "resolution", "2560x1440"),
            ("graphics", "upscaler", "dlss"),
            ("graphics", "upscaler_mode", "ultra-quality"),
            ("graphics", "scaling_mode", "default"),
        ],
    },
    PictureMode {
        key: "native-1440p",
        sets: &[
            ("meta", "console", "series-x"),
            ("display", "resolution", "2560x1440"),
            ("graphics", "upscaler", "off"),
            ("graphics", "scaling_mode", "1/1"),
            ("graphics", "fg_multiplier", "off"),
        ],
    },
    PictureMode {
        key: "series-x",
        sets: &[
            ("meta", "console", "series-x"),
            ("display", "resolution", "match_monitor"),
            ("graphics", "upscaler", "off"),
            ("graphics", "scaling_mode", "default"),
            ("graphics", "fg_multiplier", "off"),
        ],
    },
    // A lighting profile: the output, the upscaler, textures and frame generation stay the player's.
    PictureMode {
        key: "ps5-pro",
        sets: &[
            ("meta", "console", "series-x"),
            ("suspect", "ray_tracing", "full"),
            ("suspect", "host_ray_tracing", "hardware"),
            ("raw_block", "bvh_quality", "ultra"),
            ("raw_block", "rt_directional_shadows", "high"),
            ("raw_block", "rt_local_shadows", "high"),
            ("raw_block", "rt_lod_light_shadows", "on"),
            ("raw_block", "global_illumination_quality", "high"),
            ("raw_block", "shadow_alpha_shadow_quality", "high"),
        ],
    },
];

pub fn picture_mode(key: &str) -> Option<&'static PictureMode> {
    PICTURE_MODES.iter().find(|mode| mode.key.eq_ignore_ascii_case(key.trim()))
}

/// Whether a mode's word for the upscaler, DLSS, leaves the player's own choice alone: FSR and XeSS upscale too, and a
/// card without DLSS would be left with no upscaler at all.
fn upscales_already(doc: &UnifiedDoc, set: (&str, &str, &str)) -> bool {
    set == ("graphics", "upscaler", "dlss")
        && doc.get(set.0, set.1).and_then(UnifiedValue::as_str).is_some_and(|word| {
            ["fsr", "xess"].iter().any(|other| word.trim().eq_ignore_ascii_case(other))
        })
}

/// Writes a picture mode's whole set and its name into `doc`; every other option stays as it is. `custom` only takes
/// the name off. `false` when no mode has that name.
pub fn apply_picture_mode(doc: &mut UnifiedDoc, key: &str) -> bool {
    use crate::own;
    if key.trim().eq_ignore_ascii_case("custom") {
        doc.remove(own::SECTION, own::PICTURE_MODE);
        return true;
    }
    let Some(mode) = picture_mode(key) else { return false };
    migrate_in_place(doc);
    for &(section, key, word) in mode.sets {
        if upscales_already(doc, (section, key, word)) {
            continue;
        }
        if default_word(section, key) == Some(word) {
            doc.remove(section, key);
            doc.remove_empty_section(section);
        } else {
            let value = validated(section, key, &UnifiedValue::from(word));
            doc.set(section, key, value.unwrap_or_else(|| UnifiedValue::from(word)));
        }
    }
    doc.set("meta", "profile", "custom");
    doc.set(own::SECTION, own::PICTURE_MODE, mode.key);
    true
}

/// The picture mode the file names, as long as every key of its set still holds; else `custom`.
pub fn picture_mode_in(doc: &UnifiedDoc) -> &'static str {
    use crate::own;
    let named = doc.get(own::SECTION, own::PICTURE_MODE).and_then(UnifiedValue::as_str).and_then(picture_mode);
    let holds = |&(section, key, word): &(&'static str, &'static str, &'static str)| match doc.get(section, key) {
        None => default_word(section, key) == Some(word),
        Some(_) if upscales_already(doc, (section, key, word)) => true,
        Some(_) if section == own::SECTION => own::find(key).is_some_and(|def| def.read(doc) == word),
        Some(value) => {
            let wanted = validated(section, key, &UnifiedValue::from(word));
            wanted.is_some() && validated(section, key, value) == wanted
        }
    };
    named.filter(|mode| mode.sets.iter().all(holds)).map_or("custom", |mode| mode.key)
}

/// The options of `[suspect]` that set fields of the title's by their word ([`governed`]).
pub const GOVERNING: [&str; 2] = ["ray_tracing", "fps_mode"];

/// The title's fields that the option `key` of `[suspect]` sets with `word`. One of them in the file wins over the
/// option. FPS mode's small objects are not here: the presets leave out more of them than it does.
pub fn governed(key: &str, word: &str) -> &'static [(&'static str, &'static str)] {
    match (key, word) {
        ("ray_tracing", "off" | "lite") => &[
            ("raw_block", "rt_directional_shadows"),
            ("raw_block", "rt_local_shadows"),
            ("raw_block", "rt_lod_light_shadows"),
            ("raw_block", "rt_dynamic_shadows"),
            ("raw_block", "bvh_quality"),
        ],
        ("fps_mode", "on" | "max") => {
            &[("graphics", "local_shadow_quality"), ("graphics", "reflection_quality"), ("raw_block", "mirror_quality")]
        }
        _ => &[],
    }
}

/// The option `key` was given `word`: takes the fields it governs out of `doc`, where a preset or a picture mode may
/// have left them. One set by hand afterwards wins again.
pub fn clear_governed(doc: &mut UnifiedDoc, key: &str, word: &str) {
    let mut cleared = false;
    for &(section, field) in governed(key, word) {
        cleared |= doc.remove(section, field).is_some();
        doc.remove_empty_section(section);
    }
    // As after any other change of what a preset wrote.
    if cleared && doc.get("meta", "profile").is_some() {
        doc.set("meta", "profile", "custom");
    }
}

/// What an option is without a key in the file; `None` for a title field, which is then the title's own.
fn default_word(section: &str, key: &str) -> Option<&'static str> {
    if section == crate::own::SECTION {
        return crate::own::find(key).map(|def| def.default);
    }
    REGISTRY.iter().find(|def| def.section == section && def.key == key).map(|def| def.default)
}

fn game_location(key: &'static str) -> (&'static str, &'static str) {
    let key = if key == "shadow_soft_shadows" {
        "soft_shadows"
    } else {
        key
    };
    if let Some(def) = REGISTRY
        .iter()
        .find(|def| def.section == "graphics" && def.key == key)
    {
        return (def.section, def.key);
    }
    ("raw_block", key)
}

/// Copy the template's settings. Built-in templates remove every `PresetScope::Quality`
/// and `[raw_block]` key not stamped by the template before applying its values,
/// while leaving all `PresetScope::UserPersonal` settings untouched.
pub fn apply_preset(doc: &mut UnifiedDoc, preset: &Preset) {
    migrate_in_place(doc);
    for &(section, key) in &preset.inherit {
        doc.remove(section, key);
        doc.remove_empty_section(section);
    }
    if owns_raw_block(preset) {
        let keys: Vec<String> = doc.section("raw_block").map(|(key, _)| key.to_owned()).collect();
        for key in keys {
            doc.remove("raw_block", &key);
        }
        doc.remove_empty_section("raw_block");
    }
    for (path, key, value) in preset.settings.entries() {
        if let [section] = path.as_slice() {
            doc.set(section, key, value.clone());
        }
    }
}

fn owns_raw_block(preset: &Preset) -> bool {
    preset.inherit.iter().any(|&(section, _)| section == "raw_block")
}

fn is_default_or_inherited(section: &str, key: &str, value: &UnifiedValue) -> bool {
    if value
        .as_str()
        .is_some_and(|text| text.eq_ignore_ascii_case("default"))
    {
        return true;
    }
    if section == "raw_block" {
        return false;
    }
    let Some(def) = REGISTRY
        .iter()
        .find(|def| def.section == section && def.key == key)
    else {
        return false;
    };
    let expected = canonical_value(def, &UnifiedValue::from(def.default));
    expected.is_some() && canonical_value(def, value) == expected
}

/// Compare template-owned values, independent of the previous preset label.
pub fn detect_active_preset<'a>(doc: &UnifiedDoc, presets: &'a [Preset]) -> &'a str {
    presets
        .iter()
        .find(|preset| {
            let entries = preset.settings.entries();
            !entries.is_empty()
                && entries.into_iter().all(|(path, key, expected)| {
                    let [section] = path.as_slice() else {
                        return false;
                    };
                    let actual = doc.get(section, key);
                    actual == Some(expected)
                        || actual.is_some_and(|actual| {
                            let expected = validated(section, key, expected);
                            expected.is_some() && validated(section, key, actual) == expected
                        })
                })
                && preset.inherit.iter().all(|&(section, key)| {
                    doc.get(section, key)
                        .is_none_or(|value| is_default_or_inherited(section, key, value))
                })
        })
        .map_or("Custom", |preset| preset.name.as_str())
}

/// Export a partial TOML file with only values on the portable settings allowlist.
pub fn export_preset(doc: &UnifiedDoc, name: &str) -> String {
    let mut portable = portable_settings(doc, false)
        .expect("export skips invalid values")
        .0;
    portable.set("meta", "name", name);
    portable.to_toml()
}

/// Import leaves the caller's configuration untouched until it applies the returned preset.
pub fn import_preset(text: &str) -> Result<ImportedPreset, PresetError> {
    let (doc, issues) = UnifiedDoc::parse_with_issues(text);
    if !issues.is_empty() {
        return Err(PresetError::Parse(issues));
    }
    let name = doc
        .get("meta", "name")
        .and_then(UnifiedValue::as_str)
        .unwrap_or("Imported")
        .to_owned();
    let (settings, stripped_keys) = portable_settings(&doc, true)?;
    if settings.entries().is_empty() {
        return Err(PresetError::Empty);
    }
    Ok(ImportedPreset {
        preset: Preset::new(name, settings),
        stripped_keys,
    })
}

fn portable_settings(doc: &UnifiedDoc, strict: bool) -> Result<(UnifiedDoc, Vec<String>), PresetError> {
    let mut doc = doc.clone();
    migrate_in_place(&mut doc);
    let mut portable = UnifiedDoc::new();
    let mut stripped_keys = BTreeSet::new();
    for (path, key, value) in doc.entries() {
        let section = path.join(".");
        if path.len() == 1 && section == "meta" && key == "name" {
            continue;
        }
        let direct = path.len() == 1;
        let allowed = direct
            && (REGISTRY.iter().any(|def| {
                def.section == section
                    && def.key == key
                    && (def.surface == Surface::Both || def.preset_scope == PresetScope::Quality)
                    && def.kind != Kind::Text
                    && !matches!(key, "card_budget" | "profile")
            }) || (section == "raw_block"
                && RAW_BLOCK_REGISTRY.iter().any(|raw| raw.key == key)));
        if !allowed || value.as_str().is_some_and(looks_like_path) {
            stripped_keys.insert(format!("{section}.{key}"));
            continue;
        }
        match validated(&section, key, value) {
            Some(value) => portable.set(&section, key, value),
            None if strict => {
                return Err(PresetError::InvalidValue {
                    section,
                    key: key.into(),
                });
            }
            None => {}
        }
    }
    Ok((portable, stripped_keys.into_iter().collect()))
}

fn looks_like_path(value: &str) -> bool {
    value.contains('\\')
        || value.starts_with(['/', '~'])
        || value.contains("://")
        || (value.as_bytes().get(1) == Some(&b':') && value.as_bytes()[0].is_ascii_alphabetic())
        || (value.contains('/')
            && !value
                .split('/')
                .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit())))
}

fn validated(section: &str, key: &str, value: &UnifiedValue) -> Option<UnifiedValue> {
    if section == "raw_block" {
        let raw = RAW_BLOCK_REGISTRY.iter().find(|raw| raw.key == key)?;
        let token = value.scalar_text()?;
        if !raw.accepts(&token) {
            return None;
        }
        if raw.kind == BlockKind::Bool {
            return parse_tolerant_bool(&token).map(UnifiedValue::Bool);
        }
        let token = raw
            .choices
            .iter()
            .find(|choice| {
                choice.text.eq_ignore_ascii_case(&token)
                    || choice
                        .text
                        .parse::<f64>()
                        .ok()
                        .is_some_and(|choice| token.parse::<f64>().ok() == Some(choice))
            })?
            .text;
        return Some(UnifiedValue::from(token));
    }
    let def = REGISTRY
        .iter()
        .find(|def| def.section == section && def.key == key)?;
    canonical_value(def, value)
}

const HIGH_END_GAME: &[(&str, &str)] = &[
    ("lighting_quality", "ultra"),
    ("particle_quality", "ultra"),
    ("subsurface_scatter_quality", "ultra"),
    ("tessellation", "ultra"),
    ("texture_quality", "ultra"),
    ("volumetrics_quality", "ultra"),
    ("water_quality", "high"),
    ("async_compute_enabled", "off"),
    ("damage_models_enabled", "on"),
    ("decal_quality", "ultra"),
    ("decoration_resolution_shift", "0"),
    ("deepsurface_quality", "high"),
    ("fur_display_quality", "ultra"),
    ("hair_gpu_memory_budget", "ultra"),
    ("hair_simulation_quality", "ultra"),
    ("tex_lod_scale_global", "4"),
    ("tex_lod_scale_mat_high", "1"),
    ("tex_lod_scale_mat_med", "2"),
    ("tex_lod_scale_mat_low", "2"),
    ("tex_lod_scale_buildings", "2"),
    ("tex_lod_scale_objects", "2"),
    ("tex_lod_scale_hd", "4"),
    ("tex_lod_scale_orphan_hd", "4"),
    ("tex_lod_scale_lod", "8"),
    ("tex_lod_scale_slod1", "16"),
    ("tex_lod_scale_slod2", "32"),
    ("tex_lod_scale_slod3", "64"),
    ("tex_lod_scale_slod4", "128"),
    ("small_cull_threshold", "4"),
    ("max_tex_upgrades_per_frame", "40"),
    ("texture_streaming_quality", "ultra"),
    ("ped_max_texture_quality", "ultra"),
    ("ped_prop_max_texture_quality", "ultra"),
    ("pom_quality", "ultra"),
    ("shadow_alpha_shadow_quality", "high"),
    ("shadow_alpha_tinted_shadows", "on"),
    ("shadow_grass_shadows", "ultra"),
    ("shadow_long_shadows", "on"),
    ("shadow_particle_shadows", "on"),
    ("ssro_sample_count", "8"),
    ("vehicle_lod_bias", "-0.5"),
    ("vehicle_max_texture_quality", "ultra"),
    ("vehicle_hd_count", "8"),
    ("volumetrics_lighting_quality", "ultra"),
    ("volumetrics_raymarch_resolution_unclamped", "on"),
    ("water_lighting_quality", "ultra"),
    ("water_simulation_quality", "ultra"),
    ("water_surface_wave_sim_quality", "ultra"),
    ("water_tessellation_quality", "ultra"),
    ("weapon_max_texture_quality", "ultra"),
    ("map_msaa", "on"),
    ("vrs_enabled", "off"),
    ("timecycle_quality", "ultra"),
    ("manual_mip_bias", "0"),
    ("bvh_quality", "ultra+"),
    ("rt_directional_shadows", "low"),
    ("rt_lod_light_shadows", "on"),
    ("rt_dynamic_shadows", "on"),
    ("global_illumination_quality", "high"),
    ("reflection_quality", "ultra"),
    ("mirror_quality", "ultra"),
    ("directional_shadow_quality", "ultra"),
    ("local_shadow_quality", "ultra"),
    ("shadow_soft_shadows", "ultra"),
    ("directional_screen_space_shadow_quality", "3"),
];

const PS5_PRO_GAME: &[(&str, &str)] = &[
    ("lighting_quality", "high"),
    ("particle_quality", "high"),
    ("subsurface_scatter_quality", "high"),
    ("tessellation", "high"),
    ("texture_quality", "high"),
    ("volumetrics_quality", "high"),
    ("water_quality", "high"),
    ("async_compute_enabled", "off"),
    ("damage_models_enabled", "on"),
    ("decal_quality", "high"),
    ("decoration_resolution_shift", "0"),
    ("deepsurface_quality", "high"),
    ("fur_display_quality", "high"),
    ("hair_gpu_memory_budget", "high"),
    ("hair_simulation_quality", "high"),
    ("max_tex_upgrades_per_frame", "20"),
    ("texture_streaming_quality", "high"),
    ("ped_max_texture_quality", "ultra"),
    ("ped_prop_max_texture_quality", "ultra"),
    ("pom_quality", "high"),
    ("shadow_alpha_shadow_quality", "high"),
    ("shadow_alpha_tinted_shadows", "on"),
    ("shadow_grass_shadows", "high"),
    ("shadow_long_shadows", "on"),
    ("shadow_particle_shadows", "on"),
    ("vehicle_max_texture_quality", "ultra"),
    ("vehicle_hd_count", "2"),
    ("volumetrics_lighting_quality", "medium"),
    ("volumetrics_raymarch_resolution_unclamped", "on"),
    ("water_lighting_quality", "high"),
    ("water_simulation_quality", "high"),
    ("water_surface_wave_sim_quality", "high"),
    ("weapon_max_texture_quality", "high"),
    ("map_msaa", "on"),
    ("vrs_enabled", "off"),
    ("timecycle_quality", "medium"),
    ("bvh_quality", "ultra"),
    ("rt_directional_shadows", "low"),
    ("rt_lod_light_shadows", "on"),
    ("rt_dynamic_shadows", "on"),
    ("global_illumination_quality", "high"),
    ("reflection_quality", "high"),
    ("mirror_quality", "high"),
    ("directional_shadow_quality", "high"),
    ("local_shadow_quality", "medium"),
    ("shadow_soft_shadows", "high"),
    ("directional_screen_space_shadow_quality", "2"),
];

#[cfg(test)]
mod picture_mode_tests {
    use super::*;
    use crate::own;

    #[test]
    fn every_word_of_the_option_but_custom_is_a_mode_whose_keys_the_tables_take() {
        let Kind::Enum(choices) = own::find(own::PICTURE_MODE).unwrap().kind else { panic!("words") };
        assert_eq!(choices[0].text, "custom");
        assert!(choices[1..].iter().map(|c| c.text).eq(PICTURE_MODES.iter().map(|mode| mode.key)));
        for mode in PICTURE_MODES {
            for &(section, key, word) in mode.sets {
                let taken = match section {
                    own::SECTION => own::find(key).and_then(|def| def.word(word)).is_some(),
                    _ => validated(section, key, &UnifiedValue::from(word)).is_some(),
                };
                assert!(taken, "{}: {section}.{key} = {word}", mode.key);
            }
        }
    }

    #[test]
    fn a_mode_writes_its_set_and_leaves_the_rest() {
        let mut doc = UnifiedDoc::parse("[display]\nvsync = true\nresolution = \"1920x1080\"\n\n[graphics]\nupscaler = \"xess\"\nfg_multiplier = \"4x\"\n\n[suspect]\nmonitor = \"compact\"\n");
        assert!(apply_picture_mode(&mut doc, "1080p-to-1440p"));
        assert_eq!(picture_mode_in(&doc), "1080p-to-1440p");
        let text = |section: &str, key: &str| doc.get(section, key).and_then(UnifiedValue::scalar_text);
        assert_eq!(text("display", "resolution").as_deref(), Some("2560x1440"));
        assert_eq!(text("graphics", "upscaler").as_deref(), Some("off"));
        assert_eq!(text("graphics", "scaling_mode").as_deref(), Some("3/4"));
        assert_eq!(text("graphics", "fg_multiplier"), None, "off is the default, so no key");
        assert_eq!(text("display", "vsync").as_deref(), Some("true"));
        assert_eq!(text("suspect", "monitor").as_deref(), Some("compact"));
        let saved = UnifiedDoc::parse(&doc.to_toml());
        assert_eq!(own::find(own::PICTURE_MODE).unwrap().read(&saved), "1080p-to-1440p");
    }

    #[test]
    fn an_upscaled_mode_keeps_a_working_fsr_or_xess_and_turns_dlss_on_over_none() {
        for (had, key, now) in [
            ("fsr", "1080p-upscaled", Some("fsr")),
            ("xess", "series-s-upscaled", Some("xess")),
            ("off", "1080p-upscaled", None),
            ("dittosr", "series-s-upscaled", None),
            ("fsr", "series-x", Some("off")),
        ] {
            let mut doc = UnifiedDoc::new();
            doc.set("graphics", "upscaler", had);
            assert!(apply_picture_mode(&mut doc, key));
            assert_eq!(doc.get("graphics", "upscaler").and_then(UnifiedValue::as_str), now, "{had} then {key}");
            assert_eq!(picture_mode_in(&doc), key, "{had}");
        }
        let mut doc = UnifiedDoc::new();
        apply_picture_mode(&mut doc, "1080p-upscaled");
        doc.set("graphics", "upscaler", "off");
        assert_eq!(picture_mode_in(&doc), "custom", "no upscaler is no upscaled mode");
    }

    #[test]
    fn each_mode_applies_over_any_other_and_a_later_change_makes_it_custom() {
        for from in PICTURE_MODES {
            for to in PICTURE_MODES {
                let mut doc = UnifiedDoc::new();
                assert!(apply_picture_mode(&mut doc, from.key) && apply_picture_mode(&mut doc, to.key));
                assert_eq!(picture_mode_in(&doc), to.key, "{} then {}", from.key, to.key);
                assert_eq!(doc.get("suspect", "ray_tracing"), None);
                doc.set("meta", "console", if to.key.starts_with("series-s") { "series-x" } else { "series-s" });
                assert_eq!(picture_mode_in(&doc), "custom", "{}", to.key);
            }
        }
        let mut doc = UnifiedDoc::new();
        assert!(!apply_picture_mode(&mut doc, "series-z") && doc.entries().is_empty());
        apply_picture_mode(&mut doc, "ps5-pro");
        doc.set("suspect", "ray_tracing", "lite");
        assert_eq!(picture_mode_in(&doc), "custom");
        assert!(apply_picture_mode(&mut doc, "custom"));
        assert_eq!(doc.get("suspect", "picture_mode"), None);
        assert_eq!(doc.get("raw_block", "bvh_quality").and_then(UnifiedValue::as_str), Some("ultra"), "custom keeps the options");
    }

    #[test]
    fn an_option_chosen_over_a_preset_takes_out_the_fields_that_would_win_over_it_and_nothing_else() {
        for (key, word) in [("ray_tracing", "off"), ("ray_tracing", "lite"), ("fps_mode", "on"), ("fps_mode", "max")] {
            assert!(GOVERNING.contains(&key) && own::find(key).unwrap().word(word).is_some());
            for name in ["ps5_pro", "high_end_pc"] {
                let mut doc = UnifiedDoc::new();
                apply_preset(&mut doc, BUILTIN_PRESETS.iter().find(|preset| preset.name == name).unwrap());
                doc.set("meta", "profile", name);
                let (before, fields) = (doc.entries().len(), governed(key, word));
                let there = fields.iter().filter(|(section, field)| doc.get(section, field).is_some()).count();
                assert!(there >= 3, "{name} sets what {key} governs");
                clear_governed(&mut doc, key, word);
                assert!(fields.iter().all(|(section, field)| doc.get(section, field).is_none()), "{name}, {key} = {word}");
                assert_eq!((doc.entries().len(), doc.get("meta", "profile").and_then(UnifiedValue::as_str)), (before - there, Some("custom")));
            }
        }
        let mut doc = UnifiedDoc::new();
        apply_picture_mode(&mut doc, "ps5-pro");
        let was = doc.clone();
        for (key, word) in [("ray_tracing", "full"), ("fps_mode", "off"), ("draw_scale", "50%")] {
            clear_governed(&mut doc, key, word);
        }
        assert_eq!(doc, was, "the game's own is no reason to take a field out");
    }
}