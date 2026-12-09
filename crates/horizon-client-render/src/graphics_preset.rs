//! The graphics presets: each one a fixed table of the options it sets, vanilla's and
//! Horizon's own, so that picking one gives the same settings whatever was set before.
//! Every preset turns on the optimizations that leave the picture as it is; Full
//! Performance adds the ones that change it. What no table names keeps the player's
//! choice: the display preferences (`graphics_ui`'s `touched`), Far Detail and Leaf
//! Culling, which follow the machine and the look the player picked, and Translucent
//! Batching, on unless the player turned it off.
use super::{EntityCullingMode, GpuCullingMode, ParticleCullingMode, Preset, Upscaling};
use crate::settings::Settings;

/// What differs between the presets. Every one of them also turns on entity and particle
/// culling on a worker, the block-entity caches and GPU Culling's Auto (which tries it only
/// where it makes frames faster), keeps cave culling, the sky, the fog, the weather and the
/// animated textures on, uploads meshes unthrottled and draws at a fixed resolution without
/// TAA.
struct Table {
    render_distance: i32,
    simulation_distance: i32,
    /// `options.txt`'s `renderClouds`: `false`, `fast` or `true`.
    clouds: &'static str,
    /// 0 all, 1 decreased, 2 minimal.
    particles: u8,
    entity_shadows: bool,
    biome_blend: i32,
    mipmap_levels: i32,
    entity_distance: f32,
    cutout_leaves: bool,
    weather_radius: i32,
    /// Far terrain's range in chunks; 0 is off.
    lod_distance: u32,
    opaque_ice: bool,
    resolution_scale: u32,
    fxaa: bool,
    dither_cutout_mips: bool,
}

