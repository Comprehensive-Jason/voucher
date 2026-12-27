// @vitest-environment happy-dom
import { expect, test, vi } from "vitest";
import { mount, unmount } from "svelte";
import type { Status } from "$core/types";
import WorkoutHeartRate from "./WorkoutHeartRate.svelte";

test("quick taps step from the last requested heart rate and send in order", async () => {
  const status = { settings: { sources: { workout: { workout_heart_rate: 150 } } }, pending: [] } as unknown as Status;
  const first = Promise.withResolvers<void>();
  const onchange = vi.fn(async (_bpm: number) => first.promise);
  const target = document.createElement("div");
  const component = mount(WorkoutHeartRate, { target, props: { status, onchange } });
  try {
    const higher = target.querySelector<HTMLButtonElement>('[aria-label="Higher Workout heart rate"]')!;
    higher.click();
    higher.click();
    higher.click();
    await Promise.resolve();
    expect(onchange.mock.calls).toEqual([[151]]);
    first.resolve();
    await vi.waitFor(() => expect(onchange.mock.calls).toEqual([[151], [152], [153]]));
  } finally {
    await unmount(component);
  }
});
