# Changelog

## [Unreleased]

## [0.10.1] - 2027-01-02

- **Fixed: a filter covered the whole page** in Contracts, Crafting and Items:
  once something was picked, opening that filter again hid everything else.
- **Fixed: the Session Log's overview was squashed** to a thin strip after the
  Overlay page had been open.

## [0.10.0] - 2027-01-01

Starlume gets a new look on every page, Ships rates and compares ships, the
map shows the real ground of planets and follows your ship, and the overlay
helps you land. It also fixes a memory leak on the Overlay page. Game data is
rebuilt once on the first start after updating.

- **Fixed: the Overlay page used more and more memory** while it was open with
  the game's telemetry on, up to tens of gigabytes, and the overlay froze.
- **A new look**: calmer colours, one column of pages on the left, the picked
  thing beside its list, and a title bar with the search. Each kind of thing
  has its colour. Settings, General has contrast, text size and motion.
- **Search**: Ctrl+K finds ships, items, contracts, places, blueprints, plans,
  ores and settings. Ctrl+F goes to the search of the page.
- **Ships**
  - Every ship is rated from 1 to 10 for alpha, dps, armour, shields, hull and
    speed, against ships of its class. 5 is typical. Click a column to sort.
  - Parts are rated as well. The part picker shows what the ship gains and
    where to get the part, and can list only what you own, can craft or can buy.
  - Targets shows which ships your guns can damage and how fast.
  - Check-up tries the parts you can get and says which to change first.
  - Compare sets up to four ships or loadouts side by side, drawn to scale.
- **Map**
  - Planets and moons show their real ground. Zoom from the globe down to an
    outpost in one motion, or to any other spot.
  - With the game's telemetry on, the map follows your ship, counts down a
    jump, shows how far your quantum fuel goes and where to refuel.
  - It marks places with a contract, a planned part or stored items, shows
    day and night, and leads to any spot on the ground you pick.
- **Overlay**
  - One page for everything it shows. Place the pieces on a picture of your
    own screen, for all ships or for one.
  - New, each with its own switch: the way to a target with height, braking and
    the way down, the stopping distance, thirst and hunger, and the warnings
    "Pull up" and "No air", which can be spoken.
  - The flight parts need the game's telemetry. They were worked out from
    recorded flights and are young, so keep an eye on the ground yourself.
- **Mining**
  - The calculator leads with the plan to crack the rock. Ores are coloured
    cubes, and two qualities of an ore are never mixed.
  - Loadouts says which swaps would crack more. Crew shows what your group
    cracks together and who would help the most.
- **Contracts** lists missions by the faction that gives them, with your rank.
  Standing is part of it. No rep yet counts as 0 rep, so the first missions of
  a faction show as open.
- **Crafting** says for each item what is missing: a material, a mission or a
  rank.
- **Items** can be narrowed to a kind, a shop or a kind of loot site. Mission
  ships can be found by the part you are after.
- **My Items** has one overview of all places, and compares a ship with its
  saved loadout by parts, so parts on swapped ports no longer count as missing.
- **Home**'s cards can be moved, hidden and resized.
- **Session Log** names where a quantum jump went instead of a number.
- **Fixed: where you are** on the map and in Plans is the last area you came
  into, not the last station you opened an inventory at.
- **Fixed: Mining promised too many clean cracks** in the weight chart and the
  class lists.

## [0.9.0] - 2026-12-27

Starlume gets two new pages, Items and Map, and shows which of your friends
are online. Game data is rebuilt once on the first start after updating.

- **Items**: every item in the game and each way to get it: shops, the
  player market, crafting, mission rewards and loot. Loot shows a picture of
  the box to look for, with the chance that one holds the item. A second tab
  lists the ships that missions spawn and the parts on them; whether the
  game lets you take those parts off is not checked. Any item can be planned
  or bookmarked.
- **Map**: Stanton, Pyro and Nyx, from the system down to the outposts on a
  moon, with your trip, your items, ores and services as layers: pick clinic,
  refinery, ship parts or several at once, and the panel beside the map lists
  who has them. Stations, cities and outposts list their services and shops,
  as players report them on UEX. Click a station, or zoom in on it, to look
  around it in 3D, with its hangars by size, landing pads and docking ports.
  From there, or straight from the map, you get to the floor plans of
  contested zones and some other places, 23 in all, with doors, cards and
  fuses. The maps are made from your game files and were not walked in the
  game, so some floors can be incomplete. The map button on an item's loot
  shows the places it drops at.