fn table(preset: Preset) -> Option<Table> {
    Some(match preset {
        Preset::FullPerformance => Table {
            render_distance: 6,
            simulation_distance: 5,
            clouds: "false",
            particles: 2,
            entity_shadows: false,
            biome_blend: 0,
            mipmap_levels: 0,
            entity_distance: 0.5,
            cutout_leaves: false,
            weather_radius: 3,
            lod_distance: 0,
            opaque_ice: true,
            resolution_scale: 75,
            fxaa: false,
            dither_cutout_mips: false,
        },
        Preset::Performance => Table {
            render_distance: 8,
            simulation_distance: 6,
            clouds: "false",
            particles: 2,
            entity_shadows: false,
            biome_blend: 0,
            mipmap_levels: 0,
            entity_distance: 0.5,
            cutout_leaves: false,
            weather_radius: 3,
            lod_distance: 0,
            opaque_ice: false,
            resolution_scale: 100,
            fxaa: false,
            dither_cutout_mips: false,
        },
        Preset::Balanced => Table {
            render_distance: 12,
            simulation_distance: 8,
            clouds: "fast",
            particles: 1,
            entity_shadows: true,
            biome_blend: 1,
            mipmap_levels: 2,
            entity_distance: 0.75,
            cutout_leaves: true,
            weather_radius: 5,
            lod_distance: 0,
            opaque_ice: false,
            resolution_scale: 100,
            fxaa: false,
            dither_cutout_mips: false,
        },
        Preset::Quality => Table {
            render_distance: 16,
            simulation_distance: 12,
            clouds: "true",
            particles: 0,
            entity_shadows: true,
            biome_blend: 2,
            mipmap_levels: 4,
            entity_distance: 1.0,
            cutout_leaves: true,
            weather_radius: 10,
            lod_distance: 64,
            opaque_ice: false,
            resolution_scale: 100,
            fxaa: true,
            dither_cutout_mips: false,
        },
        Preset::Ultra => Table {
            render_distance: 24,
            simulation_distance: 12,
            clouds: "true",
            particles: 0,
            entity_shadows: true,
            biome_blend: 3,
            mipmap_levels: 4,
            entity_distance: 1.5,
            cutout_leaves: true,
            weather_radius: 10,
            lod_distance: 128,
            opaque_ice: false,
            resolution_scale: 100,
            fxaa: true,
            dither_cutout_mips: true,
        },
        // A Quest 3 or 3S (one GPU, the 3S with fewer pixels per eye): the distance that keeps
        // the refresh rate of `QUEST_VR` on a Quest 3 (docs/quest-foveated-multiview.md: 9 to
        // 11 ms of GPU a frame looking far over a player's world, 2026-12-08), the
        // clouds, shadows and simulation distance of horizon-quest's first-start options, fewer
        // particles, mipmaps against the shimmer of distant blocks in the lenses, and nothing
        // that keeps the world out of the single multiview pass: no FXAA, the world at its full
        // resolution (a headset's render scale is its own setting).
        Preset::Quest => Table {
            render_distance: 12,
            simulation_distance: 6,
            clouds: "fast",
            particles: 1,
            entity_shadows: false,
            biome_blend: 1,
            mipmap_levels: 4,
            entity_distance: 0.75,
            cutout_leaves: false,
            weather_radius: 5,
            lod_distance: 0,
            opaque_ice: false,
            resolution_scale: 100,
            fxaa: false,
            dither_cutout_mips: false,
        },
        // The Quest's battery saver: Performance's distances and effects, so that 72 Hz holds
        // at the lower clocks its VR settings ask for (`QUEST_BATTERY_VR`); mipmaps stay, as
        // distant blocks shimmer in the lenses without them.
        Preset::QuestBattery => Table {
            render_distance: 8,
            simulation_distance: 5,
            clouds: "false",
            particles: 1,
            entity_shadows: false,
            biome_blend: 0,
            mipmap_levels: 2,
            entity_distance: 0.5,
            cutout_leaves: false,
            weather_radius: 3,
            lod_distance: 0,
            opaque_ice: false,
            resolution_scale: 100,
            fxaa: false,
            dither_cutout_mips: false,
        },
        // The Quest's smoothest: 120 frames leave 8.3 ms each, and the balanced profile's 12
        // chunks took 9 to 11 ms of GPU looking far over a player's world; 8 chunks draw under
        // half of their sections, which with fewer pixels and high foveation (`QUEST_FAST_VR`)
        // leaves room.
        Preset::QuestFast => Table {
            render_distance: 8,
            simulation_distance: 6,
            clouds: "false",
            particles: 1,
            entity_shadows: false,
            biome_blend: 1,
            mipmap_levels: 4,
            entity_distance: 0.75,
            cutout_leaves: false,
            weather_radius: 5,
            lod_distance: 0,
            opaque_ice: false,
            resolution_scale: 100,
            fxaa: false,
            dither_cutout_mips: false,
        },
        // The Quest's sharpest: 72 frames leave 13.9 ms each, spent on more pixels than the panel's
        // (`QUEST_QUALITY_VR`), the balanced distance and the effects the others leave out
        // (fancy leaves, shadows, all particles, smoother biome edges). Still nothing that keeps
        // the world out of the single multiview pass.
        Preset::QuestQuality => Table {
            render_distance: 12,
            simulation_distance: 8,
            clouds: "fast",
            particles: 0,
            entity_shadows: true,
            biome_blend: 2,
            mipmap_levels: 4,
            entity_distance: 1.0,
            cutout_leaves: true,
            weather_radius: 5,
            lod_distance: 0,
            opaque_ice: false,
            resolution_scale: 100,
            fxaa: false,
            dither_cutout_mips: false,
        },
        Preset::Custom => return None,
    })
}

/// The VR settings every Quest profile sets alike: the single stereo pass straight into the
/// runtime's two-layer images (+40% frames at 16 chunks on a Quest 3), its lean varyings,
/// foveation kept in that pass, and occlusion culling (up to 4 ms a frame less where the view
/// is blocked). All of them are read at the next start.
const QUEST_COMMON_VR: &[(&str, &str)] = &[
    ("horizonMultiview", "true"),
    ("horizonNativeStereo", "true"),
    ("horizonLeanOpaque", "true"),
    ("horizonLeanCutout", "true"),
    ("horizonFoveatedMultiview", "true"),
    ("horizonOcclusionCulling", "true"),
];

