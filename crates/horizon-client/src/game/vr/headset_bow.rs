// SPDX-License-Identifier: LGPL-3.0-or-later
// Derived from Vivecraft: gameplay/trackers/BowTracker.java, interact_modules/BowModule.java. Copyright (c) Vivecraft contributors; LGPL-3.0-or-later.
//! A bow drawn with both hands, by Vivecraft's `BowTracker` (`horizon-vivecraft`): standing,
//! the bow (in the main hand's slot, or the off hand's with arrows in the main hand) is held in
//! the off hand's controller; the main hand nocks an arrow by coming to the string and pulling
//! its trigger, draws by moving away from the bow, and shoots by letting go.
//! The arrow flies from the string through the bow. How far the string is
//! drawn shows on the bow and in the controllers; the arrow's power still
//! comes from how long it was drawn, as vanilla's server reckons it.
use super::event_loop::EventLoopCtl;
use super::input_trace::InputOrigin;
use super::{Game, Hand};
use glam::{Mat3, Mat4, Quat, Vec3};
use horizon_client::headset;
use horizon_vivecraft::trackers::hands::{BowInput, BowTracker, UseAnimation};
use winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};

/// The bow's state between frames.
#[derive(Default)]
pub(super) struct Bow {
    /// The arrow hand is at the string.
    notched: bool,
    /// The string is being drawn (the main trigger held since nocking).
    drawing: bool,
    /// How far it is drawn, 0..1.
    draw: f32,
    /// How far it was drawn as the string was let go, until the release goes to the server.
    let_go: Option<f32>,
    /// Vivecraft's tracker: the notch, the draw and the haptics.
    tracker: BowTracker,
}

impl Bow {
    /// An arrow is at the string, drawn or not (`BowTracker.isNotched`): the bow's model shows
    /// it there, and the trackers that leave the hands alone for a bow stay off.
    pub(super) fn nocked(&self) -> bool {
        self.notched || self.drawing
    }
}

