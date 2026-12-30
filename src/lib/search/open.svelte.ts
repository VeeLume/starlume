// Ctrl+K opens a record on its page, also when that page is on screen
// already: with its pane closed, its address may not even change. So the
// navigation says that something was asked for.

import { untrack } from "svelte";
import { goto } from "$app/navigation";
import { page } from "$app/state";

export const openAsked = (href: string) => goto(href, { state: { asked: true } });

/** For a page that opens what its address names: runs each time Ctrl+K asks. */
export function whenAsked(open: (address: URLSearchParams) => void): void {
  $effect(() => {
    if (page.state.asked) untrack(() => open(page.url.searchParams));
  });
}