/// The balanced profile's own VR settings: the refresh rate its 12 chunks hold wherever the
/// player looks, 90 Hz, 11.1 ms a frame (120 Hz held a still view with 2 ms to spare, but a
/// player's world seen from a hill took 9 to 11 ms of GPU and ran at 80 of 120 frames, which
/// judders), the runtime's recommended eye size, LOW fixed foveation: nearly all of HIGH's
/// 0.6 ms, for lens edges that look nearly the same in a screenshot, and the sustained high
/// clocks a two-pass renderer needs.
pub const QUEST_VR: &[(&str, &str)] = &[
    ("horizonRefreshRate", "90.0"),
    ("renderScaleFactor", "1.0"),
    ("horizonFoveation", "LOW"),
    ("horizonPerformanceLevel", "SUSTAINED_HIGH"),
];

/// The battery saver's: 72 Hz, the lowest refresh rate without SpaceWarp's frame halving,
/// 80% of the recommended eye size on each side (64% of the pixels), HIGH foveation, and the
/// runtime's sustained low clocks, which that light frame still fills.
pub const QUEST_BATTERY_VR: &[(&str, &str)] = &[
    ("horizonRefreshRate", "72.0"),
    ("renderScaleFactor", "0.8"),
    ("horizonFoveation", "HIGH"),
    ("horizonPerformanceLevel", "SUSTAINED_LOW"),
];

/// The smoothest's: 120 Hz with 85% of the recommended eye size (72% of the pixels) and HIGH
/// foveation, at the sustained high clocks.
pub const QUEST_FAST_VR: &[(&str, &str)] = &[
    ("horizonRefreshRate", "120.0"),
    ("renderScaleFactor", "0.85"),
    ("horizonFoveation", "HIGH"),
    ("horizonPerformanceLevel", "SUSTAINED_HIGH"),
];

/// The sharpest's: 72 Hz with 120% of the recommended eye size (1.44 times the pixels,
/// supersampled down to the panel), LOW foveation, at the sustained high clocks.
pub const QUEST_QUALITY_VR: &[(&str, &str)] = &[
    ("horizonRefreshRate", "72.0"),
    ("renderScaleFactor", "1.2"),
    ("horizonFoveation", "LOW"),
    ("horizonPerformanceLevel", "SUSTAINED_HIGH"),
];

/// Every VR setting `preset` sets: those all Quest profiles share, then its own; `None` for a
/// preset that leaves the VR settings alone (the desktop's and Custom).
pub fn vr_values(preset: Preset) -> Option<impl Iterator<Item = (&'static str, &'static str)>> {
    let own = match preset {
        Preset::Quest => QUEST_VR,
        Preset::QuestBattery => QUEST_BATTERY_VR,
        Preset::QuestFast => QUEST_FAST_VR,
        Preset::QuestQuality => QUEST_QUALITY_VR,
        _ => return None,
    };
    Some(QUEST_COMMON_VR.iter().chain(own).copied())
}

/// The VR settings read when the headset's session or the renderer is made: a change to them,
/// a profile's included, shows at the next start. The refresh rate and the CPU and GPU levels
/// are asked again at once.
pub const RESTART_KEYS: &[&str] = &[
    "renderScaleFactor",
    "horizonFoveation",
    "horizonMultiview",
    "horizonNativeStereo",
    "horizonFoveatedMultiview",
    "horizonLeanOpaque",
    "horizonLeanCutout",
    "horizonOcclusionCulling",
];

/// The [`RESTART_KEYS`] whose value differs from the one the game started with, for the note
/// that asks for a restart only when one is needed.
pub fn restart_pending(s: &Settings) -> Vec<&'static str> {
    RESTART_KEYS
        .iter()
        .copied()
        .filter(|key| s.vr.raw_value(key) != s.startup_vr.raw_value(key))
        .collect()
}

/// What a Quest profile asks of the headset, for the line under the preset button: the refresh
/// rate (Hz), the eyes' resolution (percent of the recommended size), the foveation, the render
/// distance (chunks) and the CPU and GPU level.
pub struct QuestSummary {
    pub hz: f32,
    pub scale_percent: u32,
    pub foveation: &'static str,
    pub render_distance: i32,
    pub performance_level: &'static str,
}

