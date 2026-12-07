// Trends is the phone's page: on a wide screen its cards are on the
// dashboard, so Voucher opened on Trends there goes to the dashboard.
import { redirect } from "@sveltejs/kit";
import { wide } from "$core/wide.svelte";

export function load() {
  if (wide.on) redirect(307, "/");
}
