// Los mismos tipos que envía Rust: crates/client/src/view.rs, crates/protocol/src/messages.rs
// y app/src-tauri/src/commands.rs.

export type MemberId = number;

export type FileCheck =
  | { result: 'checking'; percent: number }
  | { result: 'same' }
  | { result: 'different' };

export interface Member {
  id: MemberId;
  name: string;
  connected: boolean;
  ready: boolean;
  player: 'loading' | 'loaded' | 'missing' | 'failed';
  drift_ms: number | null;
  check: FileCheck | null;
  slow_source: boolean;
}

export type Media =
  | { kind: 'url'; url: string }
  | { kind: 'file'; name: string; size: number; source?: string };

export type Control = 'everyone' | 'host';

export type PlaybackClock =
  | { state: 'paused'; position: number }
  | { state: 'playing'; zero_at: number };

export interface Room {
  code: string;
  invitation: string;
  you: MemberId;
  can_control: boolean;
  clock: PlaybackClock;
  playback: { playing: boolean };
  wants_to_play: boolean;
  media: { id: number; owner: MemberId; media: Media } | null;
  host: MemberId;
  control: Control;
  wait: boolean;
  members: Member[];
}

export type PlayerState =
  | { kind: 'idle' | 'needs_file' | 'closed' | 'loading' | 'ready' }
  | { kind: 'failed'; detail: string };

export type EndReason =
  | { kind: 'unreachable' }
  | { kind: 'refused'; reason: 'version' | 'not_found' | 'full' | 'busy' }
  | { kind: 'limited'; limit: 'connections' | 'rooms' };

/** Envío del archivo entre este equipo y otro de la sala. */
export type Transfer =
  | { kind: 'off' | 'starting' | 'sending' }
  | { kind: 'receiving'; slow: boolean }
  | { kind: 'failed'; detail: string };

export interface View {
  link: 'connecting' | 'waking' | 'online' | 'reconnecting';
  ended: EndReason | null;
  room: Room | null;
  player: {
    state: PlayerState;
    title: string | null;
    duration: number | null;
    check: FileCheck | null;
    transfer: Transfer;
  };
}

export interface ChatLine {
  from: MemberId;
  name: string;
  text: string;
}

export type Problem =
  | {
      kind:
        | 'name'
        | 'server'
        | 'insecure_server'
        | 'invitation'
        | 'url'
        | 'private_url'
        | 'no_room';
    }
  | { kind: 'file' | 'update' | 'installation'; detail: string };

export type Theme = 'light' | 'dark' | 'system';
export type Language = 'en' | 'es';

export interface StartState {
  name: string | null;
  server: string;
  theme: Theme;
  language: Language;
  view: View | null;
  invitation: string | null;
}

export interface Invitation {
  code: string;
  /** Presente si la sala está en un servidor distinto del configurado. */
  other_server: string | null;
}

export type Action =
  | { type: 'set_sending'; sending: boolean }
  | { type: 'receive' }
  | { type: 'set_playing'; playing: boolean }
  | { type: 'seek_to'; position: number }
  | { type: 'seek_by'; seconds: number }
  | { type: 'set_control'; control: Control }
  | { type: 'set_wait'; wait: boolean }
  | { type: 'set_ready'; ready: boolean }
  | { type: 'chat'; text: string }
  | { type: 'open_player' };
