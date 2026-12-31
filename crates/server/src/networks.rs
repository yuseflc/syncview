//! Cuánto puede abrir cada red, para que una sola persona no ocupe el servidor.
//!
//! Solo se cuenta lo que hay abierto en cada momento: de una red sin nada abierto no queda
//! rastro. Las direcciones no salen de la memoria, ni siquiera hacia el registro.

use std::collections::HashMap;
use std::fmt;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Conexiones simultáneas desde una misma red. Son seis salas llenas, porque en una residencia
/// o con datos móviles mucha gente comparte dirección.
pub const CONNECTIONS_PER_NETWORK: usize = 60;

/// Conexiones de más que se admiten a quien vuelve a su sitio. Tras un corte, el servidor tarda
/// unos segundos en dar por muerta la conexión anterior y mientras tanto cuentan las dos.
pub const SPARE_CONNECTIONS_PER_NETWORK: usize = 60;

/// Salas abiertas a la vez que se han creado desde una misma red.
pub const ROOMS_PER_NETWORK: usize = 20;

/// Redes que se cuentan a la vez. Acota la memoria a cerca de un megabyte.
const MAX_NETWORKS: usize = 20_000;

/// Conjunto de direcciones que se cuentan juntas.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Network {
    prefix: u128,
    length: u32,
}

impl fmt::Debug for Network {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Network(..)")
    }
}

/// Redes a las que pertenece una dirección, cada una con cuántas veces el límite se le permite.
///
/// En IPv4 es la propia dirección. En IPv6 cada persona tiene muchísimas y cambia de una a otra,
/// así que se cuenta por bloques. Un /56 es lo que un operador suele dar a una casa. Hay quien
/// consigue un /48, con 256 de esos bloques: también se cuenta entero, con más margen porque
/// puede ser de muchas casas.
fn networks(address: IpAddr) -> Vec<(Network, usize)> {
    let block = |address: u128, length: u32| Network {
        prefix: address & (u128::MAX << (128 - length)),
        length,
    };
    match address.to_canonical() {
        IpAddr::V4(address) => vec![(block(address.to_ipv6_mapped().to_bits(), 128), 1)],
        IpAddr::V6(address) => {
            let address = address.to_bits();
            vec![(block(address, 56), 1), (block(address, 48), 4)]
        }
    }
}

/// Cuántas cosas de un tipo tiene abiertas cada red.
#[derive(Debug, Default)]
pub(crate) struct Tally(Mutex<HashMap<Network, usize>>);

impl Tally {
    /// Cuenta una más, salvo que su red ya tenga `limit`.
    pub(crate) fn admit(self: &Arc<Self>, address: IpAddr, limit: usize) -> Option<Permit> {
        let networks = networks(address);
        let mut counts = self.lock();
        let is_full = networks.iter().any(|(network, share)| {
            counts.get(network).map_or_else(
                || counts.len() >= MAX_NETWORKS,
                |count| *count >= limit * share,
            )
        });
        if is_full {
            return None;
        }
        for (network, _) in networks {
            *counts.entry(network).or_default() += 1;
        }
        Some(Permit {
            tally: Arc::clone(self),
            address,
        })
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<Network, usize>> {
        // Ninguna operación deja el mapa a medias, así que sigue sirviendo tras un pánico.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Sitio que ocupa una conexión o una sala en la cuenta de su red. Al soltarlo queda libre.
pub(crate) struct Permit {
    tally: Arc<Tally>,
    address: IpAddr,
}

impl Permit {
    /// Dirección desde la que se ha pedido.
    pub(crate) fn address(&self) -> IpAddr {
        self.address
    }

    /// Indica si su red tiene más de `limit`, contando este.
    pub(crate) fn exceeds(&self, limit: usize) -> bool {
        let counts = self.tally.lock();
        networks(self.address).iter().any(|(network, share)| {
            counts
                .get(network)
                .is_some_and(|count| *count > limit * share)
        })
    }
}

impl fmt::Debug for Permit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Permit(..)")
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        let mut counts = self.tally.lock();
        for (network, _) in networks(self.address) {
            if let Some(count) = counts.get_mut(&network) {
                *count -= 1;
                if *count == 0 {
                    counts.remove(&network);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn admit(tally: &Arc<Tally>, address: &str, limit: usize) -> Option<Permit> {
        tally.admit(address.parse().unwrap(), limit)
    }

    #[test]
    fn each_ipv4_address_has_its_own_count() {
        let tally = Arc::default();
        let first = admit(&tally, "198.51.100.7", 2).unwrap();
        // La misma dirección, escrita como IPv6.
        let _second = admit(&tally, "::ffff:198.51.100.7", 2).unwrap();
        assert!(admit(&tally, "198.51.100.7", 2).is_none());
        assert!(admit(&tally, "198.51.100.8", 2).is_some());
        drop(first);
        assert!(admit(&tally, "198.51.100.7", 2).is_some());
    }

    #[test]
    fn changing_ipv6_address_does_not_help() {
        let tally = Arc::default();
        let _first = admit(&tally, "2001:db8:1:100::1", 2).unwrap();
        let _second = admit(&tally, "2001:db8:1:1ff:a:b:c:d", 2).unwrap();
        assert!(admit(&tally, "2001:db8:1:180::9", 2).is_none());
        // El bloque de al lado es de otra casa.
        assert!(admit(&tally, "2001:db8:1:200::1", 2).is_some());
    }

    #[test]
    fn a_large_ipv6_block_is_limited_as_a_whole() {
        let tally = Arc::default();
        let block = |i: usize| format!("2001:db8:1:{:x}::1", i * 0x100);
        let permits: Vec<_> = (0..256)
            .filter_map(|i| admit(&tally, &block(i), 5))
            .collect();
        assert_eq!(permits.len(), 20);
        assert!(admit(&tally, "2001:db8:2::1", 5).is_some());
    }

    #[test]
    fn exceeding_counts_the_permit_itself() {
        let tally = Arc::default();
        let first = admit(&tally, "198.51.100.7", 9).unwrap();
        assert!(!first.exceeds(1));
        let second = admit(&tally, "198.51.100.7", 9).unwrap();
        assert!(second.exceeds(1));
        drop(first);
        assert!(!second.exceeds(1));
    }

    #[test]
    fn memory_is_bounded_and_nothing_is_kept_afterwards() {
        let tally = Arc::<Tally>::default();
        let address = |i: usize| IpAddr::from(u32::try_from(i).unwrap().to_be_bytes());
        let permits: Vec<_> = (0..MAX_NETWORKS + 50)
            .filter_map(|i| tally.admit(address(i), 5))
            .collect();
        assert_eq!(permits.len(), MAX_NETWORKS);
        // Las que ya se cuentan siguen pudiendo abrir más.
        assert!(tally.admit(address(0), 5).is_some());
        drop(permits);
        assert!(tally.lock().is_empty());
    }

    #[test]
    fn addresses_are_not_printed() {
        let tally = Arc::default();
        let permit = admit(&tally, "198.51.100.7", 1).unwrap();
        assert_eq!(format!("{permit:?}"), "Permit(..)");
        assert_eq!(
            format!("{tally:?}").matches("Network(..): 1").count(),
            1,
            "{tally:?}"
        );
    }
}
