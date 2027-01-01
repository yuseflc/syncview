<script lang="ts">
  interface Props {
    size?: number;
    /** El segundo play se desliza y vuelve a su sitio mientras se espera algo. */
    busy?: boolean;
  }

  const { size = 28, busy = false }: Props = $props();
  const id = $props.id();

  // El mismo trazado que en app/icon.svg: el segundo play es el primero girado media vuelta.
  const BODY =
    'M7.45 7.16C7.45 4.96 8.65 2.92 10.57 1.86C12.51 0.78 14.87 0.85 16.74 2.02L38.88 15.88C40.65 16.99 41.73 18.93 41.73 21.02C41.73 23.11 40.65 25.05 38.88 26.16L16.74 40.02C14.87 41.19 12.51 41.26 10.57 40.18C8.65 39.12 7.45 37.08 7.45 34.88Z';
</script>

<svg
  class={{ busy }}
  viewBox="7 0 50 64"
  width={(size * 50) / 64}
  height={size}
  fill="currentColor"
  aria-hidden="true"
>
  <defs>
    <mask id="{id}-face" maskUnits="userSpaceOnUse" x="0" y="0" width="64" height="64">
      <rect width="64" height="64" fill="#fff" />
      <rect class="eye" x="13.22" y="16.92" width="4.43" height="8.2" rx="2.21" />
      <rect class="eye" x="23.57" y="16.92" width="4.43" height="8.2" rx="2.21" />
    </mask>
  </defs>
  <path d={BODY} mask="url(#{id}-face)" />
  <g class="mate">
    <path d={BODY} mask="url(#{id}-face)" transform="rotate(180 32 32)" />
  </g>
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

  .busy .mate {
    animation: catch-up 1.4s cubic-bezier(0.6, 0, 0.2, 1) infinite;
  }

  /* Sigue la inclinación del corte, para que la separación no cambie. */
  @keyframes catch-up {
    0%,
    100% {
      transform: none;
    }
    45% {
      transform: translate(7.6px, -4.8px);
    }
  }
</style>
