import { goto } from "$app/navigation";

/** What Voucher's Ledger notice ($core/components/LedgerNotice.svelte) says
 *  and where it reconnects. */
export const LEDGER_NOTICE = {
  app: "Voucher",
  unreachable: "You can't Unlock until it's back, and numbers here may be out of date.",
  // At the Ledger step: Welcome is for a first run.
  reconnect: () => goto("/setup?step=2"),
};
