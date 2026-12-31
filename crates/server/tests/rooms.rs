//! El servidor completo visto desde fuera, con conexiones reales.

#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use std::net::SocketAddr;
use std::time::Duration;

use futures_util::future::join_all;
use futures_util::{SinkExt, StreamExt};
use protocol::{
    Action, ClientMessage, Control, Hello, MAX_MEMBERS, Media, MemberId, NetworkLimit,
    PROTOCOL_VERSION, PlayerStatus, Refusal, RoomCode, ServerMessage, ServerTime, Snapshot, Status,
    Token,
};
use server::{CONNECTIONS_PER_NETWORK, Config, ROOMS_PER_NETWORK, SPARE_CONNECTIONS_PER_NETWORK};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::{self, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

const WAIT: Duration = Duration::from_secs(5);

/// Cabecera que usa el proxy en las pruebas que tienen uno.
const IP_HEADER: &str = "cf-connecting-ip";

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct Client {
    socket: Socket,
    code: RoomCode,
    id: MemberId,
    token: Token,
    room: Snapshot,
    ack: u64,
}

async fn start() -> SocketAddr {
    start_with(Config {
        download: Some("https://example.com/?a=1&b=\"2\"".parse().unwrap()),
        ip_header: None,
    })
    .await
}

/// Servidor detrás de un proxy que dice la IP de cada cliente.
async fn start_behind_proxy() -> SocketAddr {
    start_with(Config {
        ip_header: Some(IP_HEADER.parse().unwrap()),
        ..Config::default()
    })
    .await
}

async fn start_with(config: Config) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(server::serve(listener, config));
    address
}

fn hello(name: &str, room: Option<RoomCode>) -> Hello {
    Hello {
        version: PROTOCOL_VERSION,
        name: name.parse().unwrap(),
        room,
        resume: None,
        peer: None,
    }
}

async fn open(server: SocketAddr) -> Socket {
    connect_async(format!("ws://{server}/ws")).await.unwrap().0
}

/// Conecta con una IP en la cabecera del proxy.
async fn open_from(server: SocketAddr, ip: &str) -> Result<Socket, tungstenite::Error> {
    let mut request = format!("ws://{server}/ws").into_client_request().unwrap();
    request.headers_mut().insert(IP_HEADER, ip.parse().unwrap());
    Ok(connect_async(request).await?.0)
}

fn text(message: &ClientMessage) -> Message {
    Message::Text(serde_json::to_string(message).unwrap().into())
}

/// Siguiente mensaje, o `None` si el servidor ha cortado.
async fn next(socket: &mut Socket) -> Option<ServerMessage> {
    match timeout(WAIT, socket.next()).await.unwrap() {
        Some(Ok(Message::Text(text))) => Some(serde_json::from_str(&text).unwrap()),
        _ => None,
    }
}

async fn enter(server: SocketAddr, hello: Hello) -> Result<Client, Refusal> {
    let entered = greet(open(server).await, hello).await;
    entered.map_err(|(reason, _)| reason)
}

/// Entra desde una IP. Si no puede, devuelve el límite que ha alcanzado su red.
async fn enter_from(
    server: SocketAddr,
    ip: &str,
    hello: Hello,
) -> Result<Client, Option<NetworkLimit>> {
    let entered = greet(open_from(server, ip).await.unwrap(), hello).await;
    entered.map_err(|(_, limit)| limit)
}

async fn greet(
    mut socket: Socket,
    hello: Hello,
) -> Result<Client, (Refusal, Option<NetworkLimit>)> {
    socket
        .send(text(&ClientMessage::Hello(hello)))
        .await
        .unwrap();
    match next(&mut socket).await.unwrap() {
        ServerMessage::Welcome {
            code,
            you,
            token,
            room,
        } => Ok(Client {
            socket,
            code,
            id: you,
            token,
            room,
            ack: 0,
        }),
        ServerMessage::Refused { reason, limit } => Err((reason, limit)),
        other => panic!("{other:?}"),
    }
}

impl Client {
    async fn send(&mut self, message: ClientMessage) {
        self.socket.send(text(&message)).await.unwrap();
    }

    /// Lee estados hasta que uno cumple la condición.
    async fn until(&mut self, condition: impl Fn(&Self) -> bool) {
        while !condition(self) {
            if let ServerMessage::Room { room, ack } = next(&mut self.socket).await.unwrap() {
                self.room = room;
                self.ack = ack;
            }
        }
    }

    async fn act(&mut self, id: u64, playing: bool, position: f64) {
        let media = self.room.media.as_ref().map_or(0, |media| media.id);
        let at = ServerTime(0.0);
        self.send(ClientMessage::Action(Action {
            id,
            media,
            playing,
            position,
            at,
        }))
        .await;
    }

