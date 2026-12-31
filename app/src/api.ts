// Único punto de contacto con la parte Rust de la app.

import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

import type {
  Action,
  ChatLine,
  Invitation,
  Language,
  StartState,
  Theme,
  View,
} from './types';

export const startState = () => invoke<StartState>('start_state');
export const setServer = (server: string) => invoke<string>('set_server', { server });
export const setTheme = (theme: Theme) => invoke<Theme>('set_theme', { theme });
export const setLanguage = (language: Language) => invoke<void>('set_language', { language });
export const readInvitation = (text: string) => invoke<Invitation>('read_invitation', { text });
export const enter = (name: string, code: string | null, server: string | null) =>
  invoke<void>('enter', { name, code, server });
export const leave = () => invoke<void>('leave');
export const openUrl = (url: string) => invoke<void>('open_url', { url });
export const shareFile = () => invoke<void>('share_file');
export const useFile = () => invoke<void>('use_file');
export const updateDownloader = () => invoke<void>('update_downloader');
export const openLog = () => invoke<void>('open_log');
export const findUpdate = () => invoke<string | null>('find_update');
export const installUpdate = () => invoke<void>('install_update');
export const act = (action: Action) => invoke<void>('act', { action });

export function follow(handlers: {
  view: (view: View) => void;
  chat: (line: ChatLine) => void;
  invitation: (link: string) => void;
}): Promise<unknown> {
  return Promise.all([
    listen<View>('view', (event) => handlers.view(event.payload)),
    listen<ChatLine>('chat', (event) => handlers.chat(event.payload)),
    listen<string>('invitation', (event) => handlers.invitation(event.payload)),
  ]);
}
