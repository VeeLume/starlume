// Friends — who of your in-game friends is online. Rust half:
// src-tauri/src/scfriends.rs (when to ask, what changed, notifications) over
// svc-dossier. The friends of Starlume's own server (ServerFriends.svelte)
// are unreleased and only share the page.

import { Users } from "lucide-svelte";
import type { ModuleDescriptor } from "../types";
import { scFriendsStore } from "$lib/state/scfriends.svelte";
import HomeCard from "./HomeCard.svelte";

export const friendsModule: ModuleDescriptor = {
  id: "friends",
  name: "Friends",
  description:
    "Who of your in-game friends is online, in the menu or in the universe, and a notification when someone you pick comes online.",
  pitch: [
    "Your in-game friends list, checked every few minutes while Starlume is open",
    "How many are online, in the sidebar and on Home",
    "A notification when a friend you pick comes online or goes offline",
  ],
  unofficial: [{ feature: "friends", required: true }],
  nav: [
    {
      href: "/friends",
      label: "Friends",
      icon: Users,
      section: "companion",
      badge: () => scFriendsStore.count || null,
    },
  ],
  homeCards: [
    {
      id: "online",
      title: "Friends",
      component: HomeCard,
      href: "/friends",
      badge: () => (scFriendsStore.count ? `${scFriendsStore.count} online` : null),
    },
  ],
};
