<script lang="ts">
  import { enter, follow, leave, readInvitation, startState } from './api';
  import Backdrop from './Backdrop.svelte';
  import Confirm from './Confirm.svelte';
  import Entering from './Entering.svelte';
  import Home from './Home.svelte';
  import RoomScreen from './Room.svelte';
  import { language, speak, t } from './language.svelte';
  import { describeEnd, describeFailure } from './texts';
  import { paint } from './theme';
  import type { ChatLine, Invitation, Theme, View } from './types';

  const MAX_CHAT_LINES = 200;
  /** Si se entra antes, no da tiempo a ver que se está esperando: enseñarlo sería un parpadeo. */
  const NOTICEABLE_MS = 400;

  let started = $state(false);
  let name = $state('');
  let server = $state('');
  let theme = $state<Theme>('system');
  let view = $state<View | null>(null);
  let chat = $state<ChatLine[]>([]);
  /** Lo escrito en la casilla de invitación, o el enlace con el que se ha abierto la app. */
  let invitation = $state('');
  /** Se guarda cómo decirlo, y no el texto, para que cambie con el idioma. */
  let problem = $state.raw<(() => string) | null>(null);
  let entering = $state(false);
  /** Entrar está tardando lo bastante como para enseñar la sala vacía. */
  let slow = $state(false);
  /** Invitación que necesita una respuesta antes de entrar. */
  let question = $state<Invitation | null>(null);

  const room = $derived(view?.ended ? null : (view?.room ?? null));
  const waking = $derived(view?.link === 'waking' && !view.ended);

  async function start() {
    await follow({
      view: (next) => {
        view = next;
        if (next.room || next.ended) entering = false;
        const { ended } = next;
        if (ended) problem = () => describeEnd(ended);
      },
      chat: (line) => {
        chat = [...chat, line].slice(-MAX_CHAT_LINES);
      },
      invitation: (link) => void receive(link),
    });
    const state = await startState();
    name = state.name ?? '';
    server = state.server;
    theme = state.theme;
    paint(theme);
    speak(state.language);
    view = state.view;
    entering = view !== null && !view.room && !view.ended;
    started = true;
    if (state.invitation) void receive(state.invitation);
  }

  /** Un enlace abierto fuera de la app no entra solo: siempre hay que pulsar un botón. */
  async function receive(link: string) {
    invitation = link;
    if (room) question = await readInvitation(link);
  }

  async function attempt(action: () => Promise<void>) {
    problem = null;
    try {
      await action();
    } catch (error) {
      entering = false;
      problem = () => describeFailure(error);
    }
  }

  const create = () => attempt(() => go(null));

  const join = () =>
    attempt(async () => {
      const read = await readInvitation(invitation);
      if (read.other_server) question = read;
      else await go(read);
    });

  async function go(target: Invitation | null) {
    question = null;
    entering = true;
    chat = [];
    await enter(name, target?.code ?? null, target?.other_server ?? null);
    invitation = '';
  }

  async function exit() {
    await leave();
    view = null;
    problem = null;
    entering = false;
  }

  void start().catch((error: unknown) => {
    problem = () => describeFailure(error);
    started = true;
  });

  $effect(() => {
    document.documentElement.lang = language();
  });

  $effect(() => {
    if (!entering) return;
    const timer = setTimeout(() => (slow = true), NOTICEABLE_MS);
    return () => {
      clearTimeout(timer);
      slow = false;
    };
  });
</script>

<Backdrop names={room?.members.map((member) => member.name) ?? []} />

{#if room && view}
  <RoomScreen {view} {room} {chat} bind:theme onleave={exit} />
{:else if entering && slow}
  <Entering bind:theme {waking} oncancel={exit} />
{:else if started}
  <Home
    bind:name
    bind:server
    bind:invitation
    bind:theme
    problem={problem?.() ?? null}
    {entering}
    oncreate={create}
    onjoin={join}
  />
{/if}

{#if question}
  {const target = $derived(question)}
  {const texts = $derived(t().invitation)}
  <Confirm
    title={room ? texts.another : texts.elsewhere}
    accept={room ? texts.switch : texts.join}
    onaccept={() => attempt(() => go(target))}
    oncancel={() => (question = null)}
  >
    {#if room}
      <p>{texts.leaves(target.code)}</p>
    {/if}
    {#if target.other_server}
      <p>{texts.warning.before} <strong>{target.other_server}</strong>{texts.warning.after}</p>
    {/if}
  </Confirm>
{/if}
