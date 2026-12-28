import { flushSync, untrack } from "svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";

const asked = vi.hoisted(() => ({ state: 0, listens: 0 }));
vi.mock("$lib/bindings", () => ({
  commands: {
    // Later, and a new object each time, as over IPC.
    telemetryState: async () => {
      asked.state++;
      await new Promise((r) => setTimeout(r));
      return { status: "connected", snapshot: null };
    },
    telemetryEnvStatus: async () => ({ status: "ok", data: null }),
  },
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => (asked.listens++, () => {}) }));
vi.stubGlobal("window", new EventTarget());

const { telemetryStore, watchTelemetry } = await import("./telemetry.svelte");

/** Lets answers come in and effects run, some rounds of it. */
async function settle() {
  for (let i = 0; i < 20; i++) {
    await Promise.resolve();
    await new Promise((r) => setTimeout(r));
    flushSync();
  }
}

describe("following the telemetry", () => {
  beforeEach(() => void (asked.state = asked.listens = 0));

  it("runs effects here at all", async () => {
    let runs = 0;
    let n = $state(0);
    const stop = $effect.root(() => {
      $effect(() => {
        void n;
        runs++;
      });
    });
    flushSync();
    untrack(() => n++);
    flushSync();
    expect(runs).toBe(2);
    stop();
  });

  it("asks once from an effect, not again with every answer", async () => {
    // The Overlay page did: each answer began the next request, and the
    // app's windows drowned in them (30 GB, 2026-12-28).
    const stop = $effect.root(() => {
      $effect(() => watchTelemetry());
    });
    flushSync();
    await settle();
    expect(telemetryStore.status).toBe("connected");
    expect(asked).toEqual({ state: 1, listens: 1 });
    stop();
  });
});