- **Friends** (opt-in): who of your in-game friends is online, on its own
  page, on Home and in the sidebar, and a notification for the friends you
  pick.
- **Session Log over time**: balance, time played, missions and income over
  7, 30 or 90 days or everything, and which ship, contract and session stand
  out. It keeps 1000 sessions instead of 100, and Home gets a Session card.
- **Session captures** are kept until they reach the size set in Settings,
  no longer only for the newest 100 sessions.
- **Rock finder**: By ore lists every place a rock spawns at.
- **Fixed: ores at Lagrange points on Star Citizen 5.0** name the point you
  can quantum to again, not a gas pocket the star map does not list.
- **Fixed: a hotfix nobody shipped** on Home's Game status when your build
  was newer than the one in the patch notes.
- **Fixed: a saved loadout whose ship left the game** shows as such in Plans.
- **Fixed: loot on Star Citizen 5.0**: 5.0 moved the rarity of loot, and
  Starlume ignored it, so Plans showed wrong drop chances and items that
  do not drop at a place.
- **Loot at its exact place**: Plans names the outpost, distribution center
  or station an item drops at instead of only the planet or moon, and counts
  every place it drops at.
- **Fixed: the MDC and the Ursa Medivac** were missing from Ships on 5.0.
- **Ships of their own**: the Golem OX, the Fortune and the Freelancer MAX,
  among others, are no longer listed as editions of another ship.
- **Insurance times and costs are gone** from Ships: the game no longer uses
  the figures its files hold.
- **Fixed: accelerations** follow the game's own rule now. 60 ships had no
  strafe at all, and others too much or too little.

## [0.8.1] - 2026-12-19

- **Fixed: your items on Star Citizen 5.0**: My Items, your stash and
  your inventories failed to refresh on 5.0 with "RBAC: access denied".
  5.0 removed the call Starlume used; it reads them another way now.

## [0.8.0] - 2026-12-19

Starlume reads Star Citizen 5.0, and gets an overlay over the game with a
mining layer. Game data is rebuilt once on the first start after updating,
and that rebuild now takes a little longer.

- **Live telemetry for 5.0**: 5.0 sends telemetry only with two lines in
  the channel's user.cfg, and asks for a passphrase it saves itself.
  Settings, Game data has a row per installed channel that adds the two
  lines and takes them out again, leaving your other settings alone.
  Starlume reads the passphrase from the game's profile. The status says
  when the stream is switched off or the passphrase doesn't fit. Restart
  the game after adding the lines.
- **The overlay**: one click-through window over the game, shown while the
  game is in front and gone when you tab out. Off until you turn it on,
  on the new Overlay page, where you pick each plate and the facts on it.
- **The mining layer**: in a ship with a mining laser it reads the scan
  panel and the charge arc from the screen and shows how to crack the rock
  with your loadout. The Golem at 2560x1440 is checked against the game.
  The MOLE, Hyun and Prospector and other screen sizes are read too but
  not checked, and the charge arc shows on the Golem only. The Overlay
  page says what is checked, so compare the plates with the game's own
  panel. Nothing is sent anywhere.
- **Mining's Overlay tab**: the rocks the overlay read, and what it needs
  to work.
- **Fixed: a remote turret's guns** count as the turret's in Ships, not
  the pilot's (the Idris).
- **Fixed: component grades in Text Patching** for class lines the game
  writes with a non-breaking space.
- **Fixed: memory after a minimized start**: game data loaded with no
  window shown is let go again, about 400 MB.
- **Known: session captures from before this version** read as empty. The
  files are kept, and a later version reads them again.

## [0.7.0] - 2026-11-24

Starlume gets Contracts, Plans finds the way to a blueprint or a rank, and
the Session Log can keep whole sessions. Game data is rebuilt once on the
first start after updating.

- **Contracts** — every mission in the game: its pay, the rep it gives, its
  blueprint pool and the odds, where it runs, the rank it needs on the
  faction's ladder and the missions that open it. Times are your own from
  the Session Log first, then CIG's. The Standing tab shows your reputation
  with each faction and the contracts you completed, read from your account
  when online features and its unofficial-API feature are allowed. Contracts
  replaces the Missions catalog page.
- **Plan and Bookmark on every page** — two icons at the end of a row on
  Ships, Crafting, Contracts, Standing and Mining: Plan to work on it now,
  Bookmark to keep it for later. Crafting's "want" marks become bookmarks.
