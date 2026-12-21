use std::time::Duration;

use super::PROGRESS_INTERVAL;

#[test]
fn progress_events_are_limited_to_four_per_second() {
    assert!(Duration::from_secs(1).as_millis() / PROGRESS_INTERVAL.as_millis() <= 4);
}
