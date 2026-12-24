//! The display rate and the performance levels Horizon asks the headset's runtime for, as
//! pure decisions (the OpenXR calls are in `lib.rs`): which of the offered rates is nearest the
//! wanted one, whether 120 Hz is among them, and which level `HORIZON_XR_PERF` names.
use openxr as xr;
use std::time::{Duration, Instant};

/// The offered rate nearest `wanted`, the lower one when two are as near.
pub fn nearest_rate(rates: &[f32], wanted: f32) -> Option<f32> {
    rates.iter().copied().min_by(|a, b| {
        (a - wanted)
            .abs()
            .total_cmp(&(b - wanted).abs())
            .then(a.total_cmp(b))
    })
}

/// Whether `hz` (within half a hertz) is offered.
pub fn offers(rates: &[f32], hz: f32) -> bool {
    rates.iter().any(|r| (r - hz).abs() < 0.5)
}

/// The log line that tells a tester what the headset can do and what Horizon chose.
pub fn rate_report(rates: &[f32], current: Option<f32>, wanted: f32) -> String {
    let chosen = nearest_rate(rates, wanted);
    format!(
        "refresh rates {rates:?}, now {current:?}, 120 Hz {}, wanted {wanted} -> {chosen:?}",
        if offers(rates, 120.0) {
            "offered"
        } else {
            "NOT offered"
        }
    )
}

/// `HORIZON_XR_PERF`, or the setting `horizonPerformanceLevel`: `low` (`power_savings`),
/// `sustained_low`, `sustained_high` (the default) or `boost`.
pub fn perf_level(text: Option<&str>) -> xr::sys::PerfSettingsLevelEXT {
    use xr::sys::PerfSettingsLevelEXT as L;
    match text.map(|t| t.trim().to_ascii_lowercase()).as_deref() {
        Some("low" | "power_savings") => L::POWER_SAVINGS,
        Some("sustained_low") => L::SUSTAINED_LOW,
        Some("boost") => L::BOOST,
        _ => L::SUSTAINED_HIGH,
    }
}

/// Something the runtime is asked to set: asked again when the wanted value changes, when the
/// session starts anew (the headset forgets it asleep), and a while after a refusal.
#[derive(Clone, Copy, Debug)]
pub struct Asked<T> {
    set: Option<T>,
    refused: Option<(T, Instant)>,
}

/// How long a refused value waits: asked each frame, it would fill the log.
const ASK_AGAIN: Duration = Duration::from_secs(10);

impl<T> Default for Asked<T> {
    fn default() -> Self {
        Self {
            set: None,
            refused: None,
        }
    }
}

impl<T: Copy + PartialEq> Asked<T> {
    /// Whether `wanted` is to be asked for now.
    pub fn due(&self, wanted: T, now: Instant) -> bool {
        self.set != Some(wanted)
            && self
                .refused
                .is_none_or(|(value, at)| value != wanted || now >= at + ASK_AGAIN)
    }

    /// The runtime's answer: only a value it took is remembered as set.
    pub fn answered(&mut self, wanted: T, taken: bool, now: Instant) {
        (self.set, self.refused) = if taken {
            (Some(wanted), None)
        } else {
            (None, Some((wanted, now)))
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_asked_until_it_is_taken_and_again_in_a_new_session() {
        let start = Instant::now();
        let mut rate = Asked::default();
        assert!(rate.due(90.0, start));
        // Refused: not remembered as set, but not asked on every frame either.
        rate.answered(90.0, false, start);
        assert!(!rate.due(90.0, start + ASK_AGAIN / 2));
        assert!(rate.due(120.0, start), "another value does not wait");
        assert!(rate.due(90.0, start + ASK_AGAIN));
        // Taken: asked no more, until the player picks another.
        rate.answered(90.0, true, start);
        assert!(!rate.due(90.0, start + ASK_AGAIN * 9));
        assert!(rate.due(72.0, start));
        // What a session starts with, the first or the one after a sleep.
        assert!(Asked::default().due(90.0, start));
    }

    #[test]
    fn the_nearest_offered_rate_wins_and_ties_go_low() {
        let quest = [72.0, 80.0, 90.0, 120.0];
        assert_eq!(nearest_rate(&quest, 120.0), Some(120.0));
        assert_eq!(nearest_rate(&quest, 100.0), Some(90.0));
        // 105 is as near 90 as 120: the lower rate is the one a headset can hold.
        assert_eq!(nearest_rate(&quest, 105.0), Some(90.0));
        assert_eq!(nearest_rate(&[], 90.0), None);
    }

    #[test]
    fn the_report_says_whether_120_hz_is_there() {
        assert!(rate_report(&[72.0, 90.0], Some(72.0), 120.0).contains("120 Hz NOT offered"));
        let report = rate_report(&[72.0, 90.0, 120.0], Some(90.0), 120.0);
        assert!(report.contains("120 Hz offered"), "{report}");
        assert!(report.ends_with("-> Some(120.0)"), "{report}");
    }

    #[test]
    fn the_performance_level_defaults_to_sustained_high() {
        use xr::sys::PerfSettingsLevelEXT as L;
        assert_eq!(perf_level(None), L::SUSTAINED_HIGH);
        assert_eq!(perf_level(Some("BOOST")), L::BOOST);
        assert_eq!(perf_level(Some("sustained_low")), L::SUSTAINED_LOW);
        assert_eq!(perf_level(Some("nonsense")), L::SUSTAINED_HIGH);
    }

    #[test]
    fn every_value_of_the_performance_setting_is_a_level() {
        use xr::sys::PerfSettingsLevelEXT as L;
        let levels: Vec<_> = horizon_vivecraft::settings::VR_PERFORMANCE_LEVEL
            .iter()
            .map(|name| perf_level(Some(name)))
            .collect();
        assert_eq!(
            levels,
            [L::SUSTAINED_HIGH, L::SUSTAINED_LOW, L::POWER_SAVINGS]
        );
    }
}
