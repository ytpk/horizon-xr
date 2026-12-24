// SPDX-License-Identifier: LGPL-3.0-or-later
//! Which presses are a screen's own. A chest opened with A comes up with A still down, and the
//! level alone read as a right click that took half a stack; so what is already down when a
//! screen opens does nothing there until it is let go.

/// A trigger is let go below this, a tenth under the click's half pull: a slow release around
/// the half is no second click.
const LET_GO: f32 = 0.4;

/// The buttons that were already down as the screen opened (physical left and right).
#[derive(Debug, Default)]
pub struct ScreenButtons {
    open: bool,
    held: [Clicks; 2],
}

/// One hand's clicks on a screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Clicks {
    /// The trigger: the left click.
    pub trigger: bool,
    /// The lower face button (A or X): the right click.
    pub primary: bool,
}

impl ScreenButtons {
    /// One frame, with a screen open or not: each hand's clicks on it, from the trigger's level
    /// and the lower face button.
    pub fn update(&mut self, open: bool, down: [(f32, bool); 2]) -> [Clicks; 2] {
        let was_open = std::mem::replace(&mut self.open, open);
        let opened = open && !was_open;
        std::array::from_fn(|hand| {
            let (trigger, primary) = down[hand];
            let held = &mut self.held[hand];
            held.trigger = open && (opened || held.trigger) && trigger >= LET_GO;
            held.primary = open && (opened || held.primary) && primary;
            Clicks {
                trigger: open && trigger > 0.5 && !held.trigger,
                primary: open && primary && !held.primary,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTHING: Clicks = Clicks {
        trigger: false,
        primary: false,
    };

    #[test]
    fn a_button_that_opened_the_screen_clicks_only_when_pressed_again() {
        let mut buttons = ScreenButtons::default();
        // A chest opened with A on the right hand, the left trigger held too.
        let held = [(1.0, false), (0.0, true)];
        assert_eq!(buttons.update(false, held), [NOTHING; 2]);
        for _ in 0..3 {
            assert_eq!(buttons.update(true, held), [NOTHING; 2]);
        }
        // Let go slowly: the trigger wavers around the half without a click.
        for level in [0.6, 0.45, 0.55] {
            assert_eq!(
                buttons.update(true, [(level, false), (0.0, false)]),
                [NOTHING; 2],
                "{level}"
            );
        }
        buttons.update(true, [(0.0, false); 2]);
        // The next presses are clicks, for as long as they last.
        for _ in 0..2 {
            let clicks = buttons.update(true, [(0.9, false), (0.0, true)]);
            assert!(clicks[0].trigger && clicks[1].primary, "{clicks:?}");
        }
    }

    #[test]
    fn a_hand_that_holds_nothing_clicks_at_once_and_each_screen_starts_afresh() {
        let mut buttons = ScreenButtons::default();
        // The right hand's A is held; the left hand is free.
        buttons.update(true, [(0.0, false), (0.0, true)]);
        let clicks = buttons.update(true, [(1.0, true), (0.0, true)]);
        assert_eq!(
            clicks[0],
            Clicks {
                trigger: true,
                primary: true
            }
        );
        assert_eq!(clicks[1], NOTHING);
        // The screen closes and another opens while the trigger is still down.
        buttons.update(false, [(1.0, false), (0.0, false)]);
        let clicks = buttons.update(true, [(1.0, false), (0.0, false)]);
        assert_eq!(clicks, [NOTHING; 2]);
    }
}
