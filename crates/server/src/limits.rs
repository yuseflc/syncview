//! Límite de frecuencia.

use std::time::Instant;

/// Permite `rate` mensajes por segundo de media y ráfagas de hasta `burst`.
#[derive(Debug)]
pub(crate) struct RateLimit {
    rate: f64,
    burst: f64,
    available: f64,
    updated: Instant,
}

impl RateLimit {
    pub(crate) fn new(rate: f64, burst: f64, now: Instant) -> Self {
        Self {
            rate,
            burst,
            available: burst,
            updated: now,
        }
    }

    /// Descuenta un mensaje. Devuelve `false` si excede el límite.
    pub(crate) fn allow(&mut self, now: Instant) -> bool {
        let elapsed = now.duration_since(self.updated).as_secs_f64();
        self.updated = now;
        self.available = (self.available + elapsed * self.rate).min(self.burst);
        if self.available < 1.0 {
            return false;
        }
        self.available -= 1.0;
        true
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn bursts_are_allowed_and_then_refill_over_time() {
        let start = Instant::now();
        let mut limit = RateLimit::new(2.0, 3.0, start);
        assert!((0..3).all(|_| limit.allow(start)));
        assert!(!limit.allow(start));
        let later = start + Duration::from_millis(500);
        assert!(limit.allow(later));
        assert!(!limit.allow(later));
        let much_later = later + Duration::from_secs(60);
        assert_eq!((0..10).filter(|_| limit.allow(much_later)).count(), 3);
    }
}
