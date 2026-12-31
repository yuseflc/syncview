//! Traduce el estado de la sala a lo que se dibuja sobre el vídeo.

use player::{Face, Language, Mood, Scene, Screen, Theme};
use protocol::{FileCheck, Member, MemberId, PlayerStatus, Snapshot};

use crate::texts;
use crate::view::PlayerState;

pub(crate) fn describe(
    room: &Snapshot,
    you: MemberId,
    can_control: bool,
    player: &PlayerState,
    theme: Theme,
    language: Language,
) -> Scene {
    let host = room.members.iter().find(|member| member.id == room.host);
    let faces = room.members.iter().map(|member| Face {
        name: member.name.as_ref().to_owned(),
        mood: mood(member),
    });
    Scene {
        theme,
        language,
        state: match player {
            PlayerState::Idle | PlayerState::Closed => Screen::Idle,
            PlayerState::NeedsFile => Screen::NeedsFile,
            PlayerState::Loading => Screen::Loading,
            PlayerState::Ready => Screen::Ready,
            PlayerState::Failed { .. } => Screen::Failed,
        },
        can_control,
        host: host.map_or_else(String::new, |host| host.name.as_ref().to_owned()),
        waiting: waiting_for(room, you, language),
        members: faces.collect(),
    }
}

/// La misma cara que pone `describeMember` en `app/src/texts.ts`.
fn mood(member: &Member) -> Mood {
    if !member.connected {
        return Mood::Asleep;
    }
    let different = member.check == Some(FileCheck::Different);
    match member.player {
        PlayerStatus::Failed => Mood::Upset,
        _ if different || member.slow_source => Mood::Upset,
        PlayerStatus::Loading => Mood::Waiting,
        PlayerStatus::Loaded if member.ready => Mood::Happy,
        _ => Mood::Calm,
    }
}

/// Aviso con los demás a los que se espera. Vacío si no se espera a nadie.
fn waiting_for(room: &Snapshot, you: MemberId, language: Language) -> String {
    if !room.wants_to_play || room.playback.playing {
        return String::new();
    }
    let names: Vec<&str> = room
        .members
        .iter()
        .filter(|member| {
            member.id != you && member.connected && member.player == PlayerStatus::Loading
        })
        .map(|member| member.name.as_ref())
        .collect();
    if names.is_empty() {
        return String::new();
    }
    texts::waiting(&names, language)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notices::tests::playing;

    #[test]
    fn waiting_names_whoever_is_loading() {
        let waiting = |room: &Snapshot, you| waiting_for(room, MemberId(you), Language::English);
        let mut room = playing();
        room.members[1].player = PlayerStatus::Loading;
        assert_eq!(waiting(&room, 1), "");
        room.playback.playing = false;
        assert_eq!(waiting(&room, 1), "Waiting for Luis");
        assert_eq!(waiting(&room, 2), "");
        room.wants_to_play = false;
        assert_eq!(waiting(&room, 1), "");
    }

    #[test]
    fn a_face_shows_the_worst_that_happens() {
        let mut member = playing().members.remove(0);
        assert_eq!(mood(&member), Mood::Calm);
        member.ready = true;
        assert_eq!(mood(&member), Mood::Happy);
        member.player = PlayerStatus::Loading;
        assert_eq!(mood(&member), Mood::Waiting);
        member.check = Some(FileCheck::Different);
        assert_eq!(mood(&member), Mood::Upset);
        member.connected = false;
        assert_eq!(mood(&member), Mood::Asleep);
    }
}
