//! Estimación del reloj del servidor.

use std::collections::VecDeque;

use protocol::ServerTime;

/// Instante en el reloj local, en segundos desde un origen arbitrario.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct LocalTime(pub f64);

/// Medidas que se recuerdan. Con un ping por segundo cubren unos 16 segundos.
const WINDOW: usize = 16;

#[derive(Debug, Clone, Copy)]
struct Measurement {
    offset: f64,
    rtt: f64,
}

/// Traduce el reloj local al del servidor a partir de los ping.
///
/// Usa la medida con menor ida y vuelta de las recientes: es la que menos espera en
/// colas ha sufrido, así que su error por asimetría es el más pequeño.
#[derive(Debug, Clone, Default)]
pub struct ServerClock {
    measurements: VecDeque<Measurement>,
}

impl ServerClock {
    /// Añade una medida. Descarta las imposibles, con respuesta anterior al envío.
    pub fn record(&mut self, sent: LocalTime, server: ServerTime, received: LocalTime) {
        let rtt = received.0 - sent.0;
        if !(rtt.is_finite() && rtt >= 0.0 && server.0.is_finite()) {
            return;
        }
        if self.measurements.len() == WINDOW {
            self.measurements.pop_front();
        }
        self.measurements.push_back(Measurement {
            offset: server.0 - (sent.0 + rtt / 2.0),
            rtt,
        });
    }

    fn best(&self) -> Option<Measurement> {
        self.measurements
            .iter()
            .copied()
            .min_by(|a, b| a.rtt.total_cmp(&b.rtt))
    }

    /// Hora del servidor en el instante local `now`, o `None` si aún no hay medidas.
    #[must_use]
    pub fn server_time(&self, now: LocalTime) -> Option<ServerTime> {
        self.best().map(|m| ServerTime(now.0 + m.offset))
    }

    /// Ida y vuelta de la mejor medida reciente, en segundos.
    #[must_use]
    pub fn rtt(&self) -> Option<f64> {
        self.best().map(|m| m.rtt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symmetric_latency_gives_the_exact_offset() {
        let mut clock = ServerClock::default();
        assert_eq!(clock.server_time(LocalTime(0.0)), None);
        // El servidor va 500 s por delante; 40 ms de ida y 40 ms de vuelta.
        clock.record(LocalTime(10.0), ServerTime(510.04), LocalTime(10.08));
        let now = clock.server_time(LocalTime(20.0)).unwrap();
        assert!((now.0 - 520.0).abs() < 1e-9);
    }

    #[test]
    fn a_congested_measurement_does_not_move_the_clock() {
        let mut clock = ServerClock::default();
        clock.record(LocalTime(10.0), ServerTime(510.04), LocalTime(10.08));
        // Vuelta atascada: por sí sola daría un error de 400 ms.
        clock.record(LocalTime(11.0), ServerTime(511.04), LocalTime(11.88));
        let now = clock.server_time(LocalTime(20.0)).unwrap();
        assert!((now.0 - 520.0).abs() < 1e-9);
    }

    #[test]
    fn old_measurements_expire_so_clock_drift_is_followed() {
        let mut clock = ServerClock::default();
        clock.record(LocalTime(0.0), ServerTime(0.0), LocalTime(0.0));
        for i in 1..=WINDOW {
            let sent = i as f64;
            clock.record(
                LocalTime(sent),
                ServerTime(sent + 1.01),
                LocalTime(sent + 0.02),
            );
        }
        let now = clock.server_time(LocalTime(100.0)).unwrap();
        assert!((now.0 - 101.0).abs() < 1e-9);
    }

    #[test]
    fn impossible_measurements_are_ignored() {
        let mut clock = ServerClock::default();
        clock.record(LocalTime(5.0), ServerTime(1.0), LocalTime(4.0));
        assert_eq!(clock.rtt(), None);
    }
}
