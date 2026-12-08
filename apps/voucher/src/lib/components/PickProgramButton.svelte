<script lang="ts">
  // Windows only: a square button beside the app search that opens Windows'
  // file picker for a program (.exe) or a shortcut to one, so a program can
  // be added without starting it first. An installed web app's shortcut
  // adds the web app.
  import { pickProgram } from "$lib/device";
  import { flash } from "$core/toast.svelte";

  let { onpick }: { onpick: (app: { package: string; label: string; note?: string }) => void } = $props();
  let busy = $state(false);
  let button = $state<HTMLButtonElement>();

  async function pick() {
    busy = true;
    try {
      const app = await pickProgram();
      if (app) onpick(app);
    } catch (e) {
      flash(e instanceof Error ? e.message : String(e), button);
    } finally {
      busy = false;
    }
  }
</script>

<button bind:this={button} class="iconbtn pick" aria-label="Add a program from its file" title="Add a program from its file" aria-busy={busy} disabled={busy} onclick={pick}>
  <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <path d="M3 7.5A1.5 1.5 0 0 1 4.5 6H9l2 2h8.5A1.5 1.5 0 0 1 21 9.5v8a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17.5z" /><path d="M12 11v5M9.5 13.5h5" />
  </svg>
</button>

<style>
  .pick { height: auto; align-self: stretch; }
</style>
