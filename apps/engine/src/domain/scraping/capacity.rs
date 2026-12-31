#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryUsage {
    pub current: u64,
    pub inactive_file: u64,
    pub limit: u64,
}

impl MemoryUsage {
    pub const fn working_set(&self) -> u64 {
        self.current.saturating_sub(self.inactive_file)
    }

    pub fn get_percent(&self) -> Option<u8> {
        if self.limit == 0 {
            return None;
        }
        let percent = u128::from(self.working_set()) * 100 / u128::from(self.limit);
        Some(u8::try_from(percent.min(100)).unwrap_or(100))
    }

    pub fn is_over(&self, max_percent: u8) -> bool {
        max_percent > 0 && self.get_percent().is_some_and(|p| p >= max_percent)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CapacityError {
    #[error(
        "all {max_scrapes} scrape slots stayed busy for the queue time; retry later or send the request to another server"
    )]
    Busy { max_scrapes: usize },
    #[error(
        "memory use is {percent}% of the limit (maximum {max_percent}%); retry later or send the request to another server"
    )]
    MemoryHigh { percent: u8, max_percent: u8 },
}

#[cfg(test)]
mod tests {
    use super::MemoryUsage;

    const MIB: u64 = 1024 * 1024;

    const fn usage(current: u64, inactive_file: u64, limit: u64) -> MemoryUsage {
        MemoryUsage {
            current: current * MIB,
            inactive_file: inactive_file * MIB,
            limit: limit * MIB,
        }
    }

    #[test]
    fn subtracts_inactive_file_cache() {
        let u = usage(1800, 400, 2048);
        assert_eq!(u.working_set(), 1400 * MIB);
        assert_eq!(u.get_percent(), Some(68));
    }

    #[test]
    fn is_over_at_or_above_the_maximum() {
        assert!(usage(1750, 0, 2048).is_over(85));
        assert!(!usage(1700, 0, 2048).is_over(85));
    }

    #[test]
    fn zero_maximum_turns_the_check_off() {
        assert!(!usage(2048, 0, 2048).is_over(0));
    }

    #[test]
    fn zero_limit_has_no_percent() {
        assert_eq!(usage(100, 0, 0).get_percent(), None);
        assert!(!usage(100, 0, 0).is_over(50));
    }

    #[test]
    fn cache_larger_than_current_saturates() {
        assert_eq!(usage(100, 200, 2048).working_set(), 0);
    }
}
