//! Whether the headset is on the player's head: the game waits while it is not
//! (`horizonPauseUnworn`), and a screen is put ahead of the head again once it is back.
use std::time::{Duration, Instant};

/// How long the headset is worn again before a screen is put ahead of the head: until then it is
/// still being pulled down over the eyes.
const SETTLE: Duration = Duration::from_millis(500);

#[derive(Debug, Default)]
pub struct Presence {
    /// What the runtime's sensor says (`XR_EXT_user_presence`), told at every session start and
    /// each time it changes; none from a runtime without it.
    sensed: Option<bool>,
    worn: bool,
    /// It was worn before, and taken off since.
    taken_off: bool,
    back_since: Option<Instant>,
}

impl Presence {
    /// A session begins: the runtime tells anew. What it said before the headset slept must not
    /// keep the game waiting.
    pub fn restarted(&mut self) {
        self.sensed = None;
    }

    pub fn sensed(&mut self, present: bool) {
        self.sensed = Some(present);
    }

    pub fn worn(&self) -> bool {
        self.worn
    }

    /// Once per frame, `shown` while the headset shows the game: an asleep headset shows nothing,
    /// which is all a runtime without the sensor's event tells. Whether the headset was put on
    /// again and sits on the head by now, once each time.
    pub fn follow(&mut self, shown: bool, now: Instant) -> bool {
        let worn = shown && self.sensed.unwrap_or(true);
        if worn != self.worn {
            self.back_since = (worn && self.taken_off).then_some(now);
            self.taken_off = !worn;
            self.worn = worn;
        }
        let settled = self
            .back_since
            .is_some_and(|since| now.duration_since(since) >= SETTLE);
        if settled {
            self.back_since = None;
        }
        settled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sensor_and_a_sleeping_headset_both_say_it_is_off() {
        let now = Instant::now();
        let mut presence = Presence::default();
        assert!(!presence.worn(), "nothing is shown yet");
        // A runtime without the sensor's event: worn while it shows the game.
        presence.follow(true, now);
        assert!(presence.worn());
        presence.follow(false, now);
        assert!(!presence.worn());
        // With it: off as soon as it says so, the picture still there.
        presence.follow(true, now);
        presence.sensed(false);
        presence.follow(true, now);
        assert!(!presence.worn());
        presence.sensed(true);
        presence.follow(true, now);
        assert!(presence.worn());
        // Asleep, then woken by a runtime that says nothing more: the player is not kept out.
        presence.sensed(false);
        presence.follow(false, now);
        presence.restarted();
        presence.follow(true, now);
        assert!(presence.worn());
    }

    #[test]
    fn a_screen_comes_back_ahead_once_the_headset_sits_on_the_head_again() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut presence = Presence::default();
        // The first time it is put on, screens open ahead by themselves.
        for ms in [0, 600, 1200] {
            assert!(!presence.follow(true, at(ms)));
        }
        presence.sensed(false);
        assert!(!presence.follow(true, at(2000)));
        presence.sensed(true);
        assert!(!presence.follow(true, at(9000)));
        assert!(!presence.follow(true, at(9400)), "still being put on");
        assert!(presence.follow(true, at(9500)));
        assert!(!presence.follow(true, at(9600)), "once");
        // Taken off again before it settled.
        presence.sensed(false);
        presence.follow(true, at(20_000));
        presence.sensed(true);
        presence.follow(true, at(21_000));
        presence.sensed(false);
        assert!(!presence.follow(true, at(21_100)));
        assert!(!presence.follow(true, at(22_000)));
    }
}
