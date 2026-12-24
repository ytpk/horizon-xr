// SPDX-License-Identifier: LGPL-3.0-or-later
// Derived from Vivecraft (branch Multiloader-26.3, commit d59319063068): RadialHandler.java,
// GuiRadial.java, TwoHandedScreen.java, MCVR.java (the radial key, the menu button, rotation, the
// quick torch, the player list), KeybindHandler.java (the quick commands), VRInputAction.java
// (holdBinding). Copyright (c) Vivecraft contributors; LGPL-3.0-or-later.
//! Vivecraft's radial menu in a headset. The `questBindRadial` button opens a ring of up to 14
//! buttons (`vrRadialButtons`), each running the key binding its slot holds (`vrRadialItems`, or
//! `vrRadialItemsAlt` while a pointing hand's grip is held). The ring is a panel of its own
//! (`headset::OVERLAY_RADIAL`), fixed in the room where it opened: 0.6 m ahead of the controller
//! that opened it in hold mode (`radialModeHold`), else 1 m ahead of the head, as large as
//! Vivecraft draws it. The game goes on behind it: the player keeps moving and turning, and the
//! HUD hides until it closes.
//!
//! Hold mode: letting go of the button clicks what the opening hand points at, or repeats the
//! last click when the button was only tapped (`radialRepeat`). Press mode: the triggers click,
//! and the button (or the menu button) closes it. A screen or Vivecraft's keyboard opening closes
//! it too. While a hand points at the menu its trigger is the menu's (`isPriorityOnController`):
//! it neither attacks nor uses, and the press that clicked a button opening a screen clicks
//! nothing in that screen; a trigger already held as the ray comes onto the menu (mining) stays
//! the game's until it is let go.
//!
//! A button holds a binding the game reads as held (moving, jumping, sneaking, sprinting, the
//! player list, Highlight Players, the toolbar activators) until it is clicked again, or until
//! another input sets it up (`VRInputAction.tick` drops a hold whose binding is no longer down),
//! and presses the others once; a debug binding runs its F3 combination. Vivecraft's own keys run here: the
//! rotations, the quick torch, the player list and the quick commands. The handheld camera is not
//! ported, so its slot shows no button, nor does a debug binding the game has no F3 combination
//! for.
use super::{Game, Screen};
use glam::{Quat, Vec3};
use horizon_client::debug_keys::DebugAction;
use horizon_client::gamepad::Route;
use horizon_client::held::Source;
use horizon_client::hud::{GuiScale, HudBatch};
use horizon_client::{headset, keybinds, ui};
use horizon_vivecraft::radial;
use horizon_vivecraft::settings::VrSettings;
use horizon_vivecraft::vr_data::RoomPose;
use std::time::Instant;

/// The bindings the game reads as held (`KeyMapping.isDown`) and never takes clicks of: a button
/// holds one down until it is clicked again (`holdBinding`, `stopHoldingBinding`).
const HELD: &[&str] = &[
    "key.forward",
    "key.left",
    "key.back",
    "key.right",
    "key.jump",
    "key.sneak",
    "key.sprint",
    "key.playerlist",
];

/// Held bindings the game reads by their mapping (`mapped_key_down`) rather than by a key a press
/// could hold (Highlight Players has no key by default): a button keeps them down in the menu's
/// own list until it is clicked again.
const MAPPED: &[&str] = &[
    "key.spectatorOutlines",
    "key.saveToolbarActivator",
    "key.loadToolbarActivator",
];

/// The torches the quick torch places (`BlockItem` of a `TorchBlock`: the standing torch's item
/// places the wall torch too; the redstone torch is no `TorchBlock`).
const TORCHES: &[&str] = &[
    "minecraft:torch",
    "minecraft:soul_torch",
    "minecraft:copper_torch",
];

