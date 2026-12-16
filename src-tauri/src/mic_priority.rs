//! Microphone priority selection.
//!
//! The declared config carries an ordered list of microphone name
//! patterns (`microphones.priority`, highest priority first). A
//! pattern matches a device when the device name contains it,
//! case-insensitively (substring match). At the start of every
//! recording the highest-priority pattern that matches a present
//! device wins; when no pattern matches, the caller falls back to
//! the system default input device. A connected Bluetooth microphone
//! at the top of the list is therefore preferred while present, and
//! the next present device (for example the built-in microphone) is
//! used on the next recording once it disconnects.

/// Pick the device name to use from the present device names, given
/// the priority patterns in order. Returns the present device's
/// exact name, or `None` when no pattern matches any present device.
pub fn select_by_priority(present: &[String], priority: &[String]) -> Option<String> {
    for pattern in priority {
        let needle = pattern.trim().to_lowercase();
        if needle.is_empty() {
            continue;
        }
        if let Some(device) = present
            .iter()
            .find(|name| name.to_lowercase().contains(&needle))
        {
            return Some(device.clone());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn highest_priority_present_wins() {
        let present = names(&["Built-in Microphone", "AirPods Pro"]);
        let priority = names(&["Bluetooth", "AirPods", "Built-in"]);
        assert_eq!(
            select_by_priority(&present, &priority).as_deref(),
            Some("AirPods Pro")
        );
    }

    #[test]
    fn falls_back_when_preferred_disconnects() {
        // The Bluetooth device is gone; the built-in is next.
        let present = names(&["Built-in Microphone"]);
        let priority = names(&["AirPods", "Built-in"]);
        assert_eq!(
            select_by_priority(&present, &priority).as_deref(),
            Some("Built-in Microphone")
        );
    }

    #[test]
    fn no_match_returns_none() {
        let present = names(&["Built-in Microphone"]);
        let priority = names(&["AirPods"]);
        assert_eq!(select_by_priority(&present, &priority), None);
        assert_eq!(select_by_priority(&present, &[]), None);
        assert_eq!(select_by_priority(&[], &priority), None);
    }

    #[test]
    fn matching_is_case_insensitive_substring() {
        let present = names(&["Jabra Evolve2 65"]);
        let priority = names(&["jabra evolve"]);
        assert_eq!(
            select_by_priority(&present, &priority).as_deref(),
            Some("Jabra Evolve2 65")
        );
    }
}
