// For the layout of a section whose pages the sidebar lists: each page keeps
// its own search, and going from one to the other finds it as it was left. The
// sidebar links to the bare page. Leaving the section forgets them.

import { beforeNavigate, goto } from "$app/navigation";

export function keepSearch(): void {
  const left = new Map<string, string>();
  beforeNavigate(({ from, to, type, cancel }) => {
    if (from) left.set(from.url.pathname, location.search);
    const search = to && left.get(to.url.pathname);
    if (type !== "link" || !search || to.url.search || to.url.pathname === from?.url.pathname) return;
    cancel();
    void goto(to.url.pathname + search);
  });
}
