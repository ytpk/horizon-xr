// SPDX-License-Identifier: LGPL-3.0-or-later
//! Typed views of the enum settings of `org.vivecraft.client_vr.settings.VRSettings`
//! (`HUDLock`, `FreeMove`, `RealisticJump`, `WeaponCollision`, `InertiaFactor`, `BowMode`...)
//! and the helpers on `VRSettings` that read them (`getVrFreeMoveMode`).
//! Copyright (c) Vivecraft contributors; LGPL-3.0-or-later (see LICENSE-LGPL-3.0).

use crate::settings::VrSettings;

/// `VRSettings.HUDLock`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudLock {
    Wrist,
    Hand,
    Head,
}

/// `VRSettings.FreeMove`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FreeMove {
    Controller,
    Hmd,
    RunInPlace,
    Room,
    Waist,
    /// Only for flying: use the walking mode.
    Auto,
}

/// `RealisticJump` and `WeaponCollision`: off, on, or decided by the game mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tri {
    Off,
    On,
    Auto,
}

/// `VRSettings.BowMode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BowMode {
    Off,
    Vanilla,
    On,
}

/// Horizon's `horizonArmHudContent`: what the HUD keeps while it rides on an arm (the wrist and
/// hand modes). Vivecraft puts the whole HUD there; a player who touches the hotbar on the arm
/// may want that row alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmHud {
    /// The whole HUD, as Vivecraft's wrist and hand HUDs.
    Full,
    /// The hotbar and the bars over it: health, armour, food, air, the mount's hearts, the
    /// experience (or jump, or locator) bar, and the held item's name.
    HotbarAndBars,
    /// The hotbar alone, with the off-hand slot.
    Hotbar,
}

impl ArmHud {
    /// Whether the vanilla HUD layer `layer` (`minecraft:hotbar`...) is drawn: the others (status
    /// effects, boss bars, titles, the action bar's messages, the scoreboard, subtitles, the
    /// player list, the mods' layers and widgets) are left out of a trimmed arm.
    pub fn keeps_layer(self, layer: &str) -> bool {
        match self {
            ArmHud::Full => true,
            ArmHud::HotbarAndBars => matches!(
                layer,
                "minecraft:hotbar"
                    | "minecraft:player_health"
                    | "minecraft:vehicle_health"
                    | "minecraft:contextual_info_bar"
                    | "minecraft:selected_item_name"
                    | "minecraft:spectator_tooltip"
            ),
            ArmHud::Hotbar => layer == "minecraft:hotbar",
        }
    }
    /// Whether the bars over the hotbar are drawn (the mount's hearts draw outside any layer).
    pub fn keeps_bars(self) -> bool {
        self != ArmHud::Hotbar
    }
}

/// `VRSettings.RenderPointerElement`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerElement {
    Always,
    WithHud,
    Never,
}

fn tri(name: &str) -> Tri {
    match name {
        "ON" => Tri::On,
        "AUTO" => Tri::Auto,
        _ => Tri::Off,
    }
}

impl VrSettings {
    pub fn seated(&self) -> bool {
        self.bool("seated")
    }
    /// `reverseHands`: the left controller is the main hand.
    pub fn left_handed(&self) -> bool {
        self.bool("reverseHands")
    }
    pub fn hud_lock(&self) -> HudLock {
        match self.enum_name("vrHudLockMode") {
            "HAND" => HudLock::Hand,
            "HEAD" => HudLock::Head,
            _ => HudLock::Wrist,
        }
    }
    /// Whether the HUD hangs in front of the eyes: locked to the head, or seated (which always
    /// locks it there, `GuiHandler.extractGui`). Otherwise it rides on an arm.
    pub fn hud_on_head(&self) -> bool {
        self.seated() || self.hud_lock() == HudLock::Head
    }
    /// Horizon's `horizonHudArm`: the HUD rides on the right arm in the wrist and hand modes, the
    /// left one otherwise. Vivecraft always puts it on the off hand (`MCVR.getAimRotation(1)`),
    /// the left one unless the hands are reversed.
    pub fn hud_on_right_arm(&self) -> bool {
        self.enum_name("horizonHudArm") == "RIGHT"
    }
    /// Whether the HUD's arm is the main hand's: then the off hand touches its hotbar
    /// (`InteractiveHotbarModule` touches it with the main hand, which holds no HUD there).
    pub fn hud_on_main_arm(&self) -> bool {
        self.hud_on_right_arm() != self.left_handed()
    }
    /// What the HUD shows (`horizonArmHudContent`): on an arm, what the player kept; in front of
    /// the eyes, all of it.
    pub fn arm_hud(&self) -> ArmHud {
        if self.hud_on_head() {
            return ArmHud::Full;
        }
        match self.enum_name("horizonArmHudContent") {
            "HOTBAR_BARS" => ArmHud::HotbarAndBars,
            "HOTBAR" => ArmHud::Hotbar,
            _ => ArmHud::Full,
        }
    }
    fn free_move_of(&self, key: &str) -> FreeMove {
        match self.enum_name(key) {
            "HMD" => FreeMove::Hmd,
            "RUN_IN_PLACE" => FreeMove::RunInPlace,
            "ROOM" => FreeMove::Room,
            "WAIST" => FreeMove::Waist,
            "AUTO" => FreeMove::Auto,
            _ => FreeMove::Controller,
        }
    }
    /// `VRSettings.getVrFreeMoveMode`: the mode for walking, or for flying and swimming.
    pub fn free_move_mode(&self, fly_swimming: bool) -> FreeMove {
        let fly = self.free_move_of("vrFreeMoveFlyMode");
        if fly_swimming && fly != FreeMove::Auto {
            fly
        } else {
            self.free_move_of("vrFreeMoveMode")
        }
    }
    pub fn realistic_jump(&self) -> Tri {
        tri(self.enum_name("realisticJumpEnabled"))
    }
    pub fn weapon_collision(&self) -> Tri {
        tri(self.enum_name("weaponCollisionNew"))
    }
    pub fn bow_mode(&self) -> BowMode {
        match self.enum_name("bowMode") {
            "OFF" => BowMode::Off,
            "VANILLA" => BowMode::Vanilla,
            _ => BowMode::On,
        }
    }
    /// `InertiaFactor.getFactor`.
    pub fn inertia_factor(&self) -> f32 {
        match self.enum_name("inertiaFactor") {
            "NONE" => 1.0 / 0.01,
            "LARGE" => 0.25,
            "MASSIVE" => 1.0 / 16.0,
            _ => 1.0,
        }
    }
    pub fn crosshair_mode(&self) -> PointerElement {
        pointer(self.enum_name("renderInGameCrosshairMode"))
    }
    pub fn block_outline_mode(&self) -> PointerElement {
        pointer(self.enum_name("renderBlockOutlineMode"))
    }
    /// The aim device is the head, not the controller.
    pub fn aim_with_hmd(&self) -> bool {
        self.enum_name("aimDevice") == "HMD"
    }
}

