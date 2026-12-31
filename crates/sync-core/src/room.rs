//! Estado de una sala en el servidor y sus reglas.

use protocol::{
    Action, Control, MAX_MEMBERS, Media, Member, MemberId, Name, PlayerStatus, RoomState,
    ServerTime, SharedMedia, Snapshot, Status, Token,
};

/// Posición máxima aceptada, en segundos (una semana).
const MAX_POSITION: f64 = 7.0 * 24.0 * 3600.0;

/// Antigüedad máxima que un cliente puede atribuir a su acción, en segundos.
const MAX_ACTION_AGE: f64 = 1.0;

/// Tiempo que se guarda el sitio a quien pierde la conexión, en segundos. Si es el
/// anfitrión, también conserva el puesto.
const SEAT_GRACE: f64 = 60.0;

/// La sala no acepta lo que se le pide. Nunca cambia nada cuando devuelve un error.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum RoomError {
    /// No cabe nadie más.
    #[error("the room is full")]
    Full,
    /// El miembro no tiene permiso.
    #[error("the member is not allowed to do this")]
    Denied,
    /// La posición es negativa o absurda. Un cliente correcto nunca la envía.
    #[error("position {0} is out of range")]
    Position(f64),
}

/// Una conexión concreta de un miembro.
///
/// Si alguien vuelve antes de que se detecte su corte, `epoch` evita que el cierre tardío
/// de la conexión vieja desconecte a la nueva.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Connection {
    /// Miembro.
    pub id: MemberId,
    epoch: u32,
}

#[derive(Debug, Clone)]
struct Seat {
    member: Member,
    token: Token,
    epoch: u32,
    disconnected_at: Option<ServerTime>,
    /// Su carga detiene a la sala. Quien llega con el vídeo en marcha no la detiene hasta
    /// que lo ha alcanzado.
    holds: bool,
}

impl Seat {
    fn is_holding(&self) -> bool {
        self.holds && self.member.connected && self.member.player == PlayerStatus::Loading
    }
}

/// Sala: ordena lo que hace cada uno y guarda el resultado.
#[derive(Debug, Clone)]
pub struct Room {
    playback: RoomState,
    wants_to_play: bool,
    last_action_by: Option<MemberId>,
    media: Option<SharedMedia>,
    host: MemberId,
    control: Control,
    wait: bool,
    /// Por orden de llegada. Solo queda vacío cuando la sala ya no sirve.
    seats: Vec<Seat>,
    next_member: u32,
    next_media: u64,
}

impl Room {
    /// Crea una sala vacía. El primero en entrar será el anfitrión.
    #[must_use]
    pub fn new(now: ServerTime) -> Self {
        Self {
            playback: RoomState {
                seq: 0,
                playing: false,
                position: 0.0,
                at: now,
            },
            wants_to_play: false,
            last_action_by: None,
            media: None,
            host: MemberId(1),
            control: Control::Everyone,
            wait: true,
            seats: Vec::new(),
            next_member: 1,
            next_media: 1,
        }
    }

