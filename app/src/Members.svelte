<script lang="ts">
  import Face from './Face.svelte';
  import { t } from './language.svelte';
  import { describeMember, formatDrift } from './texts';
  import type { Member, Room } from './types';

  const { room }: { room: Room } = $props();

  const texts = $derived(t().room);

  /** Desvío que lleva la marca al extremo de la pista. */
  const EDGE_MS = 500;
  /** A partir de aquí se nota al hablar por Discord. */
  const NOTICEABLE_MS = 200;

  /** De -1, el extremo de quien va atrasado, a 1. */
  const offset = (member: Member) =>
    onLine(member) ? Math.max(-1, Math.min(1, (member.drift_ms ?? 0) / EDGE_MS)) : 0;

  function role({ id }: Member) {
    if (id === room.you) return id === room.host ? texts.youHost : texts.you;
    return id === room.host ? texts.host : '';
  }

  const isOff = (member: Member) =>
    onLine(member) && Math.abs(member.drift_ms ?? 0) > NOTICEABLE_MS;
  const onLine = (member: Member) =>
    room.media !== null && member.connected && member.player === 'loaded';
</script>

<section class={{ line: room.media }} aria-label={texts.label}>
  {#if room.media}
    <div class="scale muted" aria-hidden="true">
      <span>{texts.behind}</span>
      <span>{texts.together}</span>
      <span>{texts.ahead}</span>
    </div>
  {/if}
  <ul>
    {#each room.members as member (member.id)}
      {const status = $derived(describeMember(member, room.media?.media.kind))}
      <li>
        <Face name={member.name} mood={status.mood} look={[offset(member), 0]} size={42} />
        <div class="who">
          <div class="name">
            <strong title={member.name}>{member.name}</strong>
            <span class="muted">{role(member)}</span>
          </div>
          <span class={['status', status.mood === 'upset' ? 'problem' : 'muted']}>
            {status.text}
          </span>
        </div>
        <div class={{ track: room.media }} style:--offset={offset(member)}>
          {#if onLine(member)}
            <span class="gap"></span>
            <span class={['mark', { off: isOff(member) }]}></span>
          {/if}
        </div>
        <span class={['drift', isOff(member) ? 'far' : 'muted']}>
          {onLine(member) && member.drift_ms !== null ? formatDrift(member.drift_ms) : ''}
        </span>
      </li>
    {/each}
  </ul>
</section>

<style>
  section {
    --face: 3.5rem;
    --who: 12.5rem;
    --drift: 4.5rem;
    position: relative;
    padding: 0 0.25rem;
    container-type: inline-size;
  }

  /* La línea de la sala: si las marcas están encima, todos ven lo mismo a la vez. */
  .line::before {
    content: '';
    position: absolute;
    inset-block: 1.75rem 0;
    left: calc(
      0.25rem + var(--face) + var(--who) +
        (100% - 0.5rem - var(--face) - var(--who) - var(--drift)) / 2 - 1px
    );
    width: 2px;
    border-radius: 1px;
    background: var(--line);
  }

  .scale {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    height: 1.75rem;
    margin: 0 var(--drift) 0 calc(var(--face) + var(--who));
    font-size: 0.8125rem;
  }

  .scale span {
    white-space: nowrap;
  }

  .scale span:last-child {
    text-align: right;
  }

  /* Sin sitio para las tres, queda la que da sentido a la línea. */
  @container (max-width: 32rem) {
    .scale span:nth-child(odd) {
      visibility: hidden;
      width: 0;
    }
  }

  ul {
    margin: 0;
    padding: 0.25rem 0;
    list-style: none;
  }

  li {
    display: grid;
    grid-template-columns: var(--face) var(--who) minmax(0, 1fr) var(--drift);
    align-items: center;
    min-height: 3.625rem;
  }

  .who {
    display: grid;
    padding-right: 1rem;
    line-height: 1.35;
  }

  .name {
    display: flex;
    align-items: baseline;
    gap: 0.5rem;
    white-space: nowrap;
  }

  strong {
    overflow: hidden;
    font-weight: 700;
    text-overflow: ellipsis;
  }

  .name span,
  .status {
    font-size: 0.8125rem;
  }

  .track {
    position: relative;
    height: 2px;
    border-radius: 1px;
    background: var(--wash);
  }

  .mark,
  .gap {
    position: absolute;
    transition:
      left 0.4s ease-out,
      width 0.4s ease-out;
  }

  .mark {
    left: calc(50% + var(--offset) * 50%);
    width: 14px;
    height: 14px;
    margin: -6px -7px;
    border-radius: 50%;
    background: var(--ink);
  }

  /* Hueco cuando se ha separado del resto. */
  .mark.off {
    border: 3.5px solid var(--ink);
    background: var(--paper);
  }

  .gap {
    left: calc(50% + min(var(--offset), 0) * 50%);
    width: calc(max(var(--offset), -1 * var(--offset)) * 50%);
    height: 2px;
    background: var(--ink);
  }

  .drift {
    font-size: 0.8125rem;
    font-variant-numeric: tabular-nums;
    text-align: right;
  }

  .far {
    font-weight: 700;
  }
</style>
