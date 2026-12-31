// The cards Home can show: the shell's own, then each enabled module's
// (registry order). Module cards come and go with their module (module
// rule 2); the arrangement is the user's (`layout.ts`).

import type { DashboardCard } from "@veelume/ui";
import type { HomeCard } from "$lib/modules/types";
import { moduleRegistry } from "$lib/modules/registry";
import { card as gameStatus } from "$lib/components/home/GameStatusCard.svelte";
import { card as news } from "$lib/components/home/NewsCard.svelte";

/** The shell's cards, always available, whatever modules are enabled. */
const shellCards: HomeCard[] = [
  { id: "game-status", title: "Game status", content: gameStatus, sizes: ["2x2", "4x2", "3x2", "2x1", "3x1", "4x1"] },
  { id: "news", title: "News", content: news, sizes: ["1x2", "2x2", "1x3", "2x1"] },
];

/** Rows of the usual size. */
const height = (c: HomeCard) => Number(c.sizes[0][2]);

export function homeCards(enabledModules: string[]): DashboardCard[] {
  const owned = (owner: string) => (c: HomeCard) => ({ ...c, key: `${owner}:${c.id}` });
  const shell = shellCards.map(owned("shell"));
  const modules = moduleRegistry
    .filter((d) => enabledModules.includes(d.id))
    .flatMap((d) => (d.homeCards ?? []).map(owned(d.id)))
    // The high ones first: the low ones then stand on each other beside them.
    .sort((a, b) => height(b) - height(a));
  return [...shell, ...modules].map(({ key, title, sizes, content }) => ({
    key,
    title,
    sizes,
    content,
    frameless: true,
  }));
}