    async fn loaded(&mut self) {
        let media = self.room.media.as_ref().unwrap().id;
        self.send(ClientMessage::Status(Status {
            media,
            player: PlayerStatus::Loaded,
            drift_ms: None,
            check: None,
            slow_source: false,
        }))
        .await;
    }
}

fn video() -> Media {
    let url = "https://example.com/v.mp4".parse().unwrap();
    Media::Url { url }
}

/// Sala con dos personas y un vídeo cargado.
async fn watching(server: SocketAddr) -> (Client, Client) {
    let mut host = enter(server, hello("Ana", None)).await.unwrap();
    let code = Some(host.code.clone());
    let mut guest = enter(server, hello("Luis", code)).await.unwrap();
    host.send(ClientMessage::SetMedia { media: video() }).await;
    for client in [&mut host, &mut guest] {
        client.until(|c| c.room.media.is_some()).await;
        client.loaded().await;
    }
    let ready = |c: &Client| {
        c.room
            .members
            .iter()
            .all(|m| m.player == PlayerStatus::Loaded)
    };
    host.until(ready).await;
    guest.until(ready).await;
    (host, guest)
}

#[tokio::test]
async fn what_one_does_reaches_the_other() {
    let server = start().await;
    let (mut host, mut guest) = watching(server).await;
    assert_eq!(guest.room.host, host.id);
    guest.act(1, true, 12.5).await;
    host.until(|c| c.room.playback.playing).await;
    assert_eq!(host.room.playback.position, 12.5);
    assert_eq!(host.room.last_action_by, Some(guest.id));
    guest.until(|c| c.ack == 1).await;
}

#[tokio::test]
async fn permissions_are_enforced_by_the_server() {
    let server = start().await;
    let (mut host, mut guest) = watching(server).await;
    let control = Control::Host;
    host.send(ClientMessage::SetControl { control }).await;
    guest.until(|c| c.room.control == Control::Host).await;

    let before = guest.room.playback;
    guest.act(1, true, 99.0).await;
    // La acción se confirma, pero la sala no cambia.
    guest.until(|c| c.ack == 1).await;
    assert_eq!(guest.room.playback, before);

    let control = Control::Everyone;
    guest.send(ClientMessage::SetControl { control }).await;
    guest.send(ClientMessage::SetWait { wait: false }).await;
    guest.send(ClientMessage::SetMedia { media: video() }).await;
    guest.send(ClientMessage::SetReady { ready: true }).await;
    guest.until(|c| c.room.members[1].ready).await;
    assert_eq!(guest.room.control, Control::Host);
    assert!(guest.room.wait);
    assert_eq!(guest.room.media, host.room.media);
}

#[tokio::test]
async fn whoever_cannot_enter_is_told_why() {
    let server = start().await;
    let unknown = hello("Ana", Some(RoomCode::from_random(1)));
    assert_eq!(enter(server, unknown).await.err(), Some(Refusal::NotFound));
    let mut old = hello("Ana", None);
    old.version = PROTOCOL_VERSION + 1;
    assert_eq!(enter(server, old).await.err(), Some(Refusal::Version));

    let host = enter(server, hello("Ana", None)).await.unwrap();
    let mut guests = Vec::new();
    for _ in 1..MAX_MEMBERS {
        let code = Some(host.code.clone());
        guests.push(enter(server, hello("Luis", code)).await.unwrap());
    }
    let extra = hello("Eva", Some(host.code.clone()));
    assert_eq!(enter(server, extra).await.err(), Some(Refusal::Full));
}

#[tokio::test]
async fn a_dropped_host_recovers_the_seat_with_the_token() {
    let server = start().await;
    let (host, mut guest) = watching(server).await;
    let (code, token, id) = (host.code.clone(), host.token, host.id);
    drop(host);
    guest.until(|c| !c.room.members[0].connected).await;
    assert_eq!(guest.room.host, id);

    let mut back = hello("Ana", Some(code.clone()));
    back.resume = Some(token);
    let back = enter(server, back).await.unwrap();
    assert_eq!((back.id, back.room.host), (id, id));
    guest.until(|c| c.room.members[0].connected).await;

    // Un secreto inventado no quita el sitio a nadie: entra como alguien nuevo.
    let mut impostor = hello("Ana", Some(code));
    impostor.resume = Some(Token([1, 2]));
    let impostor = enter(server, impostor).await.unwrap();
    assert_ne!(impostor.id, id);
}

#[tokio::test]
async fn leaving_hands_over_the_room() {
    let server = start().await;
    let (mut host, mut guest) = watching(server).await;
    host.send(ClientMessage::Leave).await;
    guest.until(|c| c.room.members.len() == 1).await;
    assert_eq!(guest.room.host, guest.id);
}

