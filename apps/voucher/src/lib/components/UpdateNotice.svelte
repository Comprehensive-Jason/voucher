<script lang="ts">
  // Windows: a newer Voucher the guard has found. It installs by itself only
  // once Voucher's windows are closed (ADR 0014), so while this window is
  // open, it's the thing holding the update back: say so here, with the
  // tray's button for updating now. Last among Rules' notices. Android
  // updates through Obtainium, so it never shows there.
  import { onMount } from "svelte";
  import { availableUpdate, installUpdate } from "$lib/device";
  import { actionFailed } from "$core/toast.svelte";
  import { reveal } from "$core/motion";

  let { axis = "y" }: { axis?: "x" | "y" } = $props();

  let update = $state<{ version: string } | null>(null);
  let updating = $state(false);

  const look = async () => {
    const u = await availableUpdate();
    if (u?.version !== update?.version) update = u;
  };
  /** The guard closes Voucher to install it and opens it again in the tray. */
  async function run(e: MouseEvent) {
    const button = e.currentTarget as HTMLElement;
    updating = true;
    try { await installUpdate(); } catch (err) { actionFailed(err, "The update didn't install. Try again in a moment.", button); }
    updating = false;
  }

  onMount(() => {
    look();
    // The guard looks every hour; the window may stay open for days.
    const timer = setInterval(look, 10 * 60_000);
    window.addEventListener("focus", look);
    return () => { clearInterval(timer); window.removeEventListener("focus", look); };
  });
</script>

{#if update}
  <div class="notice" transition:reveal={{ axis }}>
    <div class="ntext">
      <span class="cap">Voucher {update.version} is ready</span>
      <span>It installs by itself once Voucher's windows are closed.</span>
    </div>
    <button class="btn small fix" title="Closes Voucher, installs the update, and opens Voucher again" disabled={updating} onclick={run}>{updating ? "Updating" : "Update now"}</button>
  </div>
{/if}
