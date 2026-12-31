mod memory;

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::domain::scraping::{CapacityError, MemoryUsage};

pub use memory::load_memory_usage;

#[derive(Debug, Clone, Copy)]
pub struct GateLimits {
    pub max_scrapes: usize,
    pub queue_wait: Duration,
    pub max_memory_percent: u8,
}

pub struct ScrapeGate {
    permits: Arc<Semaphore>,
    limits: GateLimits,
}

impl ScrapeGate {
    pub fn new(limits: GateLimits) -> Self {
        Self {
            permits: Arc::new(Semaphore::new(limits.max_scrapes.max(1))),
            limits,
        }
    }

    pub async fn enter(&self) -> Result<OwnedSemaphorePermit, CapacityError> {
        let permit = self.wait_for_permit().await?;
        if self.limits.max_memory_percent > 0
            && let Some(usage) = load_memory_usage().await
        {
            self.check_memory(usage)?;
        }
        Ok(permit)
    }

    async fn wait_for_permit(&self) -> Result<OwnedSemaphorePermit, CapacityError> {
        let busy = CapacityError::Busy {
            max_scrapes: self.limits.max_scrapes,
        };
        let acquire = Arc::clone(&self.permits).acquire_owned();
        match tokio::time::timeout(self.limits.queue_wait, acquire).await {
            Ok(Ok(permit)) => Ok(permit),
            Ok(Err(_)) | Err(_) => Err(busy),
        }
    }

    fn check_memory(&self, usage: MemoryUsage) -> Result<(), CapacityError> {
        let max_percent = self.limits.max_memory_percent;
        if !usage.is_over(max_percent) {
            return Ok(());
        }
        let percent = usage.get_percent().unwrap_or(100);
        tracing::warn!(
            percent,
            max_percent,
            "refused a scrape because memory use was high"
        );
        Err(CapacityError::MemoryHigh {
            percent,
            max_percent,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{GateLimits, ScrapeGate};
    use crate::domain::scraping::{CapacityError, MemoryUsage};

    fn gate(max_scrapes: usize) -> ScrapeGate {
        ScrapeGate::new(GateLimits {
            max_scrapes,
            queue_wait: Duration::from_millis(20),
            max_memory_percent: 85,
        })
    }

    #[tokio::test]
    async fn refuses_when_every_slot_stays_busy() {
        let gate = gate(1);
        let held = gate.wait_for_permit().await.unwrap();
        assert_eq!(
            gate.wait_for_permit().await.unwrap_err(),
            CapacityError::Busy { max_scrapes: 1 }
        );
        drop(held);
        assert!(gate.wait_for_permit().await.is_ok());
    }

    #[tokio::test]
    async fn queued_request_gets_a_freed_slot() {
        let gate = ScrapeGate::new(GateLimits {
            max_scrapes: 1,
            queue_wait: Duration::from_secs(2),
            max_memory_percent: 0,
        });
        let held = gate.wait_for_permit().await.unwrap();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(20)).await;
            drop(held);
        });
        assert!(gate.wait_for_permit().await.is_ok());
    }

    #[test]
    fn refuses_high_memory() {
        let usage = MemoryUsage {
            current: 1900,
            inactive_file: 0,
            limit: 2000,
        };
        assert_eq!(
            gate(2).check_memory(usage),
            Err(CapacityError::MemoryHigh {
                percent: 95,
                max_percent: 85
            })
        );
    }

    #[test]
    fn accepts_normal_memory() {
        let usage = MemoryUsage {
            current: 1000,
            inactive_file: 0,
            limit: 2000,
        };
        assert_eq!(gate(2).check_memory(usage), Ok(()));
    }
}
