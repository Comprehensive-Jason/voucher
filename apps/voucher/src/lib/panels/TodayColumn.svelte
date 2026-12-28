<script lang="ts">
  // Everything on the phone's Today screen: Bank, Voucher stack, status card,
  // and progress toward the next Voucher. The Voucher mark sits at the right
  // of the Bank's line rather than on a header row of its own. On the tablet
  // it is the first column, and Rules opens from the page bar's row
  // (lib/Home.svelte).
  import BankMeter from "../components/BankMeter.svelte";
  import VoucherStack from "../components/VoucherStack.svelte";
  import StatusCard from "../components/StatusCard.svelte";
  import NextVoucher from "../components/NextVoucher.svelte";
  import MarkerButton from "$core/components/MarkerButton.svelte";
  import LedgerNotice from "$core/components/LedgerNotice.svelte";
  import SetupNotice from "../components/SetupNotice.svelte";
  import { LEDGER_NOTICE } from "../notices";
  import { shownByNotice } from "$core/health.svelte";
  import MomentSheet from "../components/MomentSheet.svelte";
  import ReasonChips from "../components/ReasonChips.svelte";
  import type { Live } from "../live.svelte";
  import { wins } from "../celebrate.svelte";

  let { live, wide = false, onmarker }: {
    live: Live; wide?: boolean;
    /** The Marker button, beside the status card, was tapped. */
    onmarker?: () => void;
  } = $props();
</script>

<!-- The phone's Today has no Rules notices, so the Ledger's own notice opens
     it, then Setup's if it was never finished. -->
{#if !wide}<LedgerNotice {...LEDGER_NOTICE} /><SetupNotice />{/if}
{#if live.data}
  {@const data = live.data}
  <BankMeter mode={live.mode} bank={data.bank} limit={data.bankLimit} goalDone={data.goalDone} goalTarget={data.goalTarget} streakDays={data.streakDays} sickMost={data.sickMost} sickLeft={data.sickLeft} />
  <VoucherStack mode={live.mode} bank={Math.max(0, data.bank - wins.held)} unlockMinutes={data.unlockMinutes} room={data.curfewRoomMinutes} sickLeft={data.sickLeft} curfewStart={data.curfewStart} curfewEnd={data.curfewEnd} ontear={live.tear} />
  <ReasonChips tornAt={live.tornAt} kept={live.data?.keptReason ?? null} />
  {#if onmarker}
    <div class="statusrow"><MarkerButton tall onclick={onmarker} /><StatusCard mode={live.mode} now={live.now} {data} /></div>
  {:else}
    <StatusCard mode={live.mode} now={live.now} {data} />
  {/if}
  <NextVoucher sources={data.sources} bank={data.bank} />
  <MomentSheet {data} />
{:else if live.error && !shownByNotice(live.error)}
  <p class="error">{live.error}</p>
{/if}

<style>
  .statusrow { display: flex; gap: 12px; }
  /* The gap between the Marker and the status card is centered on the
     Voucher's perforation, which sits at 30% of the same width
     (VoucherStack.svelte), so the two splits line up. */
  .statusrow > :global(.marker.tall) { width: calc(30% - 6px); }
  .statusrow > :global(:last-child) { flex: 1; min-width: 0; }
  .error { color: var(--goal); }
</style>