- **Plans finds the way** — a blueprint to earn follows the path to its
  nearest mission, with the runs it takes: a pool gives one blueprint you
  lack each run that draws. A rank to reach says the time by rep per
  minute, an unlock step links every mission that can do it, and each
  mission step opens it in Contracts.
- **The Plans page** — the plan you focus on left (its next step, a note,
  what it needs), your plans right. Active, Bookmarks and Done each list
  their own; drag a plan to reorder, rename it in place.
- **A crafted part at a quality per stat** — in Ships' part picker, a
  crafted part takes a minimum quality for each stat its recipe moves:
  push Impact Force, leave Integrity at what you have. Every other part the
  picker lists is compared crafted at the same qualities, and picking one
  crafted keeps the picker open.
- **The recipe on one screen** — Crafting's recipe sheet keeps its header
  in place, with the variant and colourway in one picker.
- **Capture full sessions** — a new switch under Settings → Game data keeps
  everything the game reported during each session, every telemetry frame
  and its Game.log, compressed beside the session on this PC: about 1.5 MB
  an hour of play, within a space you set (500 MB to start). Off by
  default; nothing is sent anywhere.
- **The Session Log reads more** — ships you destroyed and ships you lost,
  injuries and med bed surgery, armistice zones and private property, ship
  services paid at the vehicle terminal. A past session can read its
  Game.log again with what this version understands. Where you are holds
  only until you leave: flying off to a mission site no longer shows the
  station you left.
- **The sidebar in groups** — what's going on (Home, News, Dev Tracker,
  Plans), the game tools (Ships, My Items, Crafting, Mining, Contracts),
  and what runs alongside the game (Session Log, Text Patching).
- **Fixed: account reads while the launcher was on PTU** — your standing,
  blueprints and items failed to refresh with "error decoding response
  body" when the RSI launcher last ran PTU.
- **Fixed: a mission you left ends** in the Session Log, and accepting the
  same mission twice is one mission.
- **Fixed: no aUEC estimate for event missions**, which showed absurd
  amounts.

## [0.6.0] - 2026-11-17

Starlume gets Crafting, Plans and a Session Log, Ships and Mining try a part
as crafted, and My Items opens on what you care about. Game data is rebuilt
once on the first start after updating.

- **Crafting** — every blueprint in the game, the ones you own and want
  marked. One field narrows the catalog by type, kind, weight or class, then
  by name. Armour is one row per set, with its colourways against its
  pieces; open a blueprint for its recipe: a quality per material, what the
  item comes out as, what you hold towards it and the missions that grant
  it. It reads your game install; which blueprints you own comes from your
  account when online features and its unofficial-API feature are allowed.
- **Plans** — set a goal, a saved loadout on its ship or an item crafted at
  a quality, and Plans lists what your inventory leaves open: parts to fit,
  buy, loot or craft, ore to mine and refine, missions that grant a
  blueprint. One materials list covers every plan. The next session picks a
  kind of work or one plan and lays out its stops in order, with distance
  and flying time; mining shows the rocks to scan and the SCU to mine.
  Mining figures assume a refinery gives back about half the ore.
- **Session Log** — each time you play becomes a timeline of shards,
  places, missions and purchases, with your aUEC balance at the start and
  now. It reads the game's own log and the game's telemetry on this PC,
  each an opt-in under Settings → Game data, which can also set up what the
  game needs to send its telemetry. Nothing is sent anywhere; past sessions
  stay on this computer.
- **My Items opens on your gear** — every place leads with what you crafted,
  your full armour sets and your kitted weapons. A place that holds nothing of
  its own lists the storages below it, biggest first.
- **One field in My Items** — the place, the kind and your search are words
  in one field above the list; Backspace steps back out. It replaces the
  breadcrumb, the Places button and the category bar.
- **Items as rows** — a kind lists one row per model, the variants you hold
  named in it, so about twice as much fits on a screen. Its filters stay in a
  rail beside the list.
- **Try a part as crafted** — in the part picker of Ships and Mining, a
  fitted part a blueprint makes can be set to crafted at a quality. The
  page's figures follow its recipe: power, cooling, shields, quantum speed
  and fuel, gun damage, and a mining head's laser power.
- **Each ship copy named** — a ship you own twice (a pledge and a rental)
  says which copy is which, on Ships and in My Items alike: "Saved" is what a
  claim restores, "Fitted now" what is on it. Each page links to the other.
- **Owned parts in the picker** — parts you bought or looted in game, loose
  in your own storage, count as owned; the row says where they are.
- **Ground vehicles and hover bikes** — Ships and the ship picker list them
  in a group of their own.
