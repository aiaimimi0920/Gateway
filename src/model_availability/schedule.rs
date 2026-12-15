use serde::Serialize;

const DAY: i64 = 86_400;
const CHECKS: [i64; 5] = [300, 1200, 7200, 43200, DAY];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct Record {
    pub last_at: Option<i64>,
    pub failed_since: Option<i64>,
    pub next_at: Option<i64>,
    pub hidden: bool,
    pub via_fallback: bool,
}

impl Record {
    pub fn success(when: i64, via_fallback: bool) -> Self {
        Self {
            last_at: Some(when),
            via_fallback,
            ..Self::default()
        }
    }

    pub fn fail(&mut self, started: i64, now: i64, test: bool) {
        self.last_at = Some(now);
        self.via_fallback = false;
        let Some(anchor) = self.failed_since else {
            self.restart(started);
            return;
        };
        // A red user failure never advances the test clock, even after long downtime.
        if !test || self.next_at.is_none_or(|due| started < due) {
            return;
        }
        // Coalesce missed intervals, but never hide without actually trying the day slot.
        if started >= anchor + DAY {
            self.hidden = true;
            self.next_at = Some(started + DAY);
        } else {
            self.next_at = CHECKS
                .iter()
                .map(|delay| anchor + delay)
                .find(|at| *at > started);
        }
    }

    pub fn restart(&mut self, now: i64) {
        self.hidden = false;
        self.failed_since = Some(now);
        self.next_at = Some(now + CHECKS[0]);
    }

    pub fn due(&self, now: i64) -> bool {
        match self.next_at {
            Some(at) => at <= now,
            None => self.last_at.is_none(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_clock_daily_recovery_and_manual_reset() {
        let start = 100;
        let mut r = Record::default();
        assert!(r.due(start));
        r.fail(start, start + 10, false);
        for delay in CHECKS {
            let at = start + delay;
            r.fail(at - 1, at - 1, false);
            assert!(!r.hidden);
            assert_eq!(r.next_at, Some(at));
            assert!(!r.due(at - 1));
            assert!(r.due(at));
            r.fail(at, at + 2, true);
        }
        assert!(r.hidden);
        assert_eq!(r.next_at, Some(start + 2 * DAY));
        r.fail(start + 2 * DAY, start + 2 * DAY, true);
        assert_eq!(r.next_at, Some(start + 3 * DAY));
        r.restart(222_222);
        assert!(!r.hidden);
        assert_eq!(r.next_at, Some(222_522));
        r = Record::success(222_223, true);
        assert!(!r.due(i64::MAX));
        assert_eq!(r.failed_since, None);
        r.fail(222_300, 222_303, false);
        assert_eq!(r.next_at, Some(222_600));
    }

    #[test]
    fn overdue_users_cannot_hide_and_early_manual_test_cannot_advance() {
        let mut r = Record::default();
        r.fail(0, 0, true);
        r.fail(30, 30, true);
        assert_eq!(r.next_at, Some(300));
        r.fail(9000, 9001, true);
        assert_eq!(r.next_at, Some(43200));
        r.fail(96000, 96001, false);
        assert!(!r.hidden);
        r.fail(96010, 96011, true);
        assert!(r.hidden);
        assert_eq!(r.next_at, Some(96010 + DAY));
    }
}