impl Game<'_> {
    /// Standing in a headset, the hand whose slot holds the bow drawn with both hands
    /// (`BowTracker.isHoldingBowEither` under `bowMode`): the main hand's, which finds its own
    /// arrows, else the off hand's, whose arrows are the main hand's. Either way the bow shows
    /// in the off hand's controller and the main hand draws the string.
    pub(super) fn headset_bow_slot(&self) -> Option<Hand> {
        if !headset::active() {
            return None;
        }
        let settings = headset::settings();
        if settings.seated() {
            return None;
        }
        let is_bow = |stack: Option<&horizon_client::items::ItemStack>| {
            stack.is_some_and(|s| {
                let bow = &*s.item == "minecraft:bow";
                let animation = if bow {
                    UseAnimation::Bow
                } else {
                    UseAnimation::Other
                };
                BowTracker::is_bow(&settings, bow, animation, false)
            })
        };
        if is_bow(self.held()) {
            Some(Hand::Main)
        } else if is_bow(self.stack_in(super::shield::OFFHAND_SLOT)) {
            Some(Hand::Off)
        } else {
            None
        }
    }

    /// Standing with a bow in either hand's slot: whether the bow is held in the off hand's
    /// controller (as it is drawn).
    pub(super) fn headset_holds_bow(&self) -> bool {
        self.headset_bow_slot().is_some()
    }

    /// What the main hand shows while its bow is in the off controller and no arrow is nocked
    /// (Vivecraft's `getBowOverride`): the arrows the bow would shoot (`Player.getProjectile`,
    /// an arrow for a creative player without any).
    pub(super) fn headset_bow_ammo_stack(&self) -> Option<horizon_client::items::ItemStack> {
        let bow = self.held()?;
        match self.projectile_slot(&bow.item) {
            Some(slot) => self.stack_in(slot).cloned(),
            None => self
                .creative
                .then(|| horizon_client::items::ItemStack::new("minecraft:arrow", 1)),
        }
    }

    /// An arrow for the bow in `slot`'s hand (`BowTracker`'s ammo): the main hand's bow finds
    /// its own (`Player.getProjectile`, any arrow for a creative player); the off hand's takes
    /// the arrows in the main hand only.
    fn headset_bow_ammo(&self, slot: Hand) -> bool {
        match slot {
            Hand::Main => {
                self.creative
                    || self
                        .held()
                        .is_some_and(|bow| self.projectile_slot(&bow.item).is_some())
            }
            Hand::Off => self
                .held()
                .is_some_and(|s| world_items!(self).item_in_tag("minecraft:arrows", &s.item)),
        }
    }

    /// The bow drawn this far (0..1), while it is.
    pub(super) fn headset_bow_draw(&self) -> Option<f32> {
        let bow = &self.pad.headset.bow;
        (bow.drawing && self.headset_holds_bow()).then_some(bow.draw)
    }

    /// Once a frame: nocks, draws and shoots with the hands, by Vivecraft's `BowTracker`.
    /// Returns whether the main trigger is the bow's.
    pub(super) fn headset_bow(
        &mut self,
        event_loop: &dyn EventLoopCtl,
        id: winit::window::WindowId,
        playing: bool,
    ) -> bool {
        let hands = headset::main_hand().zip(headset::off_hand());
        let slot = self.headset_bow_slot();
        let (Some(slot), true, true) = (slot, hands.is_some(), playing) else {
            if self.pad.headset.bow.drawing {
                // The archer let go of nothing when a controller goes out of sight: the string
                // goes back without the arrow.
                if lost_the_string(playing, slot.is_some(), hands.is_some()) {
                    self.cancel_item_use();
                }
                self.headset_bow_release(event_loop, id);
            }
            self.pad.headset.bow.tracker.inactive();
            self.pad.headset.bow = Bow::default();
            return false;
        };
        let settings = headset::settings();
        let world = self.pad.headset.vr.player.world_pre;
        let height = self.player.as_ref().map_or(1.8, |p| p.dimensions.height);
        let trigger = headset::hand_buttons()[0].trigger > 0.5;
        let input = BowInput {
            now_ms: self.pad.headset.vr.clock_ms(),
            bow_in_main: slot == Hand::Main,
            has_ammo: self.headset_bow_ammo(slot),
            drawing: self.pad.headset.bow.drawing,
            bb_height: height,
            bb_scale: 1.0,
            reversed: settings.bool("reverseShootingEye"),
            use_duration: 72000,
        };
        let out = self.pad.headset.bow.tracker.frame(&world, input);
        for (c, strength) in out.haptics.into_iter().enumerate() {
            if let Some(micros) = strength {
                headset::pulse(c == 0, 0.2 + micros as f32 / 2000.0, 0.03);
            }
        }
        let notched = self
            .pad
            .headset
            .bow
            .tracker
            .is_notched(self.pad.headset.bow.drawing);
        let state = &mut self.pad.headset.bow;
        state.notched = notched;
        if state.drawing && !trigger {
            state.let_go = Some(state.draw);
            self.headset_bow_release(event_loop, id);
            return true;
        }
        if !state.drawing && notched && trigger {
            state.drawing = true;
            state.let_go = None;
            self.headset_bow_click(event_loop, id, ElementState::Pressed);
        }
        let state = &mut self.pad.headset.bow;
        state.draw = if state.drawing {
            state.tracker.draw_percent().clamp(0.0, 1.0)
        } else {
            0.0
        };
        notched || state.drawing
    }

    /// How far the string was drawn, once, as the arrow leaves (`BowModule.onRelease`).
    pub(in crate::game) fn headset_take_bow_shot(&mut self) -> Option<f32> {
        let shot = self.pad.headset.bow.let_go.take()?;
        self.headset_holds_bow().then_some(shot)
    }

    fn headset_bow_release(&mut self, event_loop: &dyn EventLoopCtl, id: winit::window::WindowId) {
        self.pad.headset.bow.drawing = false;
        self.headset_bow_click(event_loop, id, ElementState::Released);
    }

    fn headset_bow_click(
        &mut self,
        event_loop: &dyn EventLoopCtl,
        id: winit::window::WindowId,
        state: ElementState,
    ) {
        self.handle_window_event(
            event_loop,
            id,
            WindowEvent::MouseInput {
                device_id: DeviceId::dummy(),
                state,
                button: MouseButton::Right,
            },
            InputOrigin::User,
        );
    }

    /// While the bow is drawn, the use ticks its model shows: just drawn,
    /// half or fully, by how far the string is pulled (Vivecraft's stages).
    pub(super) fn headset_bow_remaining(&self, duration: i32) -> Option<i32> {
        let draw = self.headset_bow_draw()?;
        Some(if draw >= 1.0 {
            0
        } else if draw > 0.4 {
            duration - 15
        } else {
            duration
        })
    }

    /// While the bow is drawn, where it is held (camera-relative world): at the off hand's
    /// controller, turned along the arrow's flight from the string hand through the bow hand;
    /// `None` while it isn't. Vivecraft's `BOW_ROOMSCALE_DRAWING`: the controller's turn undone
    /// (the world scale kept), a tenth of a block along the bow hand's grip +Z across the flight,
    /// the frame its `lookAlong(-aim, forward)` makes and the model's own turn, and a charged
    /// bow trembles.
    pub(super) fn headset_drawn_bow_frame(&self) -> Option<Mat4> {
        self.headset_bow_draw()?;
        let (arrow, bow) = headset::main_hand().zip(headset::off_hand())?;
        let body = headset::body_rotation(headset::body_yaw());
        let state = &self.pad.headset.bow;
        let now = self.pad.headset.vr.clock_ms();
        let jitter = if state.tracker.is_charged(now) {
            0.003 * (now.saturating_sub(state.tracker.start_draw_ms) as f32).sin()
        } else {
            0.0
        };
        drawn_bow_frame(
            body * arrow.aim.0,
            (body * bow.aim.0, body * bow.grip.1),
            headset::world_scale(),
            jitter,
        )
    }
}

