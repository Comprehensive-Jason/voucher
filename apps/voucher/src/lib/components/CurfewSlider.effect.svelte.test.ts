// @vitest-environment happy-dom
import { expect, test } from "vitest";
import { flushSync, mount, unmount } from "svelte";
import { createSubscriber } from "svelte/reactivity";
import CurfewSlider from "./CurfewSlider.svelte";

test("two separate Right presses move the chosen Curfew from 22:00 to 23:00 before Apply", async () => {
  let chosen: { start: number | null; end: number | null } = { start: null, end: null };
  let changed: () => void;
  const subscribe = createSubscriber((update) => { changed = update; });
  const target = document.createElement("div");
  const component = mount(CurfewSlider, { target, props: {
    start: 22 * 60, end: 6 * 60,
    get chosen() { subscribe(); return chosen; },
    onchoose(knob, value) { chosen = { ...chosen, [knob]: value }; changed(); },
  } });
  try {
    const knob = target.querySelector('[aria-label="Curfew starts"]')!;
    for (let i = 0; i < 2; i++) {
      for (const type of ["keydown", "keyup"]) knob.dispatchEvent(new KeyboardEvent(type, { key: "ArrowRight", bubbles: true }));
      flushSync();
    }
    expect(chosen.start).toBe(23 * 60);
  } finally {
    await unmount(component);
  }
});
