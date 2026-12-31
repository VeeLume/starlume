<script lang="ts">
  // What one wave does at the throttles that matter: how far a big one and a
  // usual one throw the charge, against the window's size (the line). Green
  // stays inside it, amber jumps out. For a crew the throttle is the lead's,
  // everyone else at theirs.
  import type { JumpRowView, TotalRowView } from "$lib/bindings";
  import { waveRole } from "./format";

  let {
    rows = null,
    total = null,
    lead = 0,
    win,
  }: {
    /** One operator's throttles. */
    rows?: JumpRowView[] | null;
    /** Everyone at each moment of the plan. */
    total?: TotalRowView[] | null;
    lead?: number;
    win: number;
  } = $props();

  const list = $derived(
    (total ? total.map((r) => ({ at: r.throttles[lead] ?? r.throttles[0], ...r })) : (rows ?? []).map((r) => ({ at: r.throttle, ...r })))
      // Keep at already says where the charge stays put.
      .filter((r) => r.label !== "balance")
      .map((r) => ({ ...r, role: waveRole(r.label, r.big, r.usual, win) })),
  );
  // Scaled so the line stands inside every bar.
  const scale = $derived(Math.max(win * 1.6, 0.02, ...list.map((r) => r.big)) * 1.05);
  const at = (v: number) => `${Math.min(100, (v / scale) * 100)}%`;
  const pct = (v: number) => `${(v * 100).toFixed(v < 0.0005 || v >= 0.1 ? 0 : 1)}%`;
</script>

{#if list.length}
  <section>
    <h3>What one wave does<span>The line is the edge of the green part, {(win * 100).toFixed(1)}% of the bar</span></h3>
    {#each list as r, i (i)}
      <div class="wave">
        <div>
          <b>{Math.round(r.at * 100)}%</b>
          <small class={r.role.tone}>{r.role.say}</small>
        </div>
        <div>
          {#each [["Big wave", r.big], ["Usual", r.usual]] as const as [k, v] (k)}
            <div class="line">
              <small>{k}</small>
              <span class="track"><i class:out={v > win} style:width={at(v)}></i><u style:left={at(win)}></u></span>
              <span class="v" class:out={v > win}>{pct(v)}</span>
            </div>
          {/each}
        </div>
      </div>
    {/each}
  </section>
{/if}

<style>
  section {
    container-type: inline-size;
    font-variant-numeric: tabular-nums;
  }
  h3 {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0 10px;
    margin: 0 0 6px;
  }
  h3 span,
  small {
    font-size: 0.75rem;
    font-weight: 400;
    color: var(--text-dim);
  }
  .wave {
    display: grid;
    grid-template-columns: 150px minmax(0, 1fr);
    gap: 16px;
    align-items: center;
    padding: 9px 0;
    border-top: 1px solid var(--border);
  }
  .wave > div {
    min-width: 0;
  }
  b {
    display: block;
    font-size: 1rem;
    font-weight: var(--weight-semibold);
    line-height: 1.3;
    color: var(--text-strong);
  }
  small.good {
    color: var(--success-text);
  }
  small.warn {
    color: var(--warning-text);
  }
  .line {
    display: grid;
    grid-template-columns: 60px minmax(0, 1fr) 44px;
    gap: 10px;
    align-items: center;
    height: 22px;
  }
  .track {
    position: relative;
    height: 6px;
    border-radius: 2px;
    background: var(--muted);
  }
  .track i {
    display: block;
    height: 100%;
    border-radius: 2px;
    background: color-mix(in srgb, var(--success) 70%, transparent);
  }
  .track i.out {
    background: color-mix(in srgb, var(--warning) 70%, transparent);
  }
  .track u {
    position: absolute;
    top: -4px;
    width: 2px;
    height: 14px;
    background: var(--success);
  }
  .v {
    font-size: 0.8125rem;
    text-align: right;
  }
  .v.out {
    color: var(--warning-text);
  }
  @container (max-width: 399px) {
    .wave {
      grid-template-columns: minmax(0, 1fr);
      gap: 2px;
    }
    .wave > div:first-child {
      display: flex;
      align-items: baseline;
      gap: 10px;
    }
  }
</style>
