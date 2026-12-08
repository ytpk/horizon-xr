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
        Preset::Custom => return None,
    })
}

/// The VR settings the Quest 3/3S preset sets with its table: the single stereo pass straight
/// into the runtime's two-layer images (+40% frames at 16 chunks on a Quest 3), the refresh rate
/// that distance holds wherever the player looks: 90 Hz, 11.1 ms a frame (120 Hz held a still
/// view with 2 ms to spare, but a player's world seen from a hill took 9 to 11 ms of GPU and
/// ran at 80 of 120 frames, which judders), the runtime's recommended eye size,
/// and LOW fixed foveation kept in that pass: nearly all of HIGH's 0.6 ms, for lens edges that
/// look nearly the same in a screenshot (read at the next start), and occlusion culling (also
/// read at the next start: up to 4 ms a frame less where the view is blocked).
pub const QUEST_VR: &[(&str, &str)] = &[
    ("horizonMultiview", "true"),
    ("horizonNativeStereo", "true"),
    ("horizonRefreshRate", "90.0"),
    ("renderScaleFactor", "1.0"),
    ("horizonLeanOpaque", "true"),
    ("horizonLeanCutout", "true"),
    ("horizonFoveation", "LOW"),
    ("horizonFoveatedMultiview", "true"),
    ("horizonOcclusionCulling", "true"),
];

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
    if preset == Preset::Quest {
        // Improved Transparency would keep the world out of the single multiview pass too.
        s.improved_transparency = false;
        let vr = std::sync::Arc::make_mut(&mut s.vr);
        for (key, value) in QUEST_VR {
            vr.set(key, value);
        }
    }
}

#[cfg(test)]
mod quest_tests {
    use super::{Preset, QUEST_VR, apply_preset};
    use crate::settings::Settings;
    use horizon_client_input::headset::VrSettings;

    #[test]
    fn a_headset_offers_the_quest_preset_first_and_a_desktop_does_not() {
        assert_eq!(Preset::HEADSET[0], Preset::Quest);
        assert_eq!(Preset::HEADSET[1..], Preset::ALL);
        assert_eq!(Preset::parse("quest"), Preset::Quest);
        assert_eq!(Preset::parse(Preset::Quest.name()), Preset::Quest);
    }

    #[test]
    fn every_vr_value_of_the_quest_preset_is_a_setting_it_accepts() {
        let mut vr = VrSettings::horizon();
        for (key, value) in QUEST_VR {
            assert!(vr.set(key, value), "{key} refuses {value}");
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
        apply_preset(Preset::Quest, &mut s);
        assert_eq!(s.horizon.preset, Preset::Quest);
        assert!(!s.improved_transparency);
        assert!(!s.horizon.fxaa && !s.horizon.taa && !s.horizon.msaa4x);
        assert_eq!(s.horizon.resolution_scale, 100);
        assert!(s.vr.bool("horizonMultiview") && s.vr.bool("horizonNativeStereo"));
        for (key, value) in QUEST_VR {
            let mut wanted = VrSettings::horizon();
            wanted.set(key, value);
            assert_eq!(s.vr.raw_value(key), wanted.raw_value(key), "{key}");
        }
        // Another preset leaves the VR settings as the Quest's left them.
        apply_preset(Preset::Balanced, &mut s);
        assert!(s.vr.bool("horizonMultiview"));
    }
}
