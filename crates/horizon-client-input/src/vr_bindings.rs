//! Rebindable Quest gameplay inputs. Main/off follow reverseHands; poses never affect buttons.
use crate::headset::{HandButtons, VrSettings};

/// `hands` is main, off, rather than physical left, right. Values preserve analog triggers.
pub fn value(settings: &VrSettings, action: &str, hands: [HandButtons; 2], menu: bool) -> f32 {
    let source = settings.enum_name(action);
    let button = match source {
        "MAIN_TRIGGER" => return hands[0].trigger,
        "OFF_TRIGGER" => return hands[1].trigger,
        "MAIN_GRIP" => return hands[0].grip,
        "OFF_GRIP" => return hands[1].grip,
        "MAIN_PRIMARY" => hands[0].primary,
        "MAIN_SECONDARY" => hands[0].secondary,
        "OFF_PRIMARY" => hands[1].primary,
        "OFF_SECONDARY" => hands[1].secondary,
        "MAIN_STICK" => hands[0].stick_click,
        "OFF_STICK" => hands[1].stick_click,
        "MENU" => menu,
        _ => false,
    };
    f32::from(u8::from(button))
}

pub fn held(settings: &VrSettings, action: &str, hands: [HandButtons; 2], menu: bool) -> bool {
    value(settings, action, hands, menu) > 0.5
}

/// The hand (0 main, 1 off) whose controller carries `action`'s button
/// (`MCVR.findActiveBindingControllerType`), none when it is unbound.
pub fn hand(settings: &VrSettings, action: &str) -> Option<usize> {
    let source = settings.enum_name(action);
    if source.starts_with("MAIN_") {
        Some(0)
    } else if source.starts_with("OFF_") {
        Some(1)
    } else {
        None
    }
}

/// The virtual pad's button for a vanilla action a Quest binding presses: the one the action
/// sits on by default (`gamepad::ACTIONS`), which the game's pad routing runs as that action.
/// Official Horizon moves them now and then (drop left B for the D-pad's down, chat the
/// D-pad's right, which now opens its stick-driven radial), so they are looked up, not fixed.
pub fn pad_button(action: &str) -> Option<crate::gamepad::Button> {
    crate::gamepad::PadSettings::default_of(action)
}

/// A UI / bow grab consumes physical triggers only, not other rebound buttons.
pub fn uncaptured_value(
    settings: &VrSettings,
    action: &str,
    mut hands: [HandButtons; 2],
    captured: [bool; 2],
) -> f32 {
    for (hand, taken) in hands.iter_mut().zip(captured) {
        if taken {
            hand.trigger = 0.0;
        }
    }
    value(settings, action, hands, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_binding_names_the_hand_its_button_is_on() {
        let mut settings = VrSettings::default();
        assert_eq!(hand(&settings, "questBindRadial"), None);
        settings.set("questBindRadial", "MAIN_SECONDARY");
        assert_eq!(hand(&settings, "questBindRadial"), Some(0));
        settings.set("questBindRadial", "OFF_STICK");
        assert_eq!(hand(&settings, "questBindRadial"), Some(1));
        assert_eq!(hand(&settings, "questBindMenu"), Some(1));
    }

    #[test]
    fn the_actions_quest_bindings_press_sit_on_pad_buttons_of_their_own() {
        let actions = [
            "key.jump",
            "key.inventory",
            "key.drop",
            "key.swapOffhand",
            "key.chat",
            "key.sprint",
            "key.sneak",
        ];
        let radial = pad_button(crate::gamepad::RADIAL);
        let mut seen = Vec::new();
        for action in actions {
            let button = pad_button(action).unwrap_or_else(|| panic!("{action} has no button"));
            assert!(!seen.contains(&button), "{action} shares {button:?}");
            assert_ne!(Some(button), radial, "{action} would open the pad's radial");
            seen.push(button);
        }
    }

    #[test]
    fn captured_triggers_do_not_suppress_other_hands_or_rebound_face_buttons() {
        let mut settings = VrSettings::default();
        let hands = [
            HandButtons {
                trigger: 0.8,
                primary: true,
                ..Default::default()
            },
            HandButtons {
                trigger: 0.9,
                ..Default::default()
            },
        ];
        assert_eq!(
            uncaptured_value(&settings, "questBindAttack", hands, [true, false]),
            0.0
        );
        assert_eq!(
            uncaptured_value(&settings, "questBindOffAttack", hands, [true, false]),
            0.9
        );
        settings.set("questBindAttack", "MAIN_PRIMARY");
        assert_eq!(
            uncaptured_value(&settings, "questBindAttack", hands, [true, true]),
            1.0
        );
    }

    #[test]
    fn defaults_and_rebinding_route_actual_hand_states_and_round_trip() {
        let mut settings = VrSettings::default();
        let hands = [
            HandButtons {
                secondary: true,
                trigger: 0.75,
                ..Default::default()
            },
            HandButtons {
                primary: true,
                ..Default::default()
            },
        ];
        assert!(held(&settings, "questBindJump", hands, false));
        assert!(!held(&settings, "questBindInventory", hands, false));
        assert_eq!(value(&settings, "questBindAttack", hands, false), 0.75);
        assert!(settings.set("questBindJump", "OFF_PRIMARY"));
        assert!(settings.set("questBindAttack", "NONE"));
        let mut restored = VrSettings::default();
        restored.load_json(&settings.to_json());
        assert!(held(&restored, "questBindJump", hands, false));
        assert!(!held(
            &restored,
            "questBindJump",
            [hands[0], HandButtons::default()],
            false
        ));
        assert_eq!(value(&restored, "questBindAttack", hands, false), 0.0);
        assert!(!restored.set("questBindJump", "INVALID"));
    }
}