/// [`QuestSummary`] of `preset`, from the same tables it applies; `None` for the others.
pub fn quest_summary(preset: Preset) -> Option<QuestSummary> {
    let t = table(preset)?;
    let mut out = QuestSummary {
        hz: 0.0,
        scale_percent: 0,
        foveation: "",
        render_distance: t.render_distance,
        performance_level: "",
    };
    for (key, value) in vr_values(preset)? {
        match key {
            "horizonRefreshRate" => out.hz = value.parse().unwrap_or_default(),
            "renderScaleFactor" => {
                out.scale_percent =
                    (value.parse::<f32>().unwrap_or_default() * 100.0).round() as u32
            }
            "horizonFoveation" => out.foveation = value,
            "horizonPerformanceLevel" => out.performance_level = value,
            _ => {}
        }
    }
    Some(out)
}

/// Sets what `preset`'s table names, in vanilla's options and Horizon's own.
pub fn apply_preset(preset: Preset, s: &mut Settings) {
    let Some(t) = table(preset) else { return };
    s.render_distance = t.render_distance;
    s.simulation_distance = t.simulation_distance;
    s.clouds = t.clouds.into();
    s.particles = t.particles;
    s.entity_shadows = t.entity_shadows;
    s.biome_blend = t.biome_blend;
    s.mipmap_levels = t.mipmap_levels;
    s.entity_distance = t.entity_distance;
    s.cutout_leaves = t.cutout_leaves;
    s.weather_radius = t.weather_radius;
    s.graphics_preset = "custom".into();
    let g = &mut s.horizon;
    g.preset = preset;
    g.lod_distance = t.lod_distance;
    g.cave_culling = true;
    g.gpu_culling = GpuCullingMode::Auto;
    g.entity_culling = EntityCullingMode::Asynchronous;
    g.particle_culling = ParticleCullingMode::Asynchronous;
    g.opaque_ice = t.opaque_ice;
    g.cache_shulker_boxes = true;
    g.cache_signs = true;
    g.cache_decorated_pots = true;
    g.cache_bells = true;
    g.cache_chests = true;
    g.cache_banners = true;
    g.cache_copper_golem_statues = true;
    g.chunk_updates = 0;
    g.upload_budget_kib = 0;
    g.sky = true;
    g.fog = true;
    g.weather = true;
    g.animated_textures = true;
    g.dither_cutout_mips = t.dither_cutout_mips;
    g.resolution_scale = t.resolution_scale;
    g.dynamic_resolution = false;
    g.fxaa = t.fxaa;
    g.taa = false;
    g.msaa4x = false;
    g.upscaling = Upscaling::Native;
    if let Some(values) = vr_values(preset) {
        // Improved Transparency would keep the world out of the single multiview pass too.
        s.improved_transparency = false;
        let vr = std::sync::Arc::make_mut(&mut s.vr);
        for (key, value) in values {
            vr.set(key, value);
        }
    }
}

#[cfg(test)]
mod quest_tests {
    use super::{Preset, apply_preset, quest_summary, restart_pending, vr_values};
    use crate::settings::Settings;
    use horizon_client_input::headset::VrSettings;

    const PROFILES: [Preset; 4] = [
        Preset::Quest,
        Preset::QuestBattery,
        Preset::QuestFast,
        Preset::QuestQuality,
    ];

    #[test]
    fn a_headset_offers_the_quest_profiles_and_a_desktop_does_not() {
        assert_eq!(Preset::HEADSET[..4], PROFILES);
        assert_eq!(Preset::HEADSET[4], Preset::Custom);
        for preset in PROFILES {
            assert!(!Preset::ALL.contains(&preset), "{preset:?}");
        }
        // Every preset is read back from its saved name, a desktop's chosen on a headset too.
        for preset in Preset::EVERY {
            assert_eq!(Preset::parse(preset.name()), preset);
        }
        assert_eq!(Preset::parse("quest"), Preset::Quest);
    }