/// Whether a draw ends because a hand is no longer tracked, rather than by a screen or another
/// item in the hand, which let the use go as vanilla does.
fn lost_the_string(playing: bool, holds_bow: bool, hands_tracked: bool) -> bool {
    playing && holds_bow && !hands_tracked
}

/// [`Game::headset_drawn_bow_frame`] from the arrow hand's and the bow hand's aim positions and
/// the bow hand's grip turn (camera-relative world). Vivecraft reads the "forward" that tilts the
/// bow off the bow hand's grip (`getHand`, its +Z: back along the fist), not its aim. In that
/// frame -Z runs along the flight and +Y along that forward: the drawn bow then sits where and
/// as the nocked one (`BOW_ROOMSCALE`) does, tipped 20 degrees, the arrow ahead (checked on a
/// Quest 3 with fake hands, 2026-12-09). The aim pose's +Y as the up stood it on its head and
/// lifted it 23 cm the moment the string was drawn; the frame turned half round about its up
/// pointed the arrow back at the archer.
fn drawn_bow_frame(arrow: Vec3, (bow, grip): (Vec3, Quat), scale: f32, jitter: f32) -> Option<Mat4> {
    let aim = (bow - arrow).try_normalize()?;
    let forward = (grip * Vec3::Z).reject_from_normalized(aim).try_normalize()?;
    let turn = Quat::from_mat3(&Mat3::from_cols(aim.cross(forward), forward, -aim));
    Some(
        Mat4::from_translation(bow)
            * Mat4::from_scale(Vec3::splat(scale))
            * Mat4::from_translation(forward * 0.1)
            * Mat4::from_quat(turn)
            * Mat4::from_translation(Vec3::new(0.075 + jitter, 0.1275, 0.16))
            * Mat4::from_quat(Quat::from_rotation_y(std::f32::consts::PI))
            * Mat4::from_quat(Quat::from_rotation_x(160f32.to_radians())),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_hand_out_of_sight_takes_the_arrow_back() {
        assert!(lost_the_string(true, true, false));
        for (playing, bow) in [(false, true), (true, false), (false, false)] {
            assert!(!lost_the_string(playing, bow, false), "{playing} {bow}");
        }
    }

    #[test]
    fn a_drawn_bow_lies_along_the_flight_and_tilts_off_the_bow_hands_grip() {
        // Arrow hand 40 cm behind the bow hand; the bow fist upright (its grip's -Z up, so its
        // +Z, Vivecraft's "forward", points down).
        let bow = Vec3::new(0.0, 1.3, -0.6);
        let arrow = bow + Vec3::new(0.0, 0.0, 0.4);
        let grip = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        let m = drawn_bow_frame(arrow, (bow, grip), 1.0, 0.0).unwrap();
        // The frame before the model's own turn: local -Z runs ahead along the flight and +Y
        // follows the grip's +Z (down here).
        let frame = m
            * Mat4::from_quat(Quat::from_rotation_x(160f32.to_radians())).inverse()
            * Mat4::from_quat(Quat::from_rotation_y(std::f32::consts::PI)).inverse()
            * Mat4::from_translation(Vec3::new(0.075, 0.1275, 0.16)).inverse();
        let ahead = frame.transform_vector3(Vec3::NEG_Z).normalize();
        assert!(ahead.dot(Vec3::NEG_Z) > 0.999, "{ahead}");
        let up = frame.transform_vector3(Vec3::Y).normalize();
        assert!(up.dot(Vec3::NEG_Y) > 0.999, "{up}");
        // A tenth of a block down from the bow hand, along that forward.
        let origin = frame.transform_point3(Vec3::ZERO);
        assert!((origin - (bow - Vec3::Y * 0.1)).length() < 1e-5, "{origin}");
        // Hands on top of each other give no flight: no frame.
        assert!(drawn_bow_frame(bow, (bow, grip), 1.0, 0.0).is_none());
    }
}