fn pointer(name: &str) -> PointerElement {
    match name {
        "WITH_HUD" => PointerElement::WithHud,
        "NEVER" => PointerElement::Never,
        _ => PointerElement::Always,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_views_read_the_enum_settings() {
        let mut s = VrSettings::default();
        assert_eq!(s.hud_lock(), HudLock::Wrist);
        assert_eq!(s.free_move_mode(false), FreeMove::Controller);
        // The default fly mode is AUTO: flying uses the walking mode.
        assert_eq!(s.free_move_mode(true), FreeMove::Controller);
        s.set("vrFreeMoveFlyMode", "HMD");
        assert_eq!(s.free_move_mode(true), FreeMove::Hmd);
        assert_eq!(s.free_move_mode(false), FreeMove::Controller);
        s.set("inertiaFactor", "LARGE");
        assert_eq!(s.inertia_factor(), 0.25);
        assert_eq!(s.bow_mode(), BowMode::On);
    }

    #[test]
    fn the_hud_arm_is_the_off_hands_unless_it_is_moved_to_the_main_one() {
        let mut s = VrSettings::default();
        // On the left arm, the off hand's for a right-handed player; the main hand touches.
        assert!(!s.hud_on_head());
        assert!(!s.hud_on_right_arm());
        assert!(!s.hud_on_main_arm());
        s.set("horizonHudArm", "RIGHT");
        assert!(s.hud_on_main_arm());
        // Reversed hands: the left arm is the main hand's, the right one the off hand's.
        s.set_bool("reverseHands", true);
        assert!(!s.hud_on_main_arm());
        s.set("horizonHudArm", "LEFT");
        assert!(s.hud_on_main_arm());
        // Seated, or locked to the head, the HUD is in front of the eyes.
        s.set("vrHudLockMode", "HEAD");
        assert!(s.hud_on_head());
        s.set("vrHudLockMode", "HAND");
        assert!(!s.hud_on_head());
        s.set_bool("seated", true);
        assert!(s.hud_on_head());
    }

    #[test]
    fn an_arm_keeps_the_hotbar_alone_or_with_its_bars_and_the_head_keeps_everything() {
        let mut s = VrSettings::default();
        // By default the arm holds the whole HUD, as Vivecraft's wrist HUD.
        assert_eq!(s.arm_hud(), ArmHud::Full);
        assert!(s.arm_hud().keeps_layer("minecraft:boss_overlay"));
        s.set("horizonArmHudContent", "HOTBAR_BARS");
        let bars = s.arm_hud();
        assert_eq!(bars, ArmHud::HotbarAndBars);
        for layer in [
            "minecraft:hotbar",
            "minecraft:player_health",
            "minecraft:contextual_info_bar",
            "minecraft:selected_item_name",
        ] {
            assert!(bars.keeps_layer(layer), "{layer}");
        }
        for layer in [
            "minecraft:effects",
            "minecraft:boss_overlay",
            "minecraft:overlay_message",
            "minecraft:title",
            "minecraft:scoreboard_sidebar",
            "minecraft:tab_list",
            "example:minimap",
        ] {
            assert!(!bars.keeps_layer(layer), "{layer}");
        }
        assert!(bars.keeps_bars());
        s.set("horizonArmHudContent", "HOTBAR");
        let hotbar = s.arm_hud();
        assert!(hotbar.keeps_layer("minecraft:hotbar"));
        assert!(!hotbar.keeps_layer("minecraft:player_health"));
        assert!(!hotbar.keeps_bars());
        // In front of the eyes the HUD is whole, whatever the arm's choice.
        s.set("vrHudLockMode", "HEAD");
        assert_eq!(s.arm_hud(), ArmHud::Full);
        s.set("vrHudLockMode", "HAND");
        assert_eq!(s.arm_hud(), ArmHud::Hotbar);
        s.set_bool("seated", true);
        assert_eq!(s.arm_hud(), ArmHud::Full);
    }
}
