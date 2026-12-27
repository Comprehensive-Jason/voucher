<script lang="ts">
  // Setup left open: Voucher was closed after connecting to a Ledger whose
  // setup was never finished, so "Start Voucher" was never pressed. Among
  // Rules' notices, and on the phone's Today, until it is; "Finish setup"
  // opens Setup at the step after the Ledger. It asks the Ledger itself,
  // again whenever Rules change and on Today's poll, starting from the last
  // answer so it doesn't pop in.
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { sheet } from "$core/sheet.svelte";
  import { ledger, RULES_CHANGED, sameAnswer, statusNow } from "$core/api";
  import { POLL_MS } from "../live.svelte";
  import { reveal } from "$core/motion";
  import type { Status } from "$core/types";

  let { axis = "y" }: { axis?: "x" | "y" } = $props();

  let status = $state.raw<Status | null>(statusNow());

  let poll: ReturnType<typeof setInterval> | undefined;
  async function load() {
    try { const s = await ledger<Status>("GET", "/status"); if (!sameAnswer(s, status)) status = s; } catch { /* the Ledger notice says so */ }
    // A finished setup never reopens, so stop asking.
    if (status?.setup_complete) clearInterval(poll);
  }

  onMount(() => {
    // Fresh answers once a page sliding in has landed ($core/sheet.svelte.ts).
    const cancel = sheet.afterSlide(load);
    if (!status?.setup_complete) poll = setInterval(load, POLL_MS);
    window.addEventListener(RULES_CHANGED, load);
    return () => { cancel(); clearInterval(poll); window.removeEventListener(RULES_CHANGED, load); };
  });
</script>

{#if status && !status.setup_complete}
  <div class="notice" transition:reveal={{ axis }}>
    <div class="ntext">
      <span class="cap">Setup not finished</span>
      <span>Pick your sources, blocklists, and limits, then press Start Voucher.</span>
    </div>
    <button class="btn small fix" onclick={() => goto("/setup?step=3")}>Finish setup</button>
  </div>
{/if}
