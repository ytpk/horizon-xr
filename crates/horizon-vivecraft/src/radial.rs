// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports the data of `GuiRadialConfiguration` and `GuiQuickCommandEditor`: the radial menu's
//! two item sets (`vrRadialItems`, `vrRadialItemsAlt`, 14 slots each, a key binding's name or
//! empty) and the 12 quick commands (`vrQuickCommands`), kept as lines of the settings.
//! Copyright (c) Vivecraft contributors; LGPL-3.0-or-later (see LICENSE-LGPL-3.0).

use crate::settings::VrSettings;

/// The slots a set has (`getRadialItemsDefault`).
pub const SLOTS: usize = 14;
/// The quick commands (`getQuickCommandsDefaults`).
pub const QUICK_COMMANDS: usize = 12;

/// The key bindings the VR mod adds that the radial menu can run, in Vivecraft's order.
pub const VIVECRAFT_ACTIONS: &[&str] = &[
    "vivecraft.key.rotateLeft",
    "vivecraft.key.rotateRight",
    "vivecraft.key.quickTorch",
    "vivecraft.key.toggleHandheldCam",
    "vivecraft.key.togglePlayerList",
    "vivecraft.key.quickcommand1",
    "vivecraft.key.quickcommand2",
    "vivecraft.key.quickcommand3",
    "vivecraft.key.quickcommand4",
    "vivecraft.key.quickcommand5",
    "vivecraft.key.quickcommand6",
    "vivecraft.key.quickcommand7",
    "vivecraft.key.quickcommand8",
    "vivecraft.key.quickcommand9",
    "vivecraft.key.quickcommand10",
    "vivecraft.key.quickcommand11",
    "vivecraft.key.quickcommand12",
];

fn key(alt: bool) -> &'static str {
    if alt {
        "vrRadialItemsAlt"
    } else {
        "vrRadialItems"
    }
}

/// The set's 14 items (empty for a free slot).
pub fn items(s: &VrSettings, alt: bool) -> [String; SLOTS] {
    let mut out: [String; SLOTS] = Default::default();
    for (o, v) in out.iter_mut().zip(s.string(key(alt)).split('\n')) {
        *o = v.to_string();
    }
    out
}

pub fn set_item(s: &mut VrSettings, alt: bool, slot: usize, name: &str) {
    let mut v = items(s, alt);
    if let Some(item) = v.get_mut(slot) {
        *item = name.replace('\n', "");
        s.set(key(alt), &v.join("\n"));
    }
}

/// The set back to Vivecraft's default (the main set holds the eight stock actions).
pub fn reset(s: &mut VrSettings) {
    for alt in [false, true] {
        let default = crate::settings::def(key(alt)).map_or("", |d| d.default);
        s.set(key(alt), default);
    }
}