#[tokio::test]
async fn an_empty_room_disappears() {
    let server = start().await;
    let mut host = enter(server, hello("Ana", None)).await.unwrap();
    host.send(ClientMessage::Leave).await;
    assert!(next(&mut host.socket).await.is_none());
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let late = hello("Luis", Some(host.code));
    assert_eq!(enter(server, late).await.err(), Some(Refusal::NotFound));
}

#[tokio::test]
async fn chat_reaches_everyone_but_floods_are_cut() {
    let server = start().await;
    let (mut host, mut guest) = watching(server).await;
    let chat = || ClientMessage::Chat {
        text: "hola".parse().unwrap(),
    };
    for _ in 0..30 {
        guest.send(chat()).await;
    }
    let mut received = 0;
    // El chat no guarda orden con lo demás: se cuenta hasta que deja de llegar.
    let quiet = Duration::from_millis(500);
    while let Ok(message) = tokio::time::timeout(quiet, next(&mut host.socket)).await {
        if let ServerMessage::Chat { from, name, .. } = message.unwrap() {
            assert_eq!((from, name.as_ref()), (guest.id, "Luis"));
            received += 1;
        }
    }
    assert!((1..=7).contains(&received), "{received} mensajes");
}

#[tokio::test]
async fn abusive_clients_are_disconnected() {
    let server = start().await;
    let ping = ClientMessage::Ping { client_time: 0.0 };
    let huge = Message::Text("x".repeat(protocol::MAX_CLIENT_MESSAGE_BYTES + 1).into());
    let file_url = r#"{"type":"set_media","media":{"kind":"url","url":"file:///C:/v.mkv"}}"#;
    let cases = [
        ("demasiado frecuente", vec![text(&ping); 200]),
        ("demasiado grande", vec![huge]),
        ("no es JSON", vec![Message::Text("{".into())]),
        ("binario", vec![Message::Binary(vec![0; 4].into())]),
        ("dirección local", vec![Message::Text(file_url.into())]),
    ];
    for (name, messages) in cases {
        let mut client = enter(server, hello("Ana", None)).await.unwrap();
        for message in messages {
            // El servidor puede cortar antes de que se terminen de enviar.
            let _ = client.socket.send(message).await;
        }
        let closed = async { while next(&mut client.socket).await.is_some() {} };
        assert!(timeout(WAIT, closed).await.is_ok(), "{name}");
    }
}

/// Llena todas las conexiones que admite una red, en salas completas.
async fn crowd(server: SocketAddr, ip: &str) -> Vec<Client> {
    let mut people = Vec::new();
    for _ in 0..CONNECTIONS_PER_NETWORK / MAX_MEMBERS {
        let host = enter_from(server, ip, hello("Ana", None)).await.unwrap();
        let guest = || enter_from(server, ip, hello("Luis", Some(host.code.clone())));
        let guests = join_all((1..MAX_MEMBERS).map(|_| guest())).await;
        people.extend(guests.into_iter().map(Result::unwrap));
        people.push(host);
    }
    people
}

/// Repite un intento hasta que el servidor se entera de que hay sitio.
async fn eventually(
    server: SocketAddr,
    ip: &str,
    hello: Hello,
) -> Result<Client, Option<NetworkLimit>> {
    let mut result = enter_from(server, ip, hello.clone()).await;
    for _ in 0..30 {
        if result.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
        result = enter_from(server, ip, hello.clone()).await;
    }
    result
}

#[tokio::test]
async fn many_people_can_share_an_address_and_reconnect_together() {
    let server = start_behind_proxy().await;
    let ip = "198.51.100.7";
    let people = crowd(server, ip).await;

    // Se corta su internet: vuelven todos antes de que el servidor note que se habían ido.
    let back = join_all(people.iter().map(|person| {
        let mut hello = hello("Ana", Some(person.code.clone()));
        hello.resume = Some(person.token);
        enter_from(server, ip, hello)
    }))
    .await;
    assert_eq!(back.len(), CONNECTIONS_PER_NETWORK);
    for (before, after) in people.iter().zip(back) {
        assert_eq!(after.unwrap().id, before.id);
    }
}

#[tokio::test]
async fn whoever_opens_too_many_connections_is_cut_and_nobody_else() {
    let server = start_behind_proxy().await;
    let (abuser, neighbour) = ("198.51.100.7", "198.51.100.8");
    let mut people = crowd(server, abuser).await;
    let code = Some(people[0].code.clone());
    let limited = Some(Some(NetworkLimit::Connections));
    let create = enter_from(server, abuser, hello("Eva", None)).await;
    assert_eq!(create.err(), limited);
    let join = enter_from(server, abuser, hello("Eva", code)).await;
    assert_eq!(join.err(), limited);
    let other = enter_from(server, neighbour, hello("Eva", None)).await;
    assert!(other.is_ok());

    // En cuanto se va alguien hay sitio.
    drop(people.pop());
    let late = eventually(server, abuser, hello("Eva", None)).await;
    assert!(late.is_ok());
}