    /// Lo que se envía a los miembros.
    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            playback: self.playback,
            wants_to_play: self.wants_to_play,
            last_action_by: self.last_action_by,
            media: self.media.clone(),
            host: self.host,
            control: self.control,
            wait: self.wait,
            members: self.seats.iter().map(|seat| seat.member.clone()).collect(),
        }
    }

    /// Indica si ya no queda nadie, ni siquiera con el sitio guardado.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.seats.is_empty()
    }

    /// Indica si `connection` sigue siendo la conexión vigente de su miembro.
    #[must_use]
    pub fn is_current(&self, connection: Connection) -> bool {
        self.seats
            .iter()
            .any(|seat| seat.member.id == connection.id && seat.epoch == connection.epoch)
    }

    /// Nombre de un miembro, si sigue en la sala.
    #[must_use]
    pub fn name(&self, id: MemberId) -> Option<Name> {
        let seat = self.seats.iter().find(|seat| seat.member.id == id)?;
        Some(seat.member.name.clone())
    }

    /// Añade a un miembro.
    ///
    /// # Errors
    ///
    /// [`RoomError::Full`] si no cabe.
    pub fn join(
        &mut self,
        name: Name,
        peer: Option<[u8; 32]>,
        token: Token,
    ) -> Result<Connection, RoomError> {
        if self.seats.len() >= MAX_MEMBERS {
            return Err(RoomError::Full);
        }
        let id = MemberId(self.next_member);
        self.next_member += 1;
        if self.seats.is_empty() {
            self.host = id;
        }
        let player = if self.media.is_some() {
            PlayerStatus::Loading
        } else {
            PlayerStatus::Missing
        };
        self.seats.push(Seat {
            member: Member {
                id,
                name,
                connected: true,
                ready: false,
                player,
                drift_ms: None,
                check: None,
                slow_source: false,
                peer,
            },
            token,
            epoch: 0,
            disconnected_at: None,
            holds: !self.wants_to_play,
        });
        Ok(Connection { id, epoch: 0 })
    }

    /// Devuelve su sitio a quien vuelve tras un corte, si aún lo conserva.
    pub fn resume(&mut self, token: Token, now: ServerTime) -> Option<Connection> {
        let seat = self.seats.iter_mut().find(|seat| seat.token == token)?;
        seat.epoch += 1;
        seat.disconnected_at = None;
        seat.member.connected = true;
        let connection = Connection {
            id: seat.member.id,
            epoch: seat.epoch,
        };
        self.update_hold(now);
        Some(connection)
    }

    /// Anota un corte. El sitio se conserva un tiempo. Devuelve `false` si no cambia nada.
    pub fn disconnect(&mut self, connection: Connection, now: ServerTime) -> bool {
        let Some(seat) = self.seat(connection.id) else {
            return false;
        };
        if seat.epoch != connection.epoch {
            return false;
        }
        seat.member.connected = false;
        seat.member.drift_ms = None;
        seat.disconnected_at = Some(now);
        self.update_hold(now);
        true
    }

    /// Saca a quien se va a propósito.
    pub fn leave(&mut self, id: MemberId, now: ServerTime) {
        self.seats.retain(|seat| seat.member.id != id);
        self.replace_missing_host();
        self.withdraw_lost_source();
        self.update_hold(now);
    }

    /// Libera los sitios guardados demasiado tiempo. Devuelve `true` si ha cambiado algo.
    pub fn expire(&mut self, now: ServerTime) -> bool {
        let before = self.seats.len();
        self.seats.retain(|seat| {
            seat.disconnected_at
                .is_none_or(|at| now.0 - at.0 < SEAT_GRACE)
        });
        self.replace_missing_host();
        self.withdraw_lost_source();
        self.seats.len() != before
    }

    /// Quien ya no está en la sala no puede seguir enviando su archivo.
    fn withdraw_lost_source(&mut self) {
        if let Some(SharedMedia {
            owner,
            media: Media::File(file),
            ..
        }) = &mut self.media
            && self.seats.iter().all(|seat| seat.member.id != *owner)
        {
            file.withdraw_source();
        }
    }

    /// Aplica una pausa, reanudación o salto. Si hay varias a la vez, gana la última.
    ///
    /// Devuelve `false` si se refiere a un vídeo que ya no está puesto.
    ///
    /// # Errors
    ///
    /// [`RoomError::Denied`] sin permiso y [`RoomError::Position`] si la posición es absurda.
    pub fn act(
        &mut self,
        by: MemberId,
        action: &Action,
        now: ServerTime,
    ) -> Result<bool, RoomError> {
        if !(0.0..=MAX_POSITION).contains(&action.position) {
            return Err(RoomError::Position(action.position));
        }
        self.require_control(by)?;
        if self
            .media
            .as_ref()
            .is_none_or(|media| media.id != action.media)
        {
            return Ok(false);
        }
        self.wants_to_play = action.playing;
        self.last_action_by = Some(by);
        self.playback = RoomState {
            seq: self.playback.seq + 1,
            playing: action.playing && !self.is_held(),
            position: action.position,
            // El instante lo declara el cliente: se acota para que no pueda mover la sala
            // más de lo que justifica la latencia.
            at: ServerTime(action.at.0.clamp(now.0 - MAX_ACTION_AGE, now.0)),
        };
        Ok(true)
    }

    /// Pone un vídeo, en pausa y desde el principio.
    ///
    /// # Errors
    ///
    /// [`RoomError::Denied`] sin permiso.
    pub fn set_media(
        &mut self,
        by: MemberId,
        media: Media,
        now: ServerTime,
    ) -> Result<(), RoomError> {
        self.require_control(by)?;
        self.media = Some(SharedMedia {
            id: self.next_media,
            owner: by,
            media,
        });
        self.next_media += 1;
        self.wants_to_play = false;
        self.last_action_by = None;
        self.playback = RoomState {
            seq: self.playback.seq + 1,
            playing: false,
            position: 0.0,
            at: now,
        };
        for seat in &mut self.seats {
            seat.holds = true;
            seat.member.ready = false;
            seat.member.player = PlayerStatus::Loading;
            seat.member.drift_ms = None;
            seat.member.check = None;
            seat.member.slow_source = false;
        }
        Ok(())
    }

    /// Completa el hash del archivo. Solo puede hacerlo, y una vez, quien lo puso.
    ///
    /// # Errors
    ///
    /// [`RoomError::Denied`] en cualquier otro caso.
    pub fn set_hash(&mut self, by: MemberId, media: u64, hash: [u8; 32]) -> Result<(), RoomError> {
        match &mut self.media {
            Some(SharedMedia {
                id,
                owner,
                media: Media::File(file),
            }) if *id == media && *owner == by && file.hash().is_none() => {
                file.set_hash(hash);
                Ok(())
            }
            _ => Err(RoomError::Denied),
        }
    }

    /// Publica la dirección desde la que se puede recibir el archivo, o la quita.
    ///
    /// # Errors
    ///
    /// [`RoomError::Denied`] si el vídeo ya no es ese, no lo ha puesto `by` o la dirección no
    /// es admisible.
    pub fn set_source(
        &mut self,
        by: MemberId,
        media: u64,
        source: Option<String>,
    ) -> Result<(), RoomError> {
        match &mut self.media {
            Some(SharedMedia {
                id,
                owner,
                media: Media::File(file),
            }) if *id == media && *owner == by => {
                file.set_source(source).map_err(|_| RoomError::Denied)
            }
            _ => Err(RoomError::Denied),
        }
    }

    /// Cambia quién controla la sala.
    ///
    /// # Errors
    ///
    /// [`RoomError::Denied`] si no lo pide el anfitrión.
    pub fn set_control(&mut self, by: MemberId, control: Control) -> Result<(), RoomError> {
        self.require_host(by)?;
        self.control = control;
        Ok(())
    }

    /// Cambia si se espera a quien está cargando.
    ///
    /// # Errors
    ///
    /// [`RoomError::Denied`] si no lo pide el anfitrión.
    pub fn set_wait(&mut self, by: MemberId, wait: bool, now: ServerTime) -> Result<(), RoomError> {
        self.require_host(by)?;
        self.wait = wait;
        self.update_hold(now);
        Ok(())
    }

    /// Marca a un miembro como listo, o deja de hacerlo.
    pub fn set_ready(&mut self, id: MemberId, ready: bool) {
        if let Some(seat) = self.seat(id) {
            seat.member.ready = ready;
        }
    }

    /// Anota el estado del reproductor de un miembro. Ignora el de un vídeo anterior.
    pub fn set_status(&mut self, id: MemberId, status: &Status, now: ServerTime) {
        if self
            .media
            .as_ref()
            .is_none_or(|media| media.id != status.media)
        {
            return;
        }
        if let Some(seat) = self.seat(id) {
            seat.member.player = status.player;
            seat.member.drift_ms = status.drift_ms;
            seat.member.check = status.check;
            seat.member.slow_source = status.slow_source;
            seat.holds |= status.player == PlayerStatus::Loaded;
            self.update_hold(now);
        }
    }

    fn seat(&mut self, id: MemberId) -> Option<&mut Seat> {
        self.seats.iter_mut().find(|seat| seat.member.id == id)
    }

    fn require_host(&self, id: MemberId) -> Result<(), RoomError> {
        if id == self.host {
            Ok(())
        } else {
            Err(RoomError::Denied)
        }
    }

    fn require_control(&self, id: MemberId) -> Result<(), RoomError> {
        match self.control {
            Control::Everyone => Ok(()),
            Control::Host => self.require_host(id),
        }
    }

    /// Si el anfitrión ya no está, pasa el puesto al conectado más antiguo.
    fn replace_missing_host(&mut self) {
        if self.seats.iter().any(|seat| seat.member.id == self.host) {
            return;
        }
        let connected = self.seats.iter().find(|seat| seat.member.connected);
        if let Some(seat) = connected.or(self.seats.first()) {
            self.host = seat.member.id;
        }
    }

    fn is_held(&self) -> bool {
        self.wait && self.seats.iter().any(Seat::is_holding)
    }

    /// Detiene o reanuda la sala si ha cambiado a quién hay que esperar.
    fn update_hold(&mut self, now: ServerTime) {
        let playing = self.wants_to_play && !self.is_held();
        if playing != self.playback.playing {
            self.playback = RoomState {
                seq: self.playback.seq + 1,
                playing,
                position: self.playback.position_at(now),
                at: now,
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: fn(f64) -> ServerTime = ServerTime;

    fn url() -> Media {
        Media::Url {
            url: "https://example.com/v.mp4".parse().unwrap(),
        }
    }

    fn enter(room: &mut Room, n: u64) -> Connection {
        let name = format!("persona {n}").parse().unwrap();
        room.join(name, None, Token([n, n])).unwrap()
    }

    /// Sala con dos personas y un vídeo cargado en ambas.
    fn watching() -> (Room, Connection, Connection) {
        let mut room = Room::new(T(0.0));
        let host = enter(&mut room, 1);
        let guest = enter(&mut room, 2);
        room.set_media(host.id, url(), T(0.0)).unwrap();
        report(&mut room, host, PlayerStatus::Loaded, 0.0);
        report(&mut room, guest, PlayerStatus::Loaded, 0.0);
        (room, host, guest)
    }

    fn report(room: &mut Room, who: Connection, player: PlayerStatus, now: f64) {
        let status = Status {
            media: room.media.as_ref().map_or(0, |media| media.id),
            player,
            drift_ms: None,
            check: None,
            slow_source: false,
        };
        room.set_status(who.id, &status, T(now));
    }

    fn action(playing: bool, position: f64, at: f64) -> Action {
        Action {
            id: 1,
            media: 1,
            playing,
            position,
            at: T(at),
        }
    }

    #[test]
    fn declared_time_is_bounded() {
        let (mut room, host, _) = watching();
        for (declared, expected) in [(99.8, 99.8), (3.0, 99.0), (9e9, 100.0)] {
            room.act(host.id, &action(true, 5.0, declared), T(100.0))
                .unwrap();
            assert_eq!(room.playback.at, T(expected));
        }
    }

    #[test]
    fn impossible_positions_leave_the_room_untouched() {
        let (mut room, host, _) = watching();
        let before = room.snapshot();
        for position in [-0.1, 1e12, f64::NAN, f64::INFINITY] {
            let result = room.act(host.id, &action(true, position, 1.0), T(1.0));
            assert!(matches!(result, Err(RoomError::Position(_))));
        }
        assert_eq!(room.snapshot(), before);
    }

    #[test]
    fn only_the_host_controls_when_so_configured() {
        let (mut room, host, guest) = watching();
        assert_eq!(
            room.set_control(guest.id, Control::Host),
            Err(RoomError::Denied)
        );
        room.set_control(host.id, Control::Host).unwrap();

        let before = room.snapshot();
        let play = action(true, 0.0, 1.0);
        assert_eq!(room.act(guest.id, &play, T(1.0)), Err(RoomError::Denied));
        assert_eq!(
            room.set_media(guest.id, url(), T(1.0)),
            Err(RoomError::Denied)
        );
        assert_eq!(
            room.set_wait(guest.id, false, T(1.0)),
            Err(RoomError::Denied)
        );
        assert_eq!(
            room.set_control(guest.id, Control::Everyone),
            Err(RoomError::Denied)
        );
        assert_eq!(room.snapshot(), before);

        assert_eq!(room.act(host.id, &play, T(1.0)), Ok(true));
    }

    #[test]
    fn actions_on_a_previous_video_are_ignored() {
        let (mut room, host, guest) = watching();
        room.set_media(host.id, url(), T(1.0)).unwrap();
        let before = room.snapshot();
        assert_eq!(
            room.act(guest.id, &action(true, 500.0, 1.0), T(1.0)),
            Ok(false)
        );
        assert_eq!(room.snapshot(), before);
    }

    #[test]
    fn the_room_waits_for_whoever_is_loading() {
        let (mut room, host, guest) = watching();
        room.act(host.id, &action(true, 0.0, 10.0), T(10.0))
            .unwrap();
        report(&mut room, guest, PlayerStatus::Loading, 15.0);
        assert!(room.wants_to_play);
        assert!(!room.playback.playing);
        assert_eq!(room.playback.position, 5.0);

        // Nadie avanza hasta que termina, y se sigue desde el mismo punto.
        report(&mut room, guest, PlayerStatus::Loaded, 25.0);
        assert!(room.playback.playing);
        assert_eq!(room.playback.position_at(T(26.0)), 6.0);
    }

    #[test]
    fn the_host_can_choose_not_to_wait() {
        let (mut room, host, guest) = watching();
        room.act(host.id, &action(true, 0.0, 10.0), T(10.0))
            .unwrap();
        report(&mut room, guest, PlayerStatus::Loading, 15.0);
        room.set_wait(host.id, false, T(20.0)).unwrap();
        assert!(room.playback.playing);
    }

    #[test]
    fn a_disconnected_or_failed_member_does_not_hold_the_room() {
        for lost in [true, false] {
            let (mut room, host, guest) = watching();
            room.act(host.id, &action(true, 0.0, 10.0), T(10.0))
                .unwrap();
            report(&mut room, guest, PlayerStatus::Loading, 15.0);
            if lost {
                assert!(room.disconnect(guest, T(16.0)));
            } else {
                report(&mut room, guest, PlayerStatus::Failed, 16.0);
            }
            assert!(room.playback.playing);
        }
    }

    #[test]
    fn a_latecomer_does_not_stop_the_video() {
        let (mut room, host, _) = watching();
        room.act(host.id, &action(true, 0.0, 10.0), T(10.0))
            .unwrap();
        let late = enter(&mut room, 3);
        report(&mut room, late, PlayerStatus::Loading, 11.0);
        assert!(room.playback.playing);
        // Una vez dentro cuenta como los demás.
        report(&mut room, late, PlayerStatus::Loaded, 12.0);
        report(&mut room, late, PlayerStatus::Loading, 13.0);
        assert!(!room.playback.playing);
    }

    #[test]
    fn the_host_keeps_the_seat_for_a_minute() {
        let (mut room, host, guest) = watching();
        room.disconnect(host, T(100.0));
        assert!(!room.expire(T(159.0)));
        assert_eq!(room.host, host.id);
        let back = room.resume(Token([1, 1]), T(159.0)).unwrap();
        assert_eq!(back.id, host.id);

        room.disconnect(back, T(200.0));
        assert!(room.expire(T(261.0)));
        assert_eq!(room.host, guest.id);
        assert_eq!(room.resume(Token([1, 1]), T(262.0)), None);
    }

    #[test]
    fn leaving_hands_the_room_to_the_oldest_connected_member() {
        let (mut room, host, guest) = watching();
        let third = enter(&mut room, 3);
        room.disconnect(guest, T(1.0));
        room.leave(host.id, T(2.0));
        assert_eq!(room.host, third.id);
        room.leave(third.id, T(3.0));
        assert_eq!(room.host, guest.id);
        room.expire(T(100.0));
        assert!(room.is_empty());
    }

    #[test]
    fn the_late_close_of_an_old_connection_is_ignored() {
        let (mut room, _, guest) = watching();
        room.resume(Token([2, 2]), T(5.0)).unwrap();
        assert!(!room.disconnect(guest, T(6.0)));
        assert!(room.snapshot().members[1].connected);
    }

    #[test]
    fn the_room_has_a_size_limit() {
        let mut room = Room::new(T(0.0));
        for n in 0..MAX_MEMBERS as u64 {
            enter(&mut room, n);
        }
        let extra = room.join("otra".parse().unwrap(), None, Token([99, 99]));
        assert_eq!(extra, Err(RoomError::Full));
    }

    #[test]
    fn only_the_owner_offers_to_send_the_file() {
        let (mut room, host, guest) = watching();
        let file = protocol::FileInfo::new("v.mkv".to_owned(), 10, None, None).unwrap();
        room.set_media(guest.id, Media::File(file), T(1.0)).unwrap();
        let source = || Some("dirección".to_owned());
        assert_eq!(
            room.set_source(host.id, 2, source()),
            Err(RoomError::Denied)
        );
        assert_eq!(
            room.set_source(guest.id, 1, source()),
            Err(RoomError::Denied)
        );
        let long = Some("x".repeat(10_000));
        assert_eq!(room.set_source(guest.id, 2, long), Err(RoomError::Denied));
        let offered = |room: &Room| {
            let media = room.snapshot().media;
            media.is_some_and(|media| media.file().is_some_and(|file| file.source().is_some()))
        };
        assert_eq!(room.set_source(guest.id, 2, source()), Ok(()));
        assert!(offered(&room));
        assert_eq!(room.set_source(guest.id, 2, None), Ok(()));
        assert!(!offered(&room));

        assert_eq!(room.set_source(guest.id, 2, source()), Ok(()));
        room.leave(guest.id, T(2.0));
        assert!(!offered(&room));
    }

    #[test]
    fn only_the_owner_completes_the_hash_and_only_once() {
        let (mut room, host, guest) = watching();
        let file = protocol::FileInfo::new("v.mkv".to_owned(), 10, None, None).unwrap();
        room.set_media(guest.id, Media::File(file), T(1.0)).unwrap();
        assert_eq!(room.set_hash(host.id, 2, [1; 32]), Err(RoomError::Denied));
        assert_eq!(room.set_hash(guest.id, 1, [1; 32]), Err(RoomError::Denied));
        assert_eq!(room.set_hash(guest.id, 2, [1; 32]), Ok(()));
        assert_eq!(room.set_hash(guest.id, 2, [2; 32]), Err(RoomError::Denied));
    }
}
