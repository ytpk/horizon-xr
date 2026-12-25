//! Where the room (the play space every pose is given in) stands in the runtime's own space. The
//! stage's axes are those of the play area the player drew, so whoever sits the other way found
//! the launcher's TV and the title's panel behind them. On the title the room is therefore put
//! under the head, ahead of where it looks, once: at the start, after a sleep or a world, and
//! when the system recentres. In a world it never moves: the game turns the player itself.
use glam::{Quat, Vec3};
use openxr as xr;

/// The room's middle, on the floor, and its turn, in the runtime's space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RoomPlace {
    middle: Vec3,
    /// Radians, positive to the left.
    turn: f32,
    /// The title's room was put ahead of the head, and stays there.
    faced: bool,
}

impl RoomPlace {
    /// The next title is put ahead of the head again.
    pub fn stale(&mut self) {
        self.faced = false;
    }

    /// Whether the room is to be put ahead of the head this frame, which is asked for once:
    /// `title` while the player is in no world, `seen` when the headset shows the game and knows
    /// where the head is.
    pub fn take_due(&mut self, title: bool, seen: bool) -> bool {
        self.faced &= title;
        title && seen && !std::mem::replace(&mut self.faced, true)
    }

    /// The place whose middle is under a head at `position` in this one, and whose ahead is the
    /// way that head looks. The floor stays: heights are measured from it.
    pub fn facing(self, (orientation, position): (Quat, Vec3)) -> Self {
        // The turn alone, however far up or down the head looks.
        let turn = 2.0 * orientation.y.atan2(orientation.w);
        let flat = Vec3::new(position.x, 0.0, position.z);
        Self {
            middle: self.middle + Quat::from_rotation_y(self.turn) * flat,
            turn: self.turn + turn,
            ..self
        }
    }

    pub fn pose(&self) -> xr::Posef {
        let (at, q) = (self.middle, Quat::from_rotation_y(self.turn));
        xr::Posef {
            orientation: xr::Quaternionf {
                x: q.x,
                y: q.y,
                z: q.z,
                w: q.w,
            },
            position: xr::Vector3f {
                x: at.x,
                y: at.y,
                z: at.z,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{quat, vec3};
    use horizon_client_render::gfx::room_layout::TV_CENTRE;
    use horizon_vivecraft::gui::static_screen;

    /// A pose of the runtime's space as the room at `place` gives it (`xrLocateSpace`).
    fn located(place: &RoomPlace, (q, p): (Quat, Vec3)) -> (Quat, Vec3) {
        let pose = place.pose();
        let back = quat(pose.orientation).conjugate();
        (back * q, back * (p - vec3(pose.position)))
    }

    fn head(yaw: f32, pitch: f32, position: Vec3) -> (Quat, Vec3) {
        let turn = Quat::from_rotation_y(yaw.to_radians());
        (turn * Quat::from_rotation_x(pitch.to_radians()), position)
    }

    #[test]
    fn the_launcher_and_the_title_open_ahead_of_the_head_whichever_way_it_faces() {
        let at = Vec3::new(1.4, 1.62, -0.8);
        for yaw in [0.0, 45.0, 90.0, 180.0, -120.0, 300.0] {
            for pitch in [0.0, 60.0, -60.0] {
                // Twice over: a recentre starts from a room that was turned already.
                let mut place = RoomPlace::default().facing(head(70.0, 10.0, Vec3::Y));
                let real = head(yaw, pitch, at);
                place = place.facing(located(&place, real));
                let (q, p) = located(&place, real);
                // Over the room's middle, as high above the floor as before.
                assert!((p - Vec3::Y * at.y).length() < 1e-4, "{yaw} {pitch}: {p}");
                for screen in [TV_CENTRE, static_screen(None).centre()] {
                    let to = (screen - p).with_y(0.0).normalize();
                    let looks = (q * Vec3::NEG_Z).with_y(0.0).normalize();
                    let off = to.angle_between(looks).to_degrees();
                    assert!(off < 1.0, "{yaw} {pitch}: the screen is {off} degrees away");
                }
            }
        }
    }

    #[test]
    fn the_room_turns_once_on_the_title_and_never_in_a_world() {
        let mut place = RoomPlace::default();
        // Not before the headset shows the game and knows where the head is.
        assert!(!place.take_due(true, false));
        assert!(place.take_due(true, true));
        assert!(!place.take_due(true, true));
        // The system recentred, or the headset was put on again.
        place.stale();
        assert!(place.take_due(true, true));
        assert!(!place.take_due(true, true));
        // A world, recentred there too; then the title again.
        assert!(!place.take_due(false, true));
        place.stale();
        assert!(!place.take_due(false, true));
        assert!(place.take_due(true, true));
        assert!(!place.take_due(true, true));
    }
}