    #[test]
    fn every_vr_value_of_the_quest_profiles_is_a_setting_it_accepts() {
        for preset in PROFILES {
            let mut vr = VrSettings::horizon();
            for (key, value) in vr_values(preset).unwrap() {
                assert!(vr.set(key, value), "{preset:?}: {key} refuses {value}");
            }
        }
        // The desktop's presets leave the VR settings alone.
        for preset in Preset::ALL {
            assert!(vr_values(preset).is_none(), "{preset:?}");
        }
    }

    #[test]
    fn the_quest_preset_turns_multiview_on_and_leaves_nothing_that_blocks_it() {
        let mut s = Settings {
            improved_transparency: true,
            horizon: crate::graphics::Graphics {
                fxaa: true,
                resolution_scale: 75,
                ..Default::default()
            },
            ..Default::default()
        };
        {
            let vr = std::sync::Arc::make_mut(&mut s.vr);
            vr.set("horizonMultiview", "false");
            vr.set("horizonNativeStereo", "false");
            vr.set("horizonRefreshRate", "120.0");
        }
        for preset in PROFILES {
            apply_preset(preset, &mut s);
            assert_eq!(s.horizon.preset, preset);
            assert!(!s.improved_transparency);
            assert!(!s.horizon.fxaa && !s.horizon.taa && !s.horizon.msaa4x);
            assert_eq!(s.horizon.resolution_scale, 100);
            assert!(s.vr.bool("horizonMultiview") && s.vr.bool("horizonNativeStereo"));
            for (key, value) in vr_values(preset).unwrap() {
                let mut wanted = VrSettings::horizon();
                wanted.set(key, value);
                assert_eq!(
                    s.vr.raw_value(key),
                    wanted.raw_value(key),
                    "{preset:?} {key}"
                );
            }
        }
        // Another preset leaves the VR settings as the last profile left them.
        apply_preset(Preset::Balanced, &mut s);
        assert!(s.vr.bool("horizonMultiview"));
        assert!((s.vr.float("horizonRefreshRate") - 72.0).abs() < 1e-3);
    }

    #[test]
    fn each_quest_profile_sets_its_refresh_rate_resolution_foveation_and_clocks() {
        let row = |preset| {
            let q = quest_summary(preset).unwrap();
            (
                q.hz,
                q.scale_percent,
                q.foveation,
                q.render_distance,
                q.performance_level,
            )
        };
        assert_eq!(row(Preset::Quest), (90.0, 100, "LOW", 12, "SUSTAINED_HIGH"));
        assert_eq!(
            row(Preset::QuestBattery),
            (72.0, 80, "HIGH", 8, "SUSTAINED_LOW")
        );
        assert_eq!(
            row(Preset::QuestFast),
            (120.0, 85, "HIGH", 8, "SUSTAINED_HIGH")
        );
        assert_eq!(
            row(Preset::QuestQuality),
            (72.0, 120, "LOW", 12, "SUSTAINED_HIGH")
        );
        assert!(quest_summary(Preset::Ultra).is_none());
        assert!(quest_summary(Preset::Custom).is_none());
    }

    #[test]
    fn a_restart_is_asked_only_for_what_the_running_session_cannot_take() {
        let mut s = Settings::default();
        apply_preset(Preset::Quest, &mut s);
        // The game started with the balanced profile.
        s.startup_vr = s.vr.clone();
        assert!(restart_pending(&s).is_empty());
        // The battery saver changes the eyes' size and the foveation, which wait for a restart;
        // its refresh rate and clocks are asked at once.
        apply_preset(Preset::QuestBattery, &mut s);
        assert_eq!(
            restart_pending(&s),
            ["renderScaleFactor", "horizonFoveation"]
        );
        // Back to the profile it started with: nothing to restart for.
        apply_preset(Preset::Quest, &mut s);
        assert!(restart_pending(&s).is_empty());
        // The smoothest from the battery saver's start: only the eyes' size differs.
        apply_preset(Preset::QuestBattery, &mut s);
        s.startup_vr = s.vr.clone();
        apply_preset(Preset::QuestFast, &mut s);
        assert_eq!(restart_pending(&s), ["renderScaleFactor"]);
    }
}