#[tokio::test]
async fn silent_connections_are_also_limited() {
    let server = start_behind_proxy().await;
    let (abuser, neighbour) = ("198.51.100.7", "198.51.100.8");
    let most = CONNECTIONS_PER_NETWORK + SPARE_CONNECTIONS_PER_NETWORK;
    let open = join_all((0..most).map(|_| open_from(server, abuser))).await;
    assert!(open.iter().all(Result::is_ok));
    match open_from(server, abuser).await {
        Err(tungstenite::Error::Http(response)) => assert_eq!(response.status(), 429),
        other => panic!("{other:?}"),
    }
    let other = enter_from(server, neighbour, hello("Eva", None)).await;
    assert!(other.is_ok());
}

#[tokio::test]
async fn whoever_opens_too_many_rooms_is_cut_and_nobody_else() {
    let server = start_behind_proxy().await;
    let (abuser, neighbour) = ("2001:db8:1:100::1", "2001:db8:1:200::1");
    let mut hosts = Vec::new();
    for i in 0..ROOMS_PER_NETWORK {
        // Cambiar de dirección dentro de casa no sirve de nada.
        let ip = format!("2001:db8:1:1{i:02x}::{i:x}");
        hosts.push(enter_from(server, &ip, hello("Ana", None)).await.unwrap());
    }
    let extra = enter_from(server, abuser, hello("Ana", None)).await;
    assert_eq!(extra.err(), Some(Some(NetworkLimit::Rooms)));
    let code = Some(hosts[0].code.clone());
    let guest = enter_from(server, abuser, hello("Luis", code)).await;
    assert!(guest.is_ok(), "puede entrar en las que hay");
    let other = enter_from(server, neighbour, hello("Eva", None)).await;
    assert!(other.is_ok());

    // Una sala sigue contando aunque quien la creó se desconecte, hasta que se cierra.
    let mut host = hosts.pop().unwrap();
    drop(hosts.pop());
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let extra = enter_from(server, abuser, hello("Ana", None)).await;
    assert_eq!(extra.err(), Some(Some(NetworkLimit::Rooms)));
    host.send(ClientMessage::Leave).await;
    let late = eventually(server, abuser, hello("Ana", None)).await;
    assert!(late.is_ok());
}

#[tokio::test]
async fn without_a_proxy_the_header_is_ignored() {
    let server = start().await;
    let mut hosts = Vec::new();
    for i in 0..ROOMS_PER_NETWORK {
        let ip = format!("198.51.100.{i}");
        hosts.push(enter_from(server, &ip, hello("Ana", None)).await.unwrap());
    }
    let extra = enter_from(server, "203.0.113.9", hello("Ana", None)).await;
    assert_eq!(extra.err(), Some(Some(NetworkLimit::Rooms)));
}

async fn get(server: SocketAddr, path: &str, host: &str, languages: &str) -> String {
    let mut stream = TcpStream::connect(server).await.unwrap();
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nAccept-Language: {languages}\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    response
}

#[tokio::test]
async fn the_invitation_page_opens_the_app() {
    let server = start().await;
    let page = get(server, "/j/abcde12345", "sync.example.com", "en").await;
    assert!(page.starts_with("HTTP/1.1 200"));
    let link = r#"href="syncview://join/ABCDE-12345?server=sync.example.com""#;
    assert!(page.contains(link), "{page}");
    assert!(page.contains("default-src 'none'"));
    assert!(
        page.contains(r#"href="https://example.com/?a=1&amp;b=%222%22""#),
        "{page}"
    );

    let strange = get(server, "/j/abcde12345", "a\"><script>", "\"><script>").await;
    assert!(!strange.contains("<script>"), "{strange}");
    let invalid = get(server, "/j/%3Cscript%3E", "sync.example.com", "en").await;
    assert!(invalid.starts_with("HTTP/1.1 404"));
}

#[tokio::test]
async fn the_invitation_page_follows_the_language_of_the_browser() {
    let server = start().await;
    for (languages, lang, heading, invalid) in [
        (
            "en-US,en;q=0.9",
            r#"<html lang="en">"#,
            "invited to room ABCDE-12345",
            "This invitation link",
        ),
        (
            "es-ES,es;q=0.9,en;q=0.8",
            r#"<html lang="es">"#,
            "Te esperan en la sala ABCDE-12345",
            "Este enlace de invitación",
        ),
    ] {
        let page = get(server, "/j/abcde12345", "sync.example.com", languages).await;
        assert!(page.contains(lang), "{page}");
        assert!(page.contains(heading), "{page}");
        assert!(!page.contains("{{"), "{page}");
        let error = get(server, "/j/nada", "sync.example.com", languages).await;
        assert!(error.contains(invalid), "{error}");
    }
}
