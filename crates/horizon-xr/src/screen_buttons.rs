// SPDX-License-Identifier: LGPL-3.0-or-later
//! Which presses are a screen's own. A chest opened with A comes up with A still down, and the
//! level alone read as a right click that took half a stack; so what is already down when a
//! screen opens does nothing there until it is let go. The other way round, the trigger that
//! clicked Back to Game broke the block behind the button, so the press that closed a screen
//! does nothing in play either.
use horizon_client_input::headset::HandButtons;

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

/// Under the lowest threshold the pad's triggers can be given (`trigger_threshold`): a trigger the
/// pad reads as down is not let go yet.
const RESTED: f32 = 0.1;

/// The presses that were a screen's: the triggers and face buttons that were down as it closed
/// (physical left and right). The sticks and the grips click nothing on a screen, and a sneak held
/// through it goes on, as the keys vanilla finds held when it takes the mouse back
/// (`KeyMapping.setAll`).
#[derive(Debug)]
pub struct PlayButtons {
    open: bool,
    /// Trigger, lower and upper face button.
    held: [[bool; 3]; 2],
}

/// The title is a screen, and so is the system's menu, which had the input until it comes back.
impl Default for PlayButtons {
    fn default() -> Self {
        Self {
            open: true,
            held: [[false; 3]; 2],
        }
    }
}

impl PlayButtons {
    /// One frame, with a screen open or not: the buttons as play reads them. A screen reads them
    /// as they are.
    pub fn update(&mut self, open: bool, down: [HandButtons; 2]) -> [HandButtons; 2] {
        let closed = std::mem::replace(&mut self.open, open) && !open;
        std::array::from_fn(|hand| {
            let mut buttons = down[hand];
            let held = &mut self.held[hand];
            let now = [
                buttons.trigger >= RESTED,
                buttons.primary,
                buttons.secondary,
            ];
            for (held, now) in held.iter_mut().zip(now) {
                *held = !open && (closed || *held) && now;
            }
            let [trigger, primary, secondary] = *held;
            if trigger {
                buttons.trigger = 0.0;
            }
            buttons.primary &= !primary;
            buttons.secondary &= !secondary;
            buttons
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_press_that_closed_a_screen_neither_hits_nor_uses_until_it_is_pressed_again() {
        let pull = |trigger: f32| HandButtons {
            trigger,
            ..Default::default()
        };
        let idle = HandButtons::default();
        let mut buttons = PlayButtons::default();
        // Back to Game, clicked with the right trigger: the screen reads it as it is.
        assert_eq!(buttons.update(true, [idle, pull(1.0)]), [idle, pull(1.0)]);
        // The game goes on with the trigger still down, then let go slowly.
        for level in [1.0, 0.8, 0.35, 0.5, 0.15] {
            assert_eq!(
                buttons.update(false, [idle, pull(level)])[1],
                idle,
                "{level}"
            );
        }
        // Let go: the next press is play's, for as long as it lasts.
        assert_eq!(buttons.update(false, [idle, pull(0.0)])[1], idle);
        for _ in 0..2 {
            assert_eq!(buttons.update(false, [idle, pull(0.9)])[1], pull(0.9));
        }
        // The other hand, free as the screen closed, acts at once.
        buttons.update(true, [idle, pull(1.0)]);
        buttons.update(false, [idle, pull(1.0)]);
        assert_eq!(
            buttons.update(false, [pull(1.0), pull(1.0)]),
            [pull(1.0), idle]
        );
        // So do the face buttons (A uses, Y closed the screen); a sneak held through it goes on.
        let all = HandButtons {
            primary: true,
            secondary: true,
            stick_click: true,
            grip: 1.0,
            ..Default::default()
        };
        let kept = HandButtons {
            primary: false,
            secondary: false,
            ..all
        };
        buttons.update(true, [all; 2]);
        assert_eq!(buttons.update(false, [all; 2]), [kept; 2]);
        buttons.update(false, [idle; 2]);
        assert_eq!(buttons.update(false, [all; 2]), [all; 2]);
    }

    #[test]
    fn a_press_on_the_systems_menu_does_nothing_as_the_game_gets_the_input_back() {
        let pull = HandButtons {
            trigger: 1.0,
            ..Default::default()
        };
        let idle = HandButtons::default();
        let mut buttons = PlayButtons::default();
        buttons.update(false, [idle; 2]);
        assert_eq!(buttons.update(false, [pull, idle]), [pull, idle], "playing");
        // The system's menu took the input, and Resume was clicked.
        buttons = PlayButtons::default();
        assert_eq!(buttons.update(false, [pull, idle]), [idle; 2]);
        buttons.update(false, [idle; 2]);
        assert_eq!(buttons.update(false, [pull, idle]), [pull, idle]);
    }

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