- **Pyro's rock quality** — Mining's odds for Pyro now include the
  system-wide quality the game applies there.
- **Fixed: text patching waited for a game that wasn't running** — the RSI
  launcher's new shader pre-compile starts the game binary in the
  background; Starlume no longer mistakes it for the game.
- **Fixed: patch notes for 4.10.3** — RSI changed its comm-link pages; the
  newest patch notes and comm-link videos show again.
- **Fixed: the Drake Marauder's power plants** — its two power plant ports
  accepted no power plant, not even the stock one; they take the S1 power
  plants again.
- **Fixed: power counted as the game counts it** — the power panel counts
  whole segments: the last free pip can be assigned (the Marauder held its
  16th back), and a minimum is one block, as on the game's power screen.
- **Fixed: the ship part picker reopens at once**, and Crafting's recipe
  sheet fits its sidebar.

## [0.5.0] - 2026-11-09

Your ship on Build is now a hologram of what is actually fitted. Game data is
rebuilt once on the first start after updating.

- **Ship holo** — on Build, your ship is now a hologram of what is actually
  fitted, read from your own game install. Drag to turn it; pointing at a
  part's card lights the part and turns it towards you. Click to expand the
  holo behind the ship's stats, where you can look from any angle and zoom.
  A switch on the card shows the ship's picture instead, and Settings → Modules
  turns the holo off altogether. A PTU ship is drawn from your PTU install.
- **Sharper ship pictures** — with online features on, a ship's picture comes
  from RSI's public ship store in full size the first time you show it.
- **Performance** — Settings → Performance shows how much memory Starlume is
  using right now.
- **Less waiting on game files** — applying a text patch and reading a mining
  scan no longer load the game archive's whole file list.

## [0.4.0] - 2026-11-08

Starlume gets a ships module: fit any ship and see what a swap does before you
buy it.

- **Ships** — every ship in one list, with search, career and sort. **Build**
  lays out a ship's parts around its power screen: every port, what it holds
  and what else fits, and how a swap or a pip changes damage, shields,
  signatures and quantum range. Click the ship's picture for the hull itself:
  role, crew, structure, armour, flight, quantum travel and where to buy or rent
  it. Save your own loadouts; with My Items on, your ships' insured and live loadouts
  are there too. It reads your game install. With the module on and online
  features on, it also reads RSI's public ship store for pictures and UEX's
  public price lists for player-reported shop and market prices.
- **Your data is safer** — a settings or data file Starlume can't read is now
  moved aside instead of being overwritten.
- **Credits** — Settings → About names where Starlume's data comes from, with
  links.

## [0.3.0] - 2026-10-19

Starlume gets a mining module, a new setup, and a short guide whenever an
update brings something new.

- **Mining** — will it crack? Type in a rock you scanned, or roll one from
  the Rock finder, and see it against your ship: how hard it is for a person
  at the throttle, how to fly it on a charge bar (where to keep the throttle,
  how wide the window is), and the gadget, modules or crew that close the
  gap. Drag the mass to see where your ship's limits are. The **Rock finder**
  lists where each rock spawns, by place or by ore, from the game's own spawn
  rules, with how your ship fares on each. **Loadouts** keeps your ships'
  setups, each measured on every rock you'd meet (an Everyday and a Reach
  score) or on one ore's, and opens any laser or module to compare the
  alternatives. **Crew** keeps your crew mates' loadouts to bring along as
  support. Mining reads your game install only; nothing goes online.
- **Setup, redone** — it runs in the app's own window, its steps listed on
  the left with Skip setup always in reach. Welcome shows what Starlume found
  (your installs, your launcher account, the game data being prepared);
  modules come before privacy, so Online & privacy asks only for the
  unofficial APIs the modules you picked use, with the consent on the page.
  Text Patching and the Dev Tracker set themselves up right after you pick
  them, and a new step covers the tray: starting with Windows, closing to
  the tray, notifications.
- **What's new** — after an update that brings a new module or changes
  something you set, a short guide opens once: turn the new module on where
  you read about it, allow what it needs, and see what changed. Later keeps
  it in the bell; Settings → About lists every release's guide and runs the
  setup again. While Starlume is in the tray, a Windows notification names
  the new module.
- **Settings → About** — the version, the update check and running setup
  again moved here from General.

## [0.2.0] - 2026-10-15

Starlume now keeps you up to date on the game, not only on your own things:
a News page, a Dev Tracker, and a Home that says what is going on. Everything
also got a new look.

