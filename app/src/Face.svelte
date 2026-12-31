<script lang="ts">
  import { faceOf, type Mood } from './faces';

  interface Props {
    name: string;
    mood?: Mood;
    /** Hacia dónde mira, de -1 a 1 en cada eje. */
    look?: [x: number, y: number];
    size?: number;
  }

  const { name, mood = 'calm', look = [0, 0], size = 40 }: Props = $props();

  const face = $derived(faceOf(name));
  const [x, y] = $derived(face.shape.eyes);
  const gap = 7;
</script>

<svg
  class={['face', mood, { hollow: face.hollow }]}
  viewBox="0 0 64 64"
  width={size}
  height={size}
  style:--x="{look[0] * 4}px"
  style:--y="{look[1] * 3}px"
  aria-hidden="true"
>
  <path class="body" d={face.shape.body} />
  <g class="gaze">
    <g class="eyes">
      {#each [x - gap, x + gap] as cx (cx)}
        {#if mood === 'happy'}
          <path class="line" d="M{cx - 3.5} {y + 2.5}l3.5 -5.2l3.5 5.2" />
        {:else if mood === 'asleep'}
          <path class="line" d="M{cx - 4} {y + 1}q4 4 8 0" />
        {:else if mood === 'upset'}
          <path class="line" d="M{cx - 3.5} {y - 3.5}l7 7m0 -7l-7 7" />
        {:else}
          <rect class="eye" x={cx - 3} y={y - 5.5} width="6" height="11" rx="3" />
        {/if}
      {/each}
    </g>
  </g>
</svg>

<style>
  .face {
    flex: none;
    overflow: visible;
  }

  .body,
  .hollow .eye {
    fill: var(--ink);
  }

  /* De noche no se rellena: su negro sería un agujero en el gris que tiene detrás. */
  .hollow .body {
    fill: var(--inside, light-dark(var(--paper), transparent));
    stroke: var(--ink);
    stroke-width: 4;
  }

  .eye {
    fill: var(--paper);
    transform-box: fill-box;
    transform-origin: center;
    transition: transform 0.07s;
  }

  @media (prefers-reduced-motion: no-preference) {
    :global(.blink) .eye {
      transform: scaleY(0.12);
    }
  }

  .line {
    fill: none;
    stroke: var(--paper);
    stroke-width: 3.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .hollow .line {
    stroke: var(--ink);
  }

  .gaze {
    transform: translate(var(--x), var(--y));
    transition: transform 0.25s ease-out;
  }

  .waiting .eyes {
    animation: search 1.8s ease-in-out infinite;
  }

  .asleep {
    opacity: 0.4;
  }

  @keyframes search {
    0%,
    100% {
      transform: translateX(-4px);
    }
    50% {
      transform: translateX(4px);
    }
  }
</style>
