use crate::error::CliplyError;
use crate::logger;
use crate::runtime::AppContext;
use crate::services::remote_sync_service;
use crate::services::sync_control::SyncCancellation;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const INITIAL_DELAY: Duration = Duration::from_secs(20);
const CHECK_INTERVAL: Duration = Duration::from_secs(60);
// Consecutive failures double the wait (2m, 4m, ... up to 30m) so an
// unreachable provider does not burn a connection attempt and an error log
// line every single minute.
const MAX_BACKOFF: Duration = Duration::from_secs(30 * 60);

struct SchedulerSignal {
    running: Mutex<bool>,
    wake: Condvar,
    cancellation: SyncCancellation,
}

impl SchedulerSignal {
    fn new() -> Self {
        Self {
            running: Mutex::new(true),
            wake: Condvar::new(),
            cancellation: SyncCancellation::default(),
        }
    }

    fn is_running(&self) -> bool {
        *self
            .running
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn wait_timeout(&self, duration: Duration) -> bool {
        let running = self
            .running
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !*running {
            return false;
        }

        let (running, _) = self
            .wake
            .wait_timeout_while(running, duration, |running| *running)
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *running
    }

    fn stop(&self) {
        self.cancellation.cancel();
        let mut running = self
            .running
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *running = false;
        drop(running);
        self.wake.notify_all();
    }
}

pub struct AutoSyncSchedulerShutdown {
    signal: Arc<SchedulerSignal>,
    worker: Option<JoinHandle<()>>,
}

impl Drop for AutoSyncSchedulerShutdown {
    fn drop(&mut self) {
        self.signal.stop();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

pub fn start_auto_sync_scheduler(
    app: AppContext,
) -> Result<AutoSyncSchedulerShutdown, CliplyError> {
    let signal = Arc::new(SchedulerSignal::new());
    let thread_signal = Arc::clone(&signal);
    let worker = thread::Builder::new()
        .name("cliply-auto-sync".to_string())
        .spawn(move || {
            if !thread_signal.wait_timeout(INITIAL_DELAY) {
                return;
            }

            let mut consecutive_failures = 0u32;
            let mut last_error_message = String::new();

            while thread_signal.is_running() {
                match remote_sync_service::run_auto_sync_cycle(&app, thread_signal.cancellation.clone()) {
                    Ok(Some(result)) => {
                        consecutive_failures = 0;
                        last_error_message.clear();
                        logger::info(
                            &app,
                            "auto_sync_cycle",
                            format!(
                                "exported={} imported={} updated={} deleted={} conflicted={} snapshots={}",
                                result.exported_count,
                                result.imported_count,
                                result.updated_count,
                                result.deleted_count,
                                result.conflicted_count,
                                result.snapshot_count
                            ),
                        );
                        app.publish(crate::runtime::AppEvent::ClipboardItemsChanged);
                        app.publish(crate::runtime::AppEvent::RemoteSyncStatusChanged);
                    }
                    Ok(None) => {
                        consecutive_failures = 0;
                        last_error_message.clear();
                    }
                    Err(error) => {
                        consecutive_failures = consecutive_failures.saturating_add(1);
                        let message = error.to_string();
                        // Only log when the error changes or once every 10th
                        // repeat, so a dead provider cannot flood the log.
                        if message != last_error_message || consecutive_failures % 10 == 1 {
                            logger::error(
                                &app,
                                "auto_sync_cycle_failed",
                                format!("consecutive_failures={consecutive_failures} {message}"),
                            );
                            last_error_message = message;
                        }
                        app.publish(crate::runtime::AppEvent::RemoteSyncStatusChanged);
                    }
                }

                if !thread_signal.wait_timeout(next_interval(consecutive_failures)) {
                    break;
                }
            }
        })
        .map_err(|error| CliplyError::PlatformUnavailable(error.to_string()))?;

    Ok(AutoSyncSchedulerShutdown {
        signal,
        worker: Some(worker),
    })
}

fn next_interval(consecutive_failures: u32) -> Duration {
    if consecutive_failures == 0 {
        return CHECK_INTERVAL;
    }

    let exponent = consecutive_failures.min(5);
    let backoff = CHECK_INTERVAL.saturating_mul(2u32.saturating_pow(exponent));
    backoff.min(MAX_BACKOFF)
}

#[cfg(test)]
mod tests {
    use super::{next_interval, SchedulerSignal, CHECK_INTERVAL, MAX_BACKOFF};
    use std::sync::Arc;
    use std::thread;
    use std::time::{Duration, Instant};

    #[test]
    fn backoff_doubles_and_caps() {
        assert_eq!(next_interval(0), CHECK_INTERVAL);
        assert_eq!(next_interval(1), Duration::from_secs(120));
        assert_eq!(next_interval(2), Duration::from_secs(240));
        assert_eq!(next_interval(5), MAX_BACKOFF.min(Duration::from_secs(1920)));
        assert_eq!(next_interval(20), next_interval(5));
        assert!(next_interval(20) <= MAX_BACKOFF);
    }

    #[test]
    fn stop_interrupts_a_long_wait() {
        let signal = Arc::new(SchedulerSignal::new());
        let waiter_signal = Arc::clone(&signal);
        let started_at = Instant::now();
        let waiter = thread::spawn(move || waiter_signal.wait_timeout(Duration::from_secs(5)));

        thread::sleep(Duration::from_millis(20));
        signal.stop();

        assert!(!waiter.join().expect("waiter should finish"));
        assert!(started_at.elapsed() < Duration::from_secs(1));
    }
}