/// The radial menu, and what outlives it.
#[derive(Default)]
pub(super) struct RadialState {
    shown: bool,
    /// The hand (0 main, 1 off) whose button opened it: in hold mode, the one whose pointer the
    /// release clicks.
    hand: usize,
    /// Where it hangs in the room (not from the rest point, which follows room-scale walking),
    /// and how wide it is there.
    room_at: Vec3,
    rotation: Quat,
    width: f32,
    opened: Option<Instant>,
    /// The alternate set shows (`setShift`), held by these hands' grips.
    shift: bool,
    shift_by: [bool; 2],
    /// Each hand's (main, off) pointer on the panel in GUI pixels, and how far away the panel is.
    pointer: [Option<([f32; 2], f32)>; 2],
    /// The button each pointer is on.
    hover: [Option<usize>; 2],
    /// The size in GUI pixels of the image drawn last.
    batch: [f32; 2],
    /// The radial button, each trigger and each grip were down last frame.
    key_down: bool,
    triggers: [bool; 2],
    grips: [bool; 2],
    /// The menu's triggers and grips (`isPriorityOnController`): neither attacks, uses nor opens
    /// a hotbar wheel. A pointing hand's trigger is taken before it is pressed, a grip as it
    /// shows the other set; either stays taken until it is let go.
    trigger_taken: [bool; 2],
    grip_taken: [bool; 2],
    /// Each trigger as the pad holds it (`Edges::update`: pressed from the threshold, held down
    /// to a tenth under it), from the controller's own value.
    pub(super) pad_triggers: [bool; 2],
    /// `LAST_PRESS`: the GUI point of the last click, which a tap repeats.
    last_press: Option<[f32; 2]>,
    /// Smooth rotation left and right held by a button (`vrWorldRotationIncrement` 0).
    rotating: [bool; 2],
    last_frame: Option<Instant>,
    /// Vivecraft's player list, shown by its key until pressed again.
    player_list: bool,
    /// The [`MAPPED`] bindings a button holds down.
    held: Vec<&'static str>,
    /// The slot to go back to once a tick has used the quick torch.
    torch_restore: Option<usize>,
}

/// A button of the ring.
struct RadialButton {
    name: &'static str,
    label: String,
    /// `[x, y, width, height]` in GUI pixels.
    rect: [f32; 4],
    held: bool,
}

/// The binding a slot names, as the game knows it (Vivecraft matches names ignoring case): one of
/// Vivecraft's keys this port runs, or a vanilla mapping. None leaves the slot without a button.
fn binding(name: &str) -> Option<&'static str> {
    if name.is_empty() || name.eq_ignore_ascii_case("vivecraft.key.toggleHandheldCam") {
        return None;
    }
    radial::VIVECRAFT_ACTIONS
        .iter()
        .copied()
        .chain(keybinds::MAPPINGS.iter().map(|m| m.0))
        .find(|known| known.eq_ignore_ascii_case(name))
        .filter(|known| !idle_debug(known))
}

/// The F3 combination a debug binding runs (`handleDebugKeys`; `VRInputAction.pressKey` holds F3
/// with the binding's key).
fn debug_action(name: &str) -> Option<DebugAction> {
    horizon_client::debug_keys::ACTIONS
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, action)| *action)
}

/// A debug binding the game has no F3 combination for (the crash, F3 itself): its button would
/// only press a bare key, which does something else.
fn idle_debug(name: &str) -> bool {
    keybinds::MAPPINGS
        .iter()
        .any(|m| m.0 == name && m.2 == "debug")
        && name != "key.debug.overlay"
        && debug_action(name).is_none()
}

/// The button under a GUI point.
fn button_at(buttons: &[RadialButton], [x, y]: [f32; 2]) -> Option<usize> {
    buttons.iter().position(|b| {
        let [bx, by, w, h] = b.rect;
        x >= bx && x < bx + w && y >= by && y < by + h
    })
}