- **Home** — a game status card for each installed channel: its version,
  whether its game data is ready, whether your build is current against the
  patch notes (a hotfix that shipped after them is named, with what it fixed),
  your text patch, and an **Open launcher** button. Beside it the newest
  comm-links, the dev tracker and My Items. Customize hides and orders the
  cards.
- **News** — the LIVE patch notes in short (highlights, fix count, build) with
  a link to the full article, the dev cycle as a timeline (PTU waves, release
  candidates, the LIVE release, hotfixes), the newest comm-links with their
  images (videos open on YouTube), and earlier releases.
- **Dev Tracker** *(opt-in)* — CIG staff posts from Spectrum, forums and chat,
  filtered down to game news: patches, PTU waves, maintenance, known issues. A
  reply shows the post it answers, a chat message the one it reacts to. Follow
  the staff you care about, and get a notification for game-ops posts (a
  server restart, a PTU wave, the HOTFIX channel opening). It reads Spectrum
  with your RSI launcher session, so it is an unofficial API and off until you
  enable it.
- **Text Patching** — one page that fits the window: your installs on the
  left with each patcher's settings in a line, the selected patcher's options
  and a preview of what it changes on the right.
- **My Items** — navigate by the path at the top (each step lists its
  neighbours; **Places** opens the whole tree), details open beside the cards
  only when you pick something, and a small place such as your hangar shows
  what its racks and cases hold on one page.
- **New look** — calmer colours with one accent for what you can click and a
  colour per channel (LIVE, PTU, HOTFIX) wherever channels show.
- **Settings → Online & privacy** — the game-services switch is now **Allow
  unofficial API calls**: one opt-in for every RSI/CIG service Starlume is not
  an official client of (CIG's game services, and RSI's Spectrum for the Dev
  Tracker). Your current choice and per-feature toggles carry over.

## [0.1.0] - 2026-10-15

The first release of Starlume, a Star Citizen companion for Windows. It reads
your game install and makes the game's own text more useful, and (if you opt
in) shows you where everything you own is.

- **Text Patching** — enriches Star Citizen's English text: blueprint rewards,
  cooldowns and crimestat risk in missions; size, tracking type and stats in
  weapon descriptions; class and grade on ship components; markers on illegal
  goods; shorter labels where the UI overlaps. Every patcher is optional, a
  preview pane shows the result, and Starlume re-patches by itself after a game
  update (waiting until the game is closed).
- **My Items** *(opt-in)* — every item and ship on your account: where it is by
  system, planet and station, what is fitted to which ship beside its saved and
  stock loadouts, armour sets, weapon attachments, crafted stats and resources
  by quality. It reads your inventory through CIG's game services, which are
  off by default (Settings → Online & privacy): not an official API, read-only,
  your own account only.
- **A light tray app** — close the window and Starlume drops to about 11 MB in
  the tray; it can start with Windows, and updates itself after asking.

Coming from a 0.0.x test build? This release only changes the version and the
documentation; your settings and data carry over.

## [0.0.4] - 2026-10-15

- **New look.** Starlume has its own icon: a violet ringed planet with a
  rose moon, replacing the placeholder carried over from Hearth, plus a
  matching tray icon. The app moves from warm amber to a neutral graphite
  background with violet as its accent.

## [0.0.3] - 2026-10-14

- **Lighter in the tray.** Starlume closes its window's web view a minute
  after you hide it to the tray, dropping from ~180 MB to ~11 MB of memory;
  reopening rebuilds it in about half a second, on the page you left. A
  minimized start (run at login) no longer creates a window until you open
  it.
- The update check no longer prompts again every time you reopen the window.

## [0.0.2] - 2026-10-14

First published test release: it exercises the install and auto-update path
ahead of v0.1.0. Expect rough edges. (0.0.1 was tagged but never published:
its release workflow lacked the permission to create the release.)

- **Text Patching** — patches Star Citizen's English text with readable
  mission details (the sc-langpatch patchers), and re-patches after a game
  update. A side pane previews the patched mission text.
- **My Items** — finds every item and ship you own: where it is (by system,
  planet and station), what it is fitted to, your armour sets, weapon kits,
  crafted stats, and your resources by quality. Opt-in: it reads your
  inventory through CIG's game services, which needs online mode plus the
  "Items & ships" (and, for saved loadouts, "Saved loadouts") features in
  Settings.
- **App** — tray app (close to tray, start minimized, run at login), first-run
  setup, notifications, and signed auto-updates. Game data is read from your
  Star Citizen install once per game build, in the background.
