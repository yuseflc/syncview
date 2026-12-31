//! Avisos que se muestran sobre el vídeo, para quien lo ve a pantalla completa.

use player::Language;
use protocol::{MemberId, Snapshot};

use crate::texts;

/// Describe lo que han hecho los demás entre dos estados de la sala.
pub(crate) fn describe(
    before: &Snapshot,
    after: &Snapshot,
    you: MemberId,
    language: Language,
) -> Option<String> {
    let media = |room: &Snapshot| room.media.as_ref().map(|media| media.id);
    if before.playback.seq == after.playback.seq || media(before) != media(after) {
        return None;
    }
    // Las esperas no las provoca nadie, y se ven mientras duran.
    let waited = before.wants_to_play && after.wants_to_play;
    if waited && before.playback.playing != after.playback.playing {
        return None;
    }
    let author = after.last_action_by.filter(|id| *id != you)?;
    let name = after.members.iter().find(|member| member.id == author)?;
    let name = name.name.as_ref();
    Some(match (before.wants_to_play, after.wants_to_play) {
        (true, false) => texts::paused(name, language),
        (false, true) => texts::resumed(name, language),
        _ => texts::jumped(name, &clock(after.playback.position), language),
    })
}

fn clock(seconds: f64) -> String {
    let total = seconds.max(0.0) as u64;
    let (hours, minutes, seconds) = (total / 3600, total / 60 % 60, total % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use protocol::{Control, Member, PlayerStatus, RoomState, ServerTime};

    use super::*;

    fn member(id: u32, name: &str) -> Member {
        Member {
            id: MemberId(id),
            name: name.parse().unwrap(),
            connected: true,
            ready: false,
            player: PlayerStatus::Loaded,
            drift_ms: None,
            check: None,
            slow_source: false,
            peer: None,
        }
    }

    pub(crate) fn playing() -> Snapshot {
        Snapshot {
            playback: RoomState {
                seq: 1,
                playing: true,
                position: 0.0,
                at: ServerTime(0.0),
            },
            wants_to_play: true,
            last_action_by: Some(MemberId(1)),
            media: None,
            host: MemberId(1),
            control: Control::Everyone,
            wait: true,
            members: vec![member(1, "Ana"), member(2, "Luis")],
        }
    }

    fn changed(before: &Snapshot, wants: bool, playing: bool, position: f64) -> Snapshot {
        let mut after = before.clone();
        after.playback.seq += 1;
        after.playback.playing = playing;
        after.playback.position = position;
        after.wants_to_play = wants;
        after
    }

    #[test]
    fn others_actions_are_described_and_own_ones_are_not() {
        let before = playing();
        let paused = changed(&before, false, false, 5.0);
        let sought = changed(&before, true, true, 3723.4);
        let resumed = changed(&paused, true, true, 5.0);
        for (language, texts) in [
            (
                Language::English,
                ["Ana paused", "Ana resumed", "Ana skipped to 1:02:03"],
            ),
            (
                Language::Spanish,
                [
                    "Ana ha pausado",
                    "Ana ha reanudado",
                    "Ana ha saltado a 1:02:03",
                ],
            ),
        ] {
            let seen = |before, after, you| describe(before, after, MemberId(you), language);
            assert_eq!(seen(&before, &paused, 2).unwrap(), texts[0]);
            assert_eq!(seen(&paused, &resumed, 2).unwrap(), texts[1]);
            assert_eq!(seen(&before, &sought, 2).unwrap(), texts[2]);
            assert_eq!(seen(&before, &paused, 1), None);
            assert_eq!(seen(&before, &before, 2), None);
        }
    }

    #[test]
    fn waits_are_not_attributed_to_anyone() {
        let seen = |before, after| describe(before, after, MemberId(2), Language::English);
        let before = playing();
        let waiting = changed(&before, true, false, 5.0);
        assert_eq!(seen(&before, &waiting), None);
        // El final de la espera no se atribuye a quien pulsó reproducir hace rato.
        let resumed = changed(&waiting, true, true, 5.0);
        assert_eq!(seen(&waiting, &resumed), None);
    }
}