/// The item after `current` in `actions` (a free slot first, then each action), wrapping.
pub fn next<'a>(current: &str, actions: &'a [&'a str]) -> &'a str {
    if current.is_empty() {
        return actions.first().copied().unwrap_or("");
    }
    match actions.iter().position(|a| a.eq_ignore_ascii_case(current)) {
        Some(i) => actions.get(i + 1).copied().unwrap_or(""),
        None => "",
    }
}

/// The 12 quick commands.
pub fn quick_commands(s: &VrSettings) -> [String; QUICK_COMMANDS] {
    let mut out: [String; QUICK_COMMANDS] = Default::default();
    for (o, v) in out.iter_mut().zip(s.string("vrQuickCommands").split('\n')) {
        *o = v.to_string();
    }
    out
}

pub fn set_quick_command(s: &mut VrSettings, i: usize, command: &str) {
    let mut v = quick_commands(s);
    if let Some(c) = v.get_mut(i) {
        *c = command.replace('\n', " ");
        s.set("vrQuickCommands", &v.join("\n"));
    }
}

pub fn reset_quick_commands(s: &mut VrSettings) {
    let default = crate::settings::def("vrQuickCommands").map_or("", |d| d.default);
    s.set("vrQuickCommands", default);
}

/// The number (1 to 12) of a `vivecraft.key.quickcommandN` binding.
pub fn quick_command_number(binding: &str) -> Option<usize> {
    let n: usize = binding
        .strip_prefix("vivecraft.key.quickcommand")?
        .parse()
        .ok()?;
    (1..=QUICK_COMMANDS).contains(&n).then_some(n)
}

/// `GuiRadial.createButton`'s narrowest button, and every button's height, in GUI pixels.
pub const BUTTON_MIN_WIDTH: i32 = 120;
pub const BUTTON_HEIGHT: i32 = 20;

/// How long after the menu opens a release of its key still repeats the last click
/// (`RadialHandler.processBindings`, `radialRepeat`).
pub const REPEAT_WINDOW: std::time::Duration = std::time::Duration::from_millis(500);

/// `GuiRadial.createButton`: a button as wide as its label plus 4, and at least 120.
pub fn button_width(label_width: i32) -> i32 {
    BUTTON_MIN_WIDTH.max(label_width + 4)
}

/// `GuiRadial.createButton`: button `index` of `count` (`vrRadialButtons`) as `[x, y, width,
/// height]` in GUI pixels, around the ring's centre `centre`. Button 0 is on top, the next ones go
/// clockwise on an ellipse, and the second half is on the left. The arithmetic is Vivecraft's
/// (single-precision steps, casts that cut towards zero), so the buttons land on its pixels.
pub fn button_rect(index: usize, count: usize, width: i32, centre: [i32; 2]) -> [i32; 4] {
    let n = i32::try_from(count).unwrap_or(i32::MAX);
    let i = i32::try_from(index).unwrap_or(i32::MAX);
    let half = (n / 2).max(1);
    // How far the top and bottom buttons are from the centre; 14 buttons come closer together.
    let dist = n as f32 * if n >= 14 { 5.0 } else { 5.5 };
    let dist_x = (n * 4) as f32 + width as f32 * 0.5;
    // Equal steps from the top button to the bottom one.
    let step = (if i < half { i } else { n - i }) as f32 / half as f32;
    let y = (2.0 * dist * step - dist) as i32;
    // On an ellipse (Java widens to double for the square root).
    let inner = 1.0 - (y * y) as f32 / (dist * dist);
    let mut x = (f64::from(dist_x) * f64::from(inner.max(0.0)).sqrt()) as i32;
    // The buttons between the top, the sides and the bottom come in towards the middle.
    if y.abs() > 20 {
        x = (x as f32 * 0.87) as i32;
    }
    // But not over it.
    if i != 0 && i != half {
        x = x.max(width / 2);
    }
    if i > half {
        x = -x;
    }
    [
        centre[0] + x - width / 2,
        centre[1] + y - BUTTON_HEIGHT / 2,
        width,
        BUTTON_HEIGHT,
    ]
}

/// `RadialHandler.processBindings` in hold mode, as the radial key goes up: the GUI point to
/// click. That is the pointer of the hand that opened the menu (none off the panel), or the last
/// click's point again when the key was only tapped: released over no button, within
/// [`REPEAT_WINDOW`] of the opening, with `radialRepeat` on.
pub fn release_point(
    pointer: Option<[f32; 2]>,
    over_button: bool,
    last: Option<[f32; 2]>,
    repeat: bool,
    shown_for: std::time::Duration,
) -> Option<[f32; 2]> {
    if repeat && !over_button && last.is_some() && shown_for < REPEAT_WINDOW {
        last
    } else {
        pointer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_vivecrafts_eight_actions_and_twelve_commands() {
        let s = VrSettings::default();
        let main = items(&s, false);
        assert_eq!(main[0], "key.drop");
        assert_eq!(main[7], "vivecraft.key.quickTorch");
        assert!(main[8..].iter().all(String::is_empty));
        assert!(items(&s, true).iter().all(String::is_empty));
        let q = quick_commands(&s);
        assert_eq!(
            (q[0].as_str(), q[11].as_str()),
            ("/gamemode survival", "praise the sun!")
        );
    }

    #[test]
    fn slots_and_commands_edit_and_round_trip_through_the_config() {
        let mut s = VrSettings::default();
        set_item(&mut s, true, 3, "key.inventory");
        set_quick_command(&mut s, 2, "/time set day");
        let mut loaded = VrSettings::default();
        loaded.load_json(&s.to_json());
        assert_eq!(items(&loaded, true)[3], "key.inventory");
        assert_eq!(quick_commands(&loaded)[2], "/time set day");
        reset(&mut loaded);
        assert!(items(&loaded, true).iter().all(String::is_empty));
        assert_eq!(items(&loaded, false)[1], "key.chat");
    }

    /// The middle of each button, from the ring's centre.
    fn centres(count: usize) -> Vec<(i32, i32)> {
        (0..count)
            .map(|i| {
                let [x, y, w, h] = button_rect(i, count, 120, [0, 0]);
                (x + w / 2, y + h / 2)
            })
            .collect()
    }

    #[test]
    fn the_buttons_sit_where_vivecraft_puts_them() {
        // Worked by hand from `GuiRadial.createButton`, for 120-pixel buttons.
        assert_eq!(
            centres(8),
            [
                (0, -44),
                (68, -22),
                (92, 0),
                (68, 22),
                (0, 44),
                (-68, 22),
                (-92, 0),
                (-68, -22)
            ]
        );
        // The user's own count. Button 1's x is 68, not the 69 real numbers give: in single
        // precision 1089 / 3025 is 0.36000001, so the ellipse gives 79.99999, cut to 79, and
        // 79 * 0.87 is cut to 68.
        assert_eq!(
            centres(10),
            [
                (0, -55),
                (68, -33),
                (97, -11),
                (97, 11),
                (68, 33),
                (0, 55),
                (-68, 33),
                (-97, 11),
                (-97, -11),
                (-68, -33)
            ]
        );
        let fourteen = centres(14);
        assert_eq!(
            &fourteen[..4],
            &[(0, -70), (70, -50), (90, -30), (114, -10)]
        );
        assert_eq!((fourteen[7], fourteen[11]), ((0, 70), (-114, -10)));
        // A wide label widens its button and pushes it out.
        assert_eq!(button_width(80), 120);
        assert_eq!(button_width(150), 154);
        let wide = button_rect(2, 8, 154, [213, 120]);
        assert_eq!(wide, [213 + 109 - 77, 110, 154, 20]);
    }

    #[test]
    fn a_tap_repeats_the_last_click_and_a_release_over_a_button_clicks_it() {
        let quick = std::time::Duration::from_millis(200);
        let slow = std::time::Duration::from_millis(800);
        let last = Some([300.0, 120.0]);
        // Tapped: released at once over the middle, where no button is.
        assert_eq!(
            release_point(Some([213.0, 120.0]), false, last, true, quick),
            last
        );
        // Over a button, its point.
        assert_eq!(
            release_point(Some([213.0, 76.0]), true, last, true, quick),
            Some([213.0, 76.0])
        );
        // Too late, repeat off, or nothing clicked yet: the pointer's point.
        for (repeat, after, last) in [
            (true, slow, last),
            (false, quick, last),
            (true, quick, None),
        ] {
            assert_eq!(
                release_point(Some([213.0, 120.0]), false, last, repeat, after),
                Some([213.0, 120.0])
            );
        }
        // Off the panel nothing is clicked.
        assert_eq!(release_point(None, false, last, true, slow), None);
    }

    #[test]
    fn cycling_walks_the_actions_then_frees_the_slot() {
        let actions = ["a", "b"];
        assert_eq!(next("", &actions), "a");
        assert_eq!(next("a", &actions), "b");
        assert_eq!(next("b", &actions), "");
        assert_eq!(next("zzz", &actions), "");
        assert_eq!(
            quick_command_number("vivecraft.key.quickcommand12"),
            Some(12)
        );
        assert_eq!(quick_command_number("vivecraft.key.quickcommand13"), None);
    }
}
