<script lang="ts">
  import { enter, follow, leave, readInvitation, startState } from './api';
  import Backdrop from './Backdrop.svelte';
  import Confirm from './Confirm.svelte';
  import Home from './Home.svelte';
  import RoomScreen from './Room.svelte';
  import { describeEnd, describeFailure } from './texts';
  import { paint } from './theme';
  import type { ChatLine, Invitation, Theme, View } from './types';

  const MAX_CHAT_LINES = 200;

  let started = $state(false);
  let name = $state('');
  let server = $state('');
  let theme = $state<Theme>('system');
  let view = $state<View | null>(null);
  let chat = $state<ChatLine[]>([]);
  /** Lo escrito en la casilla de invitación, o el enlace con el que se ha abierto la app. */
  let invitation = $state('');
  let problem = $state<string | null>(null);
  let entering = $state(false);
  /** Invitación que necesita una respuesta antes de entrar. */
  let question = $state<Invitation | null>(null);

  const room = $derived(view?.ended ? null : (view?.room ?? null));
  const waking = $derived(view?.link === 'waking' && !view.ended);

  async function start() {
    await follow({
      view: (next) => {
        view = next;
        if (next.room || next.ended) entering = false;
        if (next.ended) problem = describeEnd(next.ended);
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
    view = state.view;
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
      problem = describeFailure(error);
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
    problem = describeFailure(error);
    started = true;
  });
</script>

<Backdrop names={room?.members.map((member) => member.name) ?? []} />

{#if room && view}
  <RoomScreen {view} {room} {chat} bind:theme onleave={exit} />
{:else if started}
  <Home
    bind:name
    bind:server
    bind:invitation
    bind:theme
    {problem}
    {entering}
    {waking}
    oncreate={create}
    onjoin={join}
    oncancel={exit}
  />
{/if}

{#if question}
  {const target = $derived(question)}
  <Confirm
    title={room ? 'Tienes otra invitación' : 'Esta sala está en otro servidor'}
    accept={room ? 'Cambiar de sala' : 'Entrar'}
    onaccept={() => attempt(() => go(target))}
    oncancel={() => (question = null)}
  >
    {#if room}
      <p>Si entras en la sala {target.code}, sales de esta.</p>
    {/if}
    {#if target.other_server}
      <p>
        Está en <strong>{target.other_server}</strong>, que no es tu servidor habitual. Quien lo
        lleva verá tu nombre, tu dirección IP y lo que escribáis. Entra solo si te fías de quien te
        ha invitado.
      </p>
    {/if}
  </Confirm>
{/if}
