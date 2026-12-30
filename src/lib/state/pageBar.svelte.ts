// What the open page puts first in the bar its section's layout draws. The
// layout knows what holds for the whole section (when it was read, the build),
// the page knows its search: `BarLead` hands the one to the other.

import type { Snippet } from "svelte";

let lead = $state.raw<Snippet | null>(null);
/** Whose it is now. Not state: a page on its way out would read the value from
 *  before the change, its own, and take the next page's away. */
let owner: Snippet | null = null;

export const barLead = {
  get current(): Snippet | null {
    return lead;
  },
};

/** Returns the way to take it out again, which leaves a later page's alone. */
export function giveLead(snippet: Snippet): () => void {
  owner = lead = snippet;
  return () => {
    if (owner === snippet) owner = lead = null;
  };
}
