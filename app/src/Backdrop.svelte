<script lang="ts">
  import Face from './Face.svelte';
  import Logo from './Logo.svelte';

  /** Quién está en la sala. Sus caras se asoman, enormes, por detrás de los paneles. */
  const { names }: { names: string[] } = $props();
</script>

<div class="backdrop" aria-hidden="true">
  <span class="logo"><Logo size={880} /></span>
  {#each names.slice(0, 3) as name, place (place)}
    <span class={['face', `place${place}`]}><Face {name} size={420} mood="happy" /></span>
  {/each}
</div>

<style>
  .backdrop {
    --ink: var(--ghost);
    --paper: var(--page);
    position: fixed;
    inset: 0;
    z-index: -1;
    overflow: hidden;
    color: var(--ghost);
  }

  span {
    position: absolute;
  }

  .logo {
    right: -13rem;
    bottom: -19rem;
    rotate: -14deg;
  }

  /* Un parpadeo aquí obligaría a difuminar todo de nuevo. */
  .backdrop .logo :global(.eye) {
    transform: none;
  }

  .face {
    animation: peek 0.7s cubic-bezier(0.2, 0.9, 0.3, 1) backwards;
  }

  .place0 {
    top: 2.5rem;
    left: -9rem;
    rotate: 12deg;
    --from: -14rem 0;
  }

  .place1 {
    bottom: -14rem;
    left: 24%;
    rotate: -8deg;
    --from: 0 14rem;
  }

  .place2 {
    top: -13rem;
    right: 16%;
    rotate: 172deg;
    --from: 0 -14rem;
  }

  @keyframes peek {
    from {
      translate: var(--from);
      opacity: 0;
    }
  }
</style>
