use super::*;
use std::cell::Cell;
use std::sync::{Mutex, MutexGuard, TryLockError};

thread_local! {static TIMES:Cell<[f64;5]>=const {Cell::new([0.;5])};}
pub(crate) struct Timer(usize, Instant);
impl Timer {
    pub(super) fn analysis() -> Self {
        Self(0, Instant::now())
    }
}
impl Drop for Timer {
    fn drop(&mut self) {
        TIMES.with(|c| {
            let mut t = c.get();
            t[self.0] += self.1.elapsed().as_secs_f64();
            c.set(t)
        })
    }
}
pub(crate) fn take() -> Value {
    let [analysis, transcode, verify, wait, integrity] = TIMES.with(Cell::take);
    json!({"analysis":analysis,"decodeFilterEncode":transcode,"vmaf":verify,"queueWait":wait,"integrity":integrity})
}
pub(super) fn timed_integrity<T>(f: impl FnOnce() -> T) -> T {
    let _timer = Timer(4, Instant::now());
    f()
}
pub(super) fn timed_encode<T>(f: impl FnOnce() -> T) -> T {
    let _timer = Timer(1, Instant::now());
    f()
}
pub(super) fn timed_verify<T>(f: impl FnOnce() -> T) -> T {
    let _timer = Timer(2, Instant::now());
    f()
}

// One pending candidate per lane can release its encoder during final scoring.
// Publication and retries stay with the owner of the temporary file.
pub(crate) struct Lane<'a> {
    encoder: &'a Mutex<()>,
    verifier: &'a Mutex<()>,
    permit: Option<MutexGuard<'a, ()>>,
}
fn acquire<'a>(lock: &'a Mutex<()>, stop: &dyn Fn() -> bool) -> Result<MutexGuard<'a, ()>> {
    loop {
        if stop() {
            return Err("Arrêté".into());
        }
        match lock.try_lock() {
            Ok(g) => return Ok(g),
            Err(TryLockError::WouldBlock) => thread::sleep(Duration::from_millis(15)),
            Err(_) => return Err("File interrompue".into()),
        }
    }
}
impl<'a> Lane<'a> {
    pub(crate) fn new(
        encoder: &'a Mutex<()>,
        verifier: &'a Mutex<()>,
        stop: &dyn Fn() -> bool,
    ) -> Result<Self> {
        Ok(Self {
            encoder,
            verifier,
            permit: Some(acquire(encoder, stop)?),
        })
    }
    pub(super) fn verify<T>(
        &mut self,
        f: impl FnOnce() -> Result<T>,
        stop: &dyn Fn() -> bool,
    ) -> Result<T> {
        self.permit.take();
        let guard = {
            let _timer = Timer(3, Instant::now());
            acquire(self.verifier, stop)?
        };
        let value = timed_verify(f)?;
        drop(guard);
        Ok(value)
    }
    pub(super) fn resume(&mut self, stop: &dyn Fn() -> bool) -> Result<()> {
        if self.permit.is_none() {
            let _timer = Timer(3, Instant::now());
            self.permit = Some(acquire(self.encoder, stop)?);
        }
        Ok(())
    }
}
#[test]
fn pipeline_releases_encoder_before_scoring() {
    let enc = Mutex::new(());
    let metric = Mutex::new(());
    let mut lane = Lane::new(&enc, &metric, &|| false).unwrap();
    lane.verify(
        || {
            assert!(enc.try_lock().is_ok());
            assert!(metric.try_lock().is_err());
            Ok(())
        },
        &|| false,
    )
    .unwrap();
    assert!(enc.try_lock().is_ok());
    lane.resume(&|| false).unwrap();
    assert!(enc.try_lock().is_err());
    assert!(lane.verify(|| Ok(()), &|| true).is_err());
    assert!(enc.try_lock().is_ok());
}
