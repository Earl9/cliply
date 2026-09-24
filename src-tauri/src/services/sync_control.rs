use crate::error::CliplyError;
use std::io;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

const CYCLE_TIMEOUT: Duration = Duration::from_secs(5 * 60);

#[derive(Clone, Default)]
pub(crate) struct SyncCancellation(Arc<AtomicBool>);

impl SyncCancellation {
    pub(crate) fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
}

/// A cooperative cycle budget checked between provider operations and FTP
/// transfer chunks. Socket timeouts bound stalled I/O, not total cycle duration.
#[derive(Clone)]
pub(crate) struct SyncControl {
    cancellation: SyncCancellation,
    deadline: Instant,
}

impl Default for SyncControl {
    fn default() -> Self {
        Self::new(SyncCancellation::default())
    }
}

impl SyncControl {
    pub(crate) fn new(cancellation: SyncCancellation) -> Self {
        Self::with_timeout(cancellation, CYCLE_TIMEOUT)
    }

    fn with_timeout(cancellation: SyncCancellation, timeout: Duration) -> Self {
        Self {
            cancellation,
            deadline: Instant::now() + timeout,
        }
    }

    pub(crate) fn check(&self) -> Result<(), CliplyError> {
        self.io_timeout(CYCLE_TIMEOUT)
            .map(|_| ())
            .map_err(|error| CliplyError::Sync(error.to_string()))
    }

    pub(crate) fn io_timeout(&self, maximum: Duration) -> io::Result<Duration> {
        if self.cancellation.0.load(Ordering::Acquire) {
            return Err(io::Error::other("同步已取消"));
        }
        let remaining = self.deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "本轮同步已超时，下轮将继续重试",
            ));
        }
        Ok(remaining.min(maximum))
    }
}

pub(crate) struct CancellableReader<'a, R> {
    pub(crate) inner: R,
    pub(crate) control: &'a SyncControl,
}

impl<R: io::Read> io::Read for CancellableReader<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.control.io_timeout(CYCLE_TIMEOUT)?;
        self.inner.read(buffer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn cancellation_and_deadline_stop_subsequent_work() {
        let cancellation = SyncCancellation::default();
        let control = SyncControl::new(cancellation.clone());
        assert!(control.check().is_ok());
        cancellation.cancel();
        assert!(control.clone().check().is_err());
        assert!(CancellableReader {
            inner: &b"data"[..],
            control: &control
        }
        .read(&mut [0; 4])
        .is_err());
        let expired = SyncControl::with_timeout(SyncCancellation::default(), Duration::ZERO);
        assert_eq!(
            expired
                .io_timeout(Duration::from_secs(12))
                .unwrap_err()
                .kind(),
            io::ErrorKind::TimedOut
        );
    }
}