impl Game<'_> {
    /// Each frame in a headset, before the game menu's button, the hotbar wheels and the
    /// trackers: the radial button opens and closes the menu; while it shows, each hand's ray
    /// points on it, a pointing hand's grip shows the other set, and the button's release (hold
    /// mode) or a trigger (press mode) clicks.
    pub(super) fn vr_radial_frame(&mut self, menu: bool) {
        let settings = headset::settings();
        let hands = headset::hand_buttons();
        let key =
            horizon_client_input::vr_bindings::held(&settings, "questBindRadial", hands, false);
        let triggers = hands.map(|b| b.trigger > 0.5);
        let grips = hands.map(|b| b.grip > 0.5);
        let (press_level, release_level) = self.vr_trigger_levels();
        let let_go = self.vr_trigger_let_go();
        let state = &mut self.pad.headset.radial;
        let pressed = key && !state.key_down;
        state.key_down = key;
        let was_triggers = std::mem::replace(&mut state.triggers, triggers);
        let was_grips = std::mem::replace(&mut state.grips, grips);
        for h in 0..2 {
            let level = hands[h].trigger;
            state.pad_triggers[h] = level
                >= if state.pad_triggers[h] {
                    release_level
                } else {
                    press_level
                };
            // A taken trigger stays the menu's until neither the pad nor the readers of a half
            // pull (a screen's pointer, the active hand) would see it, so neither the rest of its
            // press nor a slow release reaches the game.
            state.trigger_taken[h] &= level >= let_go;
            state.grip_taken[h] &= grips[h];
        }
        // A screen lets go of what the buttons hold (`KeyMapping.releaseAll`).
        if menu {
            state.held.clear();
        }
        self.vr_radial_rotate(&settings, menu);
        // `setOverlayShowing` refuses when seated, and `onScreenChanged` closes it for any
        // screen (death's, the chat's, a container's, the pause menu).
        let can_show = !menu
            && !settings.seated()
            && self.player.is_some()
            && self.title.is_none()
            && self.screen == Screen::Playing;
        if !can_show {
            if self.pad.headset.radial.shown {
                self.vr_radial_close();
            }
            return;
        }
        // `keyRadialMenu.consumeClick`: a press shows it, or hides it in press mode.
        if pressed {
            if !self.pad.headset.radial.shown {
                self.vr_radial_open(&settings);
                // The press that opened it is only that: it neither clicks nor shows the other
                // set.
                return;
            }
            // On a trigger or grip of a hand that points at the menu the radial key clicks or
            // shows the other set instead (`keyboardClick` and `keyboardShift` come first on
            // that controller).
            if !self.vr_radial_key_on_menu(&settings) {
                self.vr_radial_close();
            }
        }
        if !self.pad.headset.radial.shown {
            return;
        }
        // The menu button closes it, and opens no game menu.
        if headset::take_game_menu() {
            self.vr_radial_close();
            return;
        }
        let Some((pos, rot, width, height)) = self.vr_radial_panel() else {
            return;
        };
        let batch = self.vr_radial_batch_size();
        let buttons = self.vr_radial_buttons(&settings, batch);
        let poses = [headset::main_hand(), headset::off_hand()];
        for h in 0..2 {
            let pointer = poses[h].and_then(|hand| {
                let ([u, v], distance) = horizon_visor::keyboard::ray_uv(
                    hand.aim.0,
                    hand.aim.1 * Vec3::NEG_Z,
                    pos,
                    rot,
                    width,
                    height,
                )?;
                Some(([u * batch[0], v * batch[1]], distance))
            });
            let hover = pointer.and_then(|(at, _)| button_at(&buttons, at));
            let state = &mut self.pad.headset.radial;
            // `TwoHandedScreen`: a pulse as a pointer comes onto another button.
            if hover.is_some() && hover != state.hover[h] {
                headset::pulse(h == 0, 0.12, 0.01);
            }
            state.pointer[h] = pointer;
            state.hover[h] = hover;
            // `isPriorityOnController`: a hand that points at the menu gives it its trigger before
            // the press, so the game never sees it; one the pad already holds as the ray comes
            // onto the menu (mining) stays the game's.
            if pointer.is_some() && !state.pad_triggers[h] {
                state.trigger_taken[h] = true;
            }
            // `KEY_KEYBOARD_SHIFT` of a pointing hand: its grip shows the other set while held.
            if pointer.is_some() && grips[h] && !was_grips[h] {
                state.shift = true;
                state.shift_by[h] = true;
                state.grip_taken[h] = true;
            }
            if !grips[h] && state.shift_by[h] {
                state.shift = false;
                state.shift_by[h] = false;
            }
        }
        if settings.bool("radialModeHold") {
            if key {
                return;
            }
            // Let go: the opening hand's pointer clicks, or a tap repeats the last click.
            let state = &self.pad.headset.radial;
            let h = state.hand;
            let point = radial::release_point(
                state.pointer[h].map(|(at, _)| at),
                state.hover[h].is_some(),
                state.last_press,
                settings.bool("radialRepeat"),
                state.opened.map_or(radial::REPEAT_WINDOW, |t| t.elapsed()),
            );
            self.vr_radial_close();
            self.vr_radial_click(point, &buttons);
            return;
        }
        // Press mode: a trigger clicks under its hand's pointer (`KEY_KEYBOARD_CLICK`).
        for h in 0..2 {
            let Some((at, _)) = self.pad.headset.radial.pointer[h] else {
                continue;
            };
            if triggers[h] && !was_triggers[h] {
                self.pad.headset.radial.trigger_taken[h] = true;
                self.vr_radial_click(Some(at), &buttons);
                if !self.pad.headset.radial.shown {
                    return;
                }
            }
        }
    }

    /// The pad's trigger levels (`Edges::update`): a trigger presses from the threshold and lets
    /// go a tenth under it (at least 0.05).
    fn vr_trigger_levels(&self) -> (f32, f32) {
        let press = self.settings.controller.trigger_threshold;
        (press, (press - 0.1).max(0.05))
    }

    /// The level under which neither the pad nor a reader of a half pull sees a trigger down.
    pub(super) fn vr_trigger_let_go(&self) -> f32 {
        self.vr_trigger_levels().1.min(0.5)
    }

    /// Whether the radial key is a trigger or grip of a hand that pointed at the menu last frame.
    fn vr_radial_key_on_menu(&self, settings: &VrSettings) -> bool {
        let source = settings.enum_name("questBindRadial");
        (source.ends_with("_TRIGGER") || source.ends_with("_GRIP"))
            && horizon_client_input::vr_bindings::hand(settings, "questBindRadial")
                .is_some_and(|h| self.pad.headset.radial.pointer[h].is_some())
    }

    /// `setOverlayShowing(true)`: shown at the hand whose button opened it (`orientOverlay`).
    fn vr_radial_open(&mut self, settings: &VrSettings) {
        let Some(room) = headset::room() else {
            return;
        };
        let hand = horizon_client_input::vr_bindings::hand(settings, "questBindRadial").unwrap_or(0);
        // The room's controllers are the physical left and right ones.
        let physical = usize::from(settings.left_handed() == (hand == 1));
        let hmd = RoomPose {
            pos: room.head.0,
            rot: room.head.1,
        };
        let controller = room.aim[physical].map_or(hmd, |(pos, rot)| RoomPose { pos, rot });
        let placement = horizon_vivecraft::gui::place_radial(settings, &hmd, &controller);
        let state = &mut self.pad.headset.radial;
        state.shown = true;
        state.hand = hand;
        state.room_at = placement.centre();
        state.rotation = placement.rot;
        state.width = placement.width();
        state.opened = Some(Instant::now());
        state.shift = false;
        state.shift_by = [false; 2];
        state.pointer = [None; 2];
        state.hover = [None; 2];
    }

    /// `setOverlayShowing(false)`. What its buttons hold stays held, and a trigger still pressed
    /// on it stays the menu's until it is let go.
    pub(super) fn vr_radial_close(&mut self) {
        let hands = headset::hand_buttons();
        let let_go = self.vr_trigger_let_go();
        let state = &mut self.pad.headset.radial;
        state.shown = false;
        state.shift = false;
        state.shift_by = [false; 2];
        state.pointer = [None; 2];
        state.hover = [None; 2];
        for h in 0..2 {
            state.trigger_taken[h] &= hands[h].trigger >= let_go;
        }
        headset::set_overlay_at(headset::OVERLAY_RADIAL, None);
    }

    /// The menu shows: the HUD does not (`renderGui` is off while the radial shows).
    pub(super) fn vr_radial_shown(&self) -> bool {
        self.pad.headset.radial.shown && headset::active()
    }

    /// The triggers the menu took (main, off): no attack, no use, no click on a screen.
    pub(super) fn vr_radial_triggers(&self) -> [bool; 2] {
        self.pad.headset.radial.trigger_taken
    }

    /// The grips the menu took (main, off): no hotbar wheel.
    pub(super) fn vr_radial_grips(&self) -> [bool; 2] {
        self.pad.headset.radial.grip_taken
    }

    /// Whether a radial button holds `mapping` down (Highlight Players, the toolbar activators).
    pub(super) fn vr_radial_holds(&self, mapping: &str) -> bool {
        self.pad.headset.radial.held.contains(&mapping)
    }

    /// How far each hand's ray (main, off) runs to the menu, for drawing it.
    pub(super) fn vr_radial_ray_lengths(&self) -> [Option<f32>; 2] {
        let state = &self.pad.headset.radial;
        if !state.shown {
            return [None; 2];
        }
        state.pointer.map(|p| p.map(|(_, distance)| distance))
    }

    /// Vivecraft's player list key shows the list until pressed again.
    pub(super) fn vr_player_list(&self) -> bool {
        self.pad.headset.radial.player_list && headset::active()
    }

    /// The tick that used the quick torch is over: back to the slot the player had.
    pub(super) fn vr_radial_tick_done(&mut self) {
        if let Some(slot) = self.pad.headset.radial.torch_restore.take() {
            self.hotbar_presses.push(slot);
        }
    }

    /// The panel's place in the play space (from the rest point) and its size in metres.
    fn vr_radial_panel(&self) -> Option<(Vec3, Quat, f32, f32)> {
        let state = &self.pad.headset.radial;
        let room = headset::room()?;
        let scale = headset::world_scale();
        let width = state.width * scale;
        Some((
            (state.room_at - room.rest) * scale + Vec3::Y * ((scale - 1.0) * room.rest.y),
            state.rotation,
            width,
            width * 9.0 / 16.0,
        ))
    }

    /// The GUI size the menu is laid out in: the last image's, or the one it will have.
    fn vr_radial_batch_size(&self) -> [f32; 2] {
        let batch = self.pad.headset.radial.batch;
        if batch[0] > 0.0 {
            batch
        } else {
            let gui = HudBatch::new(Self::vr_radial_image(), Self::vr_radial_gui_scale());
            [gui.width, gui.height]
        }
    }

    /// The overlay images' size (`headset` makes every overlay 1280 by 720).
    fn vr_radial_image() -> [u32; 2] {
        [1280, 720]
    }

    /// `UI.init(SCALED_WIDTH_MAX, SCALED_HEIGHT_MAX)`: the menu is laid out at the largest GUI
    /// scale, whatever the player's (427 by 240 GUI pixels on its image).
    fn vr_radial_gui_scale() -> GuiScale {
        GuiScale {
            requested: 0,
            unicode: false,
        }
    }

    /// `GuiRadial.init`: a button for each slot up to `vrRadialButtons` that names a binding,
    /// labelled with its name; a hotbar slot's with the item in it (`radialShowItems`).
    fn vr_radial_buttons(&self, settings: &VrSettings, batch: [f32; 2]) -> Vec<RadialButton> {
        let count = usize::try_from(settings.int("vrRadialButtons"))
            .unwrap_or(radial::SLOTS)
            .min(radial::SLOTS);
        let items = radial::items(settings, self.pad.headset.radial.shift);
        // `width / 2` of the scaled GUI, in whole pixels.
        let centre = [(batch[0] / 2.0) as i32, (batch[1] / 2.0) as i32];
        let atlas = &self.gui.atlas;
        items
            .iter()
            .take(count)
            .enumerate()
            .filter_map(|(i, item)| {
                let name = binding(item)?;
                let label = self.vr_radial_label(settings, name);
                let width = radial::button_width(HudBatch::text_width(atlas, &label).ceil() as i32);
                let rect = radial::button_rect(i, count, width, centre).map(|v| v as f32);
                Some(RadialButton {
                    name,
                    label,
                    rect,
                    held: self.vr_radial_binding_down(name),
                })
            })
            .collect()
    }

    /// A button's label: the binding's name, or "N: item xC" for a hotbar slot's
    /// (`radialShowItems`).
    fn vr_radial_label(&self, settings: &VrSettings, name: &str) -> String {
        if settings.bool("radialShowItems")
            && self.player.is_some()
            && let Some(n) = name
                .strip_prefix("key.hotbar.")
                .and_then(|n| n.parse::<usize>().ok())
                .filter(|n| (1..=9).contains(n))
        {
            let item = match self.stack_in(n - 1).filter(|s| s.count > 0) {
                Some(stack) => {
                    let mut text = self.stack_display_name(stack).plain();
                    if stack.count > 1 {
                        text.push_str(&format!(" x{}", stack.count));
                    }
                    text
                }
                None => horizon_client::lang::get("vivecraft.gui.radial.empty"),
            };
            return format!("{n}: {item}");
        }
        horizon_client::lang::get(name)
    }

    /// Whether a binding is down (`isDown || isKeyDown`): its label is green, and its button lets
    /// go of it rather than pressing it.
    fn vr_radial_binding_down(&self, name: &str) -> bool {
        match name {
            "vivecraft.key.rotateLeft" => self.pad.headset.radial.rotating[0],
            "vivecraft.key.rotateRight" => self.pad.headset.radial.rotating[1],
            "key.attack" => self.left,
            "key.use" => self.right,
            // The toggle mapping itself (`KeyMapping.isDown`), whatever else holds its key.
            "key.sneak" => self.toggles.is_down(0),
            "key.sprint" => self.toggles.is_down(1),
            _ if MAPPED.contains(&name) => self.vr_radial_holds(name),
            _ => keybinds::key_code(keybinds::KeyBinds::default_of(name))
                .is_some_and(|key| self.keys.raw(&key)),
        }
    }

    /// `RadialHandler.click`: the button at `point` runs (or nothing there does), and the point
    /// is what a tap repeats next.
    fn vr_radial_click(&mut self, point: Option<[f32; 2]>, buttons: &[RadialButton]) {
        self.pad.headset.radial.last_press = point;
        let Some(name) = point
            .and_then(|at| button_at(buttons, at))
            .map(|i| buttons[i].name)
        else {
            return;
        };
        // A vanilla button's click (`AbstractWidget.playDownSound`).
        self.audio
            .play("minecraft:ui.button.click", None, 0.25, 1.0);
        log::debug!("Horizon XR: the radial menu runs {name}");
        self.vr_radial_run(name);
    }

    /// What a button does (`GuiRadial`'s `holdBinding` / `stopHoldingBinding`, and Vivecraft's
    /// own keys as `MCVR.processBindings` and `KeybindHandler` run them).
    fn vr_radial_run(&mut self, name: &'static str) {
        let settings = headset::settings();
        if let Some(n) = radial::quick_command_number(name) {
            // `KeybindHandler`: a command when it starts with '/', else a chat message.
            if let Some(command) = radial::quick_commands(&settings).get(n - 1).cloned() {
                if self.remote.is_some() {
                    self.send_signed_chat_input(&command);
                } else {
                    self.handle_chat_input(&command);
                }
            }
            return;
        }
        match name {
            "vivecraft.key.rotateLeft" | "vivecraft.key.rotateRight" => {
                let right = name == "vivecraft.key.rotateRight";
                let increment = settings.float("vrWorldRotationIncrement");
                if increment == 0.0 {
                    // Smooth rotation turns while the key is down: until clicked again.
                    let rotating = &mut self.pad.headset.radial.rotating[usize::from(right)];
                    *rotating = !*rotating;
                } else {
                    // The world turns by the increment the other way (positive turns right).
                    headset::snap_turn(if right { increment } else { -increment });
                }
            }
            "vivecraft.key.quickTorch" => self.vr_quick_torch(),
            "vivecraft.key.togglePlayerList" => {
                let shown = &mut self.pad.headset.radial.player_list;
                *shown = !*shown;
            }
            // `handleKeybinds`: a spectator's hotbar key opens the spectator menu or uses its
            // choice; it does nothing for the others.
            "key.spectatorHotbar" => {
                if self.spectator() {
                    self.spectator_action_key();
                }
            }
            _ if HELD.contains(&name) || MAPPED.contains(&name) => self.vr_radial_hold(name),
            _ => self.vr_radial_press(name),
        }
    }

    /// `holdBinding` / `stopHoldingBinding` of a binding the game reads as held.
    fn vr_radial_hold(&mut self, name: &'static str) {
        let down = self.vr_radial_binding_down(name);
        if MAPPED.contains(&name) {
            let held = &mut self.pad.headset.radial.held;
            if down {
                held.retain(|m| *m != name);
            } else {
                held.push(name);
            }
            return;
        }
        if name == "key.playerlist" {
            if let Some(key) = keybinds::key_code(keybinds::KeyBinds::default_of(name))
                && let Err(error) = self.mapped_key(key, !down, false, key, Source::Mod)
            {
                log::warn!("Horizon XR: the radial menu's {name}: {error:#}");
            }
            return;
        }
        let mut result = self.set_mapping_down(name, !down);
        // Sneak and sprint toggle: when their option (or the stick's toggle-sneak) keeps them down
        // through a release, a press flips them up.
        if let Some(slot) = ["key.sneak", "key.sprint"].iter().position(|n| *n == name)
            && down
            && result.is_ok()
            && self.toggles.is_down(slot)
        {
            result = self.set_mapping_down(name, true);
        }
        if let Err(error) = result {
            log::warn!("Horizon XR: the radial menu's {name}: {error:?}");
        }
    }

    /// One press of a binding: a gameplay mapping's click, a debug binding's F3 combination, or
    /// the binding's default key (or the game's own handler for it) pressed and let go.
    fn vr_radial_press(&mut self, name: &'static str) {
        let gameplay = keybinds::MAPPINGS
            .iter()
            .any(|m| m.0 == name && matches!(m.2, "movement" | "gameplay" | "inventory"));
        if gameplay {
            if let Err(error) = self.click_mapping(name) {
                log::warn!("Horizon XR: the radial menu's {name}: {error:?}");
            }
            return;
        }
        if let Some(action) = debug_action(name) {
            self.run_debug_action(action, false);
            // F3+F4: F3 is let go two ticks later (`unpressKey`), which picks the mode the
            // switcher opened on, the previous one.
            if action == DebugAction::SwitchGameMode && self.screen == Screen::GameModeSwitcher {
                self.close_gamemode_switcher(true);
            }
            return;
        }
        match horizon_client::gamepad::route(name) {
            Some(Route::Screenshot) => {
                self.screenshot_action();
            }
            Some(Route::SmoothCamera) => self.smooth_camera_action(),
            Some(Route::Fullscreen) => self.toggle_fullscreen(),
            Some(Route::DebugOverlay) => self.debug = !self.debug,
            Some(Route::Key(key)) => {
                for pressed in [true, false] {
                    if let Err(error) = self.mapped_key(key, pressed, false, key, Source::Mod) {
                        log::warn!("Horizon XR: the radial menu's {name}: {error:#}");
                        break;
                    }
                }
            }
            _ => {}
        }
    }

    /// `MCVR`'s quick torch: the first torch on the hotbar is chosen, used where the player
    /// aims, and the slot the player had comes back after the tick (`quickTorchPreviousSlot`).
    fn vr_quick_torch(&mut self) {
        if self.player.is_none() || self.screen != Screen::Playing {
            return;
        }
        let Some(slot) = (0..9).find(|&slot| {
            self.stack_in(slot)
                .is_some_and(|s| s.count > 0 && TORCHES.contains(&&*s.item))
        }) else {
            return;
        };
        let previous = self.selected;
        self.hotbar_presses.push(slot);
        if let Err(error) = self.click_mapping("key.use") {
            log::warn!("Horizon XR: the quick torch: {error:?}");
            return;
        }
        if slot != previous {
            self.pad.headset.radial.torch_restore = Some(previous);
        }
    }

    /// `worldRotationIncrement` 0: the rotate keys a button holds turn the player smoothly,
    /// `worldRotationXSensitivity * 10` degrees a tick, as the turn stick does; a screen lets go
    /// of them, as it lets go of every key.
    fn vr_radial_rotate(&mut self, settings: &VrSettings, menu: bool) {
        let now = Instant::now();
        let state = &mut self.pad.headset.radial;
        let dt = state
            .last_frame
            .map_or(0.0, |t| now.duration_since(t).as_secs_f32().min(0.1));
        state.last_frame = Some(now);
        if menu || settings.float("vrWorldRotationIncrement") != 0.0 {
            state.rotating = [false; 2];
            return;
        }
        let [left, right] = state.rotating.map(f32::from);
        let axis = right - left;
        if axis != 0.0 {
            headset::snap_turn(settings.float("worldRotationXSensitivity") * 10.0 * axis * dt * 20.0);
        }
    }

    /// The menu's panel and picture, or none (`headset::set_overlay_at`): its buttons over a clear
    /// background (`menuBackground` off), lit under a pointer, a held binding's label green, each
    /// pointer's cross, all as see-through as the HUD (`hudOpacity`, three quarters of it while
    /// sneaking).
    pub(super) fn vr_radial_overlay(&mut self, size: [u32; 2]) -> Option<HudBatch> {
        if !self.vr_radial_shown() {
            headset::set_overlay_at(headset::OVERLAY_RADIAL, None);
            return None;
        }
        let mut batch = HudBatch::new(size, Self::vr_radial_gui_scale());
        self.pad.headset.radial.batch = [batch.width, batch.height];
        let Some((pos, rot, width, _)) = self.vr_radial_panel() else {
            headset::set_overlay_at(headset::OVERLAY_RADIAL, None);
            return None;
        };
        headset::set_overlay_at(
            headset::OVERLAY_RADIAL,
            Some(headset::OverlaySpec::new(pos, rot, width)),
        );
        let settings = headset::settings();
        let sneaking = self.player.as_ref().is_some_and(|p| p.shift_key_down);
        let opacity =
            settings.float("hudOpacity").clamp(0.0, 1.0) * if sneaking { 0.75 } else { 1.0 };
        let alpha = ((opacity * 255.0).round() as u32) << 24;
        let buttons = self.vr_radial_buttons(&settings, [batch.width, batch.height]);
        let state = &self.pad.headset.radial;
        let atlas = &self.gui.atlas;
        for (i, button) in buttons.iter().enumerate() {
            let [x, y, w, h] = button.rect;
            let lit = state.hover.contains(&Some(i));
            let sprite = if lit {
                "gui/sprites/widget/button_highlighted"
            } else {
                "gui/sprites/widget/button"
            };
            ui::nine_slice(&mut batch, atlas, sprite, x, y, w, h, alpha | 0x00FF_FFFF);
            // `§a` while held; colours are 0xAABBGGRR.
            let colour = alpha | if button.held { 0x0055_FF55 } else { 0x00FF_FFFF };
            let text = HudBatch::text_width(atlas, &button.label);
            let tx = x + ((w - text).max(0.0) / 2.0).floor();
            let ty = y + ((h - 8.0) / 2.0).floor();
            batch.text(atlas, &button.label, tx, ty, colour, true);
        }
        // `TwoHandedScreen`: each pointer's cross.
        for (at, _) in state.pointer.iter().flatten() {
            let [x, y] = at.map(f32::floor);
            for rect in [[x - 4.0, y, 9.0, 1.0], [x, y - 4.0, 1.0, 9.0]] {
                horizon_client::graphics_style::fill(&mut batch, atlas, rect, alpha | 0x00FF_FFFF);
            }
        }
        Some(batch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slot_runs_a_known_binding_whatever_its_case_and_the_camera_has_no_button() {
        assert_eq!(binding("key.drop"), Some("key.drop"));
        assert_eq!(binding("KEY.PICKITEM"), Some("key.pickItem"));
        assert_eq!(binding("vivecraft.key.quickTorch"), Some("vivecraft.key.quickTorch"));
        assert_eq!(
            binding("vivecraft.key.quickcommand12"),
            Some("vivecraft.key.quickcommand12")
        );
        for none in [
            "",
            "vivecraft.key.toggleHandheldCam",
            "key.immersivemc.backpack",
            "vivecraft.key.radialMenu",
        ] {
            assert_eq!(binding(none), None, "{none}");
        }
        // Every binding the game reads as held is a vanilla mapping.
        for name in HELD.iter().chain(MAPPED) {
            assert_eq!(binding(name), Some(*name));
        }
    }

    /// A debug binding runs its F3 combination; one the game has none for shows no button rather
    /// than pressing its bare key (T would open the chat instead of reloading the packs).
    #[test]
    fn a_debug_binding_has_a_button_only_with_an_f3_combination() {
        assert_eq!(
            debug_action("key.debug.reloadResourcePacks"),
            Some(DebugAction::ReloadResourcePacks)
        );
        for shown in [
            "key.debug.reloadResourcePacks",
            "key.debug.showHitboxes",
            "key.debug.profilingChart",
            "key.debug.overlay",
        ] {
            assert_eq!(binding(shown), Some(shown));
        }
        for none in ["key.debug.crash", "key.debug.modifier"] {
            assert_eq!(binding(none), None, "{none}");
        }
        // Not a debug binding: a key of its own.
        assert!(!idle_debug("key.advancements"));
    }

    #[test]
    fn the_pointer_finds_the_button_under_it() {
        let button = |x: f32| RadialButton {
            name: "key.drop",
            label: String::new(),
            rect: [x, 10.0, 120.0, 20.0],
            held: false,
        };
        let buttons = [button(0.0), button(200.0)];
        assert_eq!(button_at(&buttons, [119.0, 29.0]), Some(0));
        assert_eq!(button_at(&buttons, [120.0, 20.0]), None);
        assert_eq!(button_at(&buttons, [250.0, 10.0]), Some(1));
        assert_eq!(button_at(&buttons, [250.0, 30.0]), None);
    }

    /// `holdBinding` / `stopHoldingBinding`: a second click lets go of sneak, also when the
    /// stick's toggle-sneak put it down, and a button holds Highlight Players and the toolbar
    /// activators, which the game reads by their mapping.
    #[test]
    #[ignore = "daily"]
    fn a_second_click_lets_go_of_what_the_first_holds() {
        let Some(root) = std::env::var_os("HORIZON_TEST_RESOURCES") else {
            return;
        };
        crate::game::native_entity_refs::tests::with_game_at(root.into(), |game| {
            game.title = None;
            game.screen = Screen::Playing;
            // A mapping is pressed only in a world.
            game.player = Some(
                crate::game::PlayerMotion::new(
                    game.motion,
                    horizon_core::geometry::Vec3::new(0.5, 64.0, 0.5),
                )
                .unwrap(),
            );
            let shift = winit::keyboard::KeyCode::ShiftLeft;
            for toggle in [false, true] {
                game.settings.toggle_crouch = toggle;
                game.vr_radial_run("key.sneak");
                assert!(game.keys.raw(&shift), "toggle {toggle}: sneaking");
                assert!(game.vr_radial_binding_down("key.sneak"));
                game.vr_radial_run("key.sneak");
                assert!(!game.keys.raw(&shift), "toggle {toggle}: standing");
                assert!(!game.vr_radial_binding_down("key.sneak"));
            }
            game.settings.toggle_crouch = false;
            game.toggles.pad_toggle(0, false);
            game.sync_toggle(0);
            assert!(game.keys.raw(&shift), "the stick's toggle-sneak");
            game.vr_radial_run("key.sneak");
            assert!(!game.keys.raw(&shift), "the radial lets go of the stick's sneak");
            assert!(!game.toggles.is_down(0));
            for name in MAPPED {
                game.vr_radial_run(name);
                assert!(game.mapped_key_down(name), "{name} held");
                game.vr_radial_run(name);
                assert!(!game.mapped_key_down(name), "{name} let go");
            }
        });
    }
}
