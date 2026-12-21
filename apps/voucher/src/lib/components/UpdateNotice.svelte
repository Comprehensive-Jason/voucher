<script lang="ts" module>
  // One update for every copy of this notice: on a wide window Today's stays
  // mounted under Rules' own, and a second tap there mustn't ask the guard
  // to install it again while the first is downloading.
  const shared = $state<{ update: { version: string } | null; updating: boolean }>({ update: null, updating: false });
</script>

<script lang="ts">
  // Windows: a newer Voucher the guard has found. It installs by itself only
  // once Voucher's windows are closed (ADR 0014), so while this window is
  // open, it's the thing holding the update back: offer it here, with the
  // tray's button for updating now. Last among Rules' notices. Android
  // updates through Obtainium, so it never shows there.
  import { onMount } from "svelte";
  import { availableUpdate, installUpdate } from "$lib/device";
  import { actionFailed } from "$core/toast.svelte";
  import { reveal } from "$core/motion";

  let { axis = "y" }: { axis?: "x" | "y" } = $props();

  const look = async () => {
    const u = await availableUpdate();
    if (u?.version !== shared.update?.version) shared.update = u;
  };
  /** The guard closes Voucher to install it and opens it again in the tray. */
  async function run(e: MouseEvent) {
    if (shared.updating) return;
    const button = e.currentTarget as HTMLElement;
    shared.updating = true;
    try { await installUpdate(); } catch (err) { actionFailed(err, "The update didn't install. Try again in a moment.", button); }
    shared.updating = false;
  }

  onMount(() => {
    look();
    // The guard looks every hour; the window may stay open for days.
    const timer = setInterval(look, 10 * 60_000);
    window.addEventListener("focus", look);
    return () => { clearInterval(timer); window.removeEventListener("focus", look); };
  });
</script>

{#if shared.update}
  <div class="notice" transition:reveal={{ axis }}>
    <div class="ntext">
      <span class="cap">Voucher {shared.update.version} is ready</span>
      <!-- Not "it installs once the windows close": the guard tries each version unasked only once. -->
      <span>Updating closes Voucher and opens it again.</span>
    </div>
    <button class="btn small fix" disabled={shared.updating} onclick={run}>{shared.updating ? "Updating" : "Update now"}</button>
  </div>
{/if}
