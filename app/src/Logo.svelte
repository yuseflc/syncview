<script lang="ts">
  interface Props {
    size?: number;
    /** El eco se separa y vuelve a su sitio mientras se espera algo. */
    busy?: boolean;
  }

  const { size = 28, busy = false }: Props = $props();
  const id = $props.id();

  // Los mismos trazados que en app/icon.svg.
  const ECHO =
    'M16.85 15.1C16.85 12.41 18.31 9.93 20.66 8.63C23.02 7.32 25.9 7.4 28.18 8.83L55.18 25.73C57.34 27.08 58.65 29.45 58.65 32C58.65 34.55 57.34 36.92 55.18 38.27L28.18 55.17C25.9 56.6 23.02 56.68 20.66 55.37C18.31 54.07 16.85 51.59 16.85 48.9Z';
  const HOLE =
    'M19.85 15.1C19.85 13.5 20.72 12.03 22.12 11.25C23.52 10.48 25.23 10.52 26.58 11.37L53.58 28.27C54.87 29.07 55.65 30.48 55.65 32C55.65 33.52 54.87 34.93 53.58 35.73L26.58 52.63C25.23 53.48 23.52 53.52 22.12 52.75C20.72 51.97 19.85 50.5 19.85 48.9Z';
  const GAP =
    'M2.45 15.1C2.45 11.35 4.48 7.9 7.76 6.09C11.04 4.27 15.04 4.38 18.21 6.37L45.21 23.27C48.22 25.15 50.05 28.45 50.05 32C50.05 35.55 48.22 38.85 45.21 40.73L18.21 57.63C15.04 59.62 11.04 59.73 7.76 57.91C4.48 56.1 2.45 52.65 2.45 48.9Z';
  const BODY =
    'M5.35 15.1C5.35 12.41 6.81 9.93 9.16 8.63C11.52 7.32 14.4 7.4 16.68 8.83L43.68 25.73C45.84 27.08 47.15 29.45 47.15 32C47.15 34.55 45.84 36.92 43.68 38.27L16.68 55.17C14.4 56.6 11.52 56.68 9.16 55.37C6.81 54.07 5.35 51.59 5.35 48.9Z';
</script>

<svg
  class={{ busy }}
  viewBox="0 0 64 64"
  width={size}
  height={size}
  fill="currentColor"
  aria-hidden="true"
>
  <defs>
    <mask id="{id}-gap" maskUnits="userSpaceOnUse" x="0" y="0" width="80" height="64">
      <rect width="80" height="64" fill="#fff" />
      <path d={GAP} fill="#000" />
    </mask>
    <mask id="{id}-face" maskUnits="userSpaceOnUse" x="0" y="0" width="64" height="64">
      <rect width="64" height="64" fill="#fff" />
      <rect class="eye" x="12.4" y="27" width="5.4" height="10" rx="2.7" />
      <rect class="eye" x="25" y="27" width="5.4" height="10" rx="2.7" />
    </mask>
  </defs>
  <g mask="url(#{id}-gap)"><path class="echo" fill-rule="evenodd" d={ECHO + HOLE} /></g>
  <path d={BODY} mask="url(#{id}-face)" />
</svg>

<style>
  svg {
    flex: none;
    overflow: visible;
  }

  .eye {
    fill: #000;
    transform-box: fill-box;
    transform-origin: center;
    transition: transform 0.07s;
  }

  @media (prefers-reduced-motion: no-preference) {
    :global(.blink) .eye {
      transform: scaleY(0.12);
    }
  }

  .busy .echo {
    animation: catch-up 1.4s cubic-bezier(0.6, 0, 0.2, 1) infinite;
  }

  @keyframes catch-up {
    0%,
    100% {
      transform: none;
    }
    45% {
      transform: translateX(9px);
    }
  }
</style>
