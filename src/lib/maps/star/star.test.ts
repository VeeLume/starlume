import { describe, expect, it } from "vitest";
import { atlasOf, gap, gm, nearTo, nearestMarker, restName, shortName, way } from "./atlas";
import { EYE, LEAST, NEAR, around, aroundBody, between, hold, homed, inSight, onto, rimOf, settled, shift, under, wholeSystem } from "./camera";
import { MAP, atlas, node } from "./fixture";
import { flown, legsIn, type Mark, type Stop } from "./layers";
import { GROUP, LEAVE, SYSTEM, TRIP, ahead, below, beside, choose, focusOf, goal, groupOf, home, intoFrom, intoOf, listOf, next, pairOf, pickOnMap, upFrom } from "./nav";
import type { Service } from "$lib/bindings";
import { detailOf, offersOf, panelOf, search, tipOf, type Find } from "./panel";
import { gainOf, reliefOf } from "./relief";
import { inShort, offerOf, padsOf } from "./services";
import { sceneOf, tagsOf, type Wish } from "./scene";

const one = atlas.systems.get("One")!;
const size = { w: 800, h: 600 };
const at = (sel: string, more = {}) => ({ ...home("One"), sel, ...more });

describe("the way between places", () => {
  it("is straight inside a system and goes through the gateways between them", () => {
    expect(gap(atlas, node("Rock"), node("Ice"))).toBeCloseTo(Math.hypot(10, 40));
    const over = way(atlas, node("Rock"), node("Den"))!;
    expect(over.stops.map((n) => n.id)).toEqual(["Rock", "Gate", "Back", "Den"]);
    expect(over.gm).toBeCloseTo(Math.hypot(40, 2) + 6);
  });
  it("draws only the legs of the system that is open", () => {
    const stops = [node("Rock"), null, node("Den")];
    expect(legsIn(atlas, "One", stops).map((l) => l.map((n) => n.id))).toEqual([["Rock", "Gate"]]);
    expect(legsIn(atlas, "Two", stops).map((l) => l.map((n) => n.id))).toEqual([["Back", "Den"]]);
  });
  it("measures a trip's legs where the plan does not, and counts its jumps", () => {
    const stop = (id: string, gm: number | null = null): Stop & { crosses: boolean } => ({ node: node(id), name: id, what: "", gm, crosses: false });
    const trip = flown(atlas, [stop("Rock"), stop("Ice", 7), stop("Den"), { ...stop("Den"), node: null }]);
    expect(trip.jumps).toBe(1);
    expect(trip.stops.map((s) => s.gm === null)).toEqual([true, false, false, true]);
    expect(trip.stops[1].gm).toBe(7);
  });
});

describe("names and numbers", () => {
  it("calls a rest stop by its Lagrange point, and keeps the rest", () => {
    expect([shortName(node("Stop")), restName(node("Stop"))]).toEqual(["ROK L4", "ROK-L4 Long Name"]);
    expect([shortName(node("Den")), restName(node("Den"))]).toEqual(["Den", ""]);
  });
  it("writes distances in the unit that reads well", () => {
    expect([gm(41.6), gm(1.94), gm(0.0514), gm(0.0004)]).toEqual(["42 Gm", "1.9 Gm", "51,000 km", "400 km"]);
  });
  it("finds the nearest marker", () => {
    expect([nearestMarker([0, 0, 5]), nearestMarker([0.2, -3, 1]), nearestMarker([4, 0, -1])]).toEqual(["OM-1", "OM-4", "OM-5"]);
  });
});

describe("the camera", () => {
  it("keeps a held spot under the cursor", () => {
    const view = wholeSystem(one, size);
    const spot = under(view, 120, -80);
    const moved = hold({ ...view, s: view.s * 2 }, spot, [120, -80], [0, 0, 0], 85);
    const now = under(moved, 120, -80);
    expect(now[0]).toBeCloseTo(spot[0]);
    expect(now[1]).toBeCloseTo(spot[1]);
  });
  it("moves a globe with the cursor, but not out of the picture", () => {
    const view = aroundBody(one, node("Rock"), size, true);
    const put = (v: typeof view) => sceneOf({ ...wish(at("Rock", { globe: true })), view: v }).dots.find((d) => d.node.id === "Rock")!;
    const [a, b] = [put(view), put(shift(view, 30, 20, node("Rock").pos, 1))];
    expect(b.x - a.x).toBeCloseTo(30, 0);
    expect(b.y - a.y).toBeCloseTo(20, 0);
    const far = shift(view, 1e6, 0, node("Rock").pos, 0.001);
    expect(Math.hypot(...far.c.map((v, i) => v - node("Rock").pos[i]))).toBeCloseTo(0.001);
  });
  it("keeps a place of a globe where it is seen, zooming in on it", () => {
    const rock = node("Rock");
    const start = goal(atlas, at("Farm"), null, size);
    const seen = (view: typeof start) => sceneOf({ ...wish(at("Rock", { globe: true })), view }).project(node("Farm").pos);
    const close = onto(start, 3, node("Farm").pos, rock.pos, 1);
    expect(close.s).toBeCloseTo(start.s * 3);
    expect(seen(close).x).toBeCloseTo(seen(start).x, 0);
    expect(seen(close).y).toBeCloseTo(seen(start).y, 0);
    expect(homed({ ...close, s: start.s }, close.s, start.s, rock.pos).c).toEqual(rock.pos);
  });
  it("keeps what the cursor is at where it is, zooming in and out", () => {
    for (const id of ["Ice", "Gate"]) {
      let v = wholeSystem(one, size);
      const seen = (): [number, number] => {
        const q = sceneOf({ ...wish(home("One")), view: v }).project(node(id).pos);
        return [q.x - 400, 300 - q.y];
      };
      const [x, y] = seen();
      for (const k of [...Array(25).fill(1.17), ...Array(25).fill(1 / 1.17)]) {
        v = around(v, k, node(id).pos, seen());
        expect(Math.hypot(seen()[0] - x, seen()[1] - y)).toBeLessThan(0.01);
      }
      expect(v.s).toBeCloseTo(wholeSystem(one, size).s);
    }
  });
  it("brings the star back to the middle when all of the system is in sight", () => {
    const { s } = wholeSystem(one, size);
    const v = { ...wholeSystem(one, size), c: [10, 0, 0] as [number, number, number] };
    expect(settled({ ...v, s: s * 2 }, s * 3, s).c).toEqual([10, 0, 0]);
    expect(settled({ ...v, s: s * 0.85 }, s, s).c[0]).toBeCloseTo(5);
    expect(settled({ ...v, s: s * LEAST }, s * 0.85, s).c[0]).toBeCloseTo(0);
  });
  it("stays as close as it was while places of one body are picked", () => {
    const from = at("Farm");
    const close = { ...goal(atlas, from, null, size), s: 1e6 };
    expect(next(atlas, from, at("Mine"), close, size).s).toBe(1e6);
    expect(next(atlas, from, at("Ice"), close, size).s).not.toBe(1e6);
  });
});

describe("places another page asked for", () => {
  const set = (...ids: string[]) => ({ ...home("One"), group: groupOf(ids.map(node), "Pistol") });

  it("stays at the body all of them are at, else shows the system", () => {
    const [ground, all] = [set("Farm", "Mine"), set("Farm", "Stop")];
    expect(focusOf(atlas, ground)).toEqual({ body: node("Rock"), globe: true });
    expect(focusOf(atlas, all)).toBeNull();
    expect(goal(atlas, all, null, size)).toEqual(wholeSystem(one, size));
    expect(upFrom(atlas, all)).toEqual(home("One"));
    expect(upFrom(atlas, ground)).toEqual(at("Rock", { globe: true }));
  });
  it("lists them under what they are for, the nearest first", () => {
    const wants = { atlas, trip: null, kind: "" as const, sites: [], finds: [], services: () => [] };
    const near = panelOf({ ...wants, at: set("Farm", "Stop"), here: node("Stop") });
    expect([near.title, near.sub, near.figures[0].value]).toEqual(["Pistol", "In One", "2"]);
    expect(near.sections[0].rows.map((r) => [r.node.id, r.small])).toEqual([
      ["Stop", ""],
      ["Farm", "Rock"],
    ]);
    const unknown = panelOf({ ...wants, at: set("Mine", "Farm"), here: null });
    expect([unknown.sub, unknown.figures.length]).toEqual(["On Rock", 1]);
    expect(unknown.sections[0].rows.map((r) => r.node.id + r.value)).toEqual(["Farm", "Mine"]);
  });
  it("keeps the set while its places are looked through, and to one system", () => {
    const group = set("Farm", "Stop");
    expect(choose(atlas, group, node("Farm"), GROUP).group).toBe(group.group);
    expect(set("Farm", "Den").group?.nodes).toEqual([node("Farm")]);
    expect(groupOf([], "Pistol")).toBeNull();
  });
});

describe("moving around", () => {
  it("shows a planet among its moons, a moon and an outpost as a globe", () => {
    expect(focusOf(atlas, at("Rock"))).toEqual({ body: node("Rock"), globe: false });
    expect(focusOf(atlas, at("Pebble"))?.globe).toBe(true);
    expect(focusOf(atlas, at("Farm"))).toEqual({ body: node("Rock"), globe: true });
    expect(focusOf(atlas, at("Stop"))).toBeNull();
  });
  it("goes up one level at a time", () => {
    expect(upFrom(atlas, at("Rock", { globe: true }))).toEqual(at("Rock"));
    expect(upFrom(atlas, at("Pebble"))).toEqual(at("Rock"));
    expect(upFrom(atlas, at("Rock"))).toEqual(home("One"));
  });
  it("starts with the trip where there is one", () => {
    expect(listOf(atlas, home("One"), true)).toBe(TRIP);
    expect(listOf(atlas, home("One"), false)).toBe(SYSTEM);
    expect(listOf(atlas, at("Den", { list: TRIP }), true)).toBe(TRIP);
  });
  it("opens a row in its list and closes it again", () => {
    const open = choose(atlas, at("Rock", { globe: true }), node("Farm"), "Rock");
    expect(open).toMatchObject({ sel: "Farm", globe: true, list: "Rock" });
    expect(choose(atlas, open, node("Farm"), "Rock")).toMatchObject({ sel: "Rock", globe: true });
  });
  it("goes down to the surface when a picked planet is picked again", () => {
    expect(pickOnMap(atlas, at("Rock"), node("Rock"), false)).toEqual(at("Rock", { globe: true }));
    expect(pickOnMap(atlas, at("Pebble"), node("Pebble"), false)).toEqual(at("Pebble"));
  });
  it("shows a picked L1 together with its planet, and leaves that view with it", () => {
    const open = pickOnMap(atlas, at("Rock"), node("Near"), false);
    expect(open).toEqual(at("Near", { list: "Rock" }));
    expect(pairOf(atlas, open)?.id).toBe("Rock");
    const view = goal(atlas, open, null, size);
    const dots = sceneOf({ ...wish(open), view }).dots.filter((d) => ["Rock", "Near"].includes(d.node.id));
    expect(dots.map((d) => !d.out && d.x > 30 && d.x < 770)).toEqual([true, true]);
    expect(next(atlas, open, home("One"), view, size)).toEqual(wholeSystem(one, size));
    expect(pairOf(atlas, at("Near", { list: SYSTEM }))).toBeNull();
    expect(pairOf(atlas, at("Stop", { list: "Rock" }))).toBeNull();
  });
  it("is at a planet once it is zoomed in on, and does not fall out again", () => {
    const inn = goal(atlas, at("Rock"), null, size);
    const near = ahead(atlas, home("One"), inn, size)!;
    expect([near.planet.id, near.globe]).toEqual(["Rock", false]);
    expect(near.from).toBeLessThan(inn.s);
    expect(near.from).toBeGreaterThan(inn.s * LEAVE);
    expect(ahead(atlas, at("Rock"), inn, size)).toBeNull();
    const aside = { ...inn, c: [5, 0, 0] as [number, number, number] };
    expect(ahead(atlas, home("One"), aside, size)).toBeNull();
    expect(ahead(atlas, home("One"), aside, size, node("Pebble"))?.planet.id).toBe("Rock");
    expect(ahead(atlas, home("One"), { ...inn, c: node("Ice").pos }, size)).toMatchObject({ planet: { id: "Ice" }, globe: true });
  });
  it("zooms from a planet on to what the cursor is at, else down to its ground", () => {
    const down = (on: string | null, from = at("Rock")) => below(atlas, from, on ? node(on) : null);
    expect(down("Pebble")).toMatchObject({ sel: "Pebble", globe: false });
    expect(down(null)).toMatchObject({ sel: "Rock", globe: true });
    expect(down("Rock")).toEqual(down(null));
    expect(down("Town")).toMatchObject({ sel: "Town", globe: true });
    expect(down("Near")).toMatchObject({ sel: "Near", list: "Rock" });
    for (const end of [home("One"), at("Pebble"), at("Rock", { globe: true }), at("Ice")]) expect(down(null, end)).toBeNull();
  });
  it("hops through planets and through the moons of one", () => {
    expect(beside(one, node("Rock"))?.map((n) => n.id)).toEqual(["Ice", "Ice"]);
    expect(beside(one, node("Pebble"))).toBeNull();
  });
});

function wish(to: ReturnType<typeof at>, marks: [string, Mark[]][] = []): Wish {
  const view = goal(atlas, to, null, size);
  return { atlas, system: one, view, ...size, middle: [400, 300], sel: to.sel, kind: "", keep: null, marks: new Map(marks), legs: [], blocked: [], edge: [30, 30, 770, 570] };
}

describe("the picture", () => {
  it("shows planets and gateways from far, and what is at a planet only up close", () => {
    const ids = (to: ReturnType<typeof at>) => sceneOf(wish(to)).dots.map((d) => d.node.id);
    expect(ids(home("One")).sort()).toEqual(["Gate", "Ice", "Rock", "Stop"]);
    expect(ids(at("Rock"))).toEqual(expect.arrayContaining(["Rock", "Pebble", "Town", "Harbor"]));
    expect(ids(at("Rock"))).not.toContain("Farm");
    expect(ids(at("Rock", { globe: true }))).toContain("Farm");
  });
  it("docks a station in low orbit beside its planet's symbol", () => {
    const s = sceneOf(wish(at("Rock")));
    const [rock, harbor] = ["Rock", "Harbor"].map((id) => s.dots.find((d) => d.node.id === id)!);
    expect(Math.hypot(harbor.x - rock.x, harbor.y - rock.y)).toBeCloseTo(rock.r + 17);
    expect(s.docks.length).toBe(2);
  });
  it("hides what is behind a globe", () => {
    const south = { ...wish(at("Rock", { globe: true })) };
    south.view = { ...south.view, pitch: -90 };
    expect(sceneOf(south).dots.map((d) => d.node.id)).not.toContain("Farm");
  });
  it("leaves only the chosen kind of outpost", () => {
    const ids = sceneOf({ ...wish(at("Rock", { globe: true })), kind: "mining" }).dots.map((d) => d.node.id);
    expect(ids).toContain("Mine");
    expect(ids).not.toContain("Farm");
  });
  it("puts a mark on what stands for its place", () => {
    const { labels } = sceneOf(wish(home("One"), [["Farm", [{ layer: "trip", stop: 2 }]]]));
    const rock = labels.find((l) => l.id === "Rock")!;
    expect(rock.note).toBe("Farm");
    expect(rock.tags.map((t) => t.text)).toEqual(["2"]);
  });
  it("keeps L1 and its mark in sight on the way from the system to its planet", () => {
    const ore: [string, Mark[]][] = [["Near", [{ layer: "ore", share: 0.29 }]]];
    const far = sceneOf(wish(home("One"), ore));
    expect(far.labels.find((l) => l.id === "Rock")!.tags.map((t) => t.text)).toEqual(["29%"]);
    const [from, to] = [goal(atlas, home("One"), null, size), goal(atlas, at("Rock"), null, size)];
    for (const u of [0.1, 0.3, 0.5, 0.7, 0.9, 1]) {
      const s = sceneOf({ ...wish(at("Rock"), ore), view: between(from, to, u) });
      expect(s.labels.filter((l) => l.tags.length).length, `at ${u}`).toBe(1);
    }
    const near = sceneOf(wish(at("Rock"), ore));
    const pin = near.dots.find((d) => d.node.id === "Near")!;
    expect(pin.x === 30 || pin.x === 770 || pin.y === 30 || pin.y === 570).toBe(true);
    expect(near.labels.find((l) => l.id === "Near")).toMatchObject({ away: true, note: "1.0 Gm" });
    expect(near.dots.some((d) => d.node.id === "Stop")).toBe(false);
  });
  it("leaves a name on the side it was on while that is free", () => {
    const first = sceneOf(wish(at("Rock"))).labels.find((l) => l.id === "Pebble")!;
    const other = first.side === "b" ? "t" : "b";
    const next = sceneOf({ ...wish(at("Rock")), sides: new Map([["Pebble", other]]) }).labels.find((l) => l.id === "Pebble")!;
    expect(next.side).toBe(other);
  });
  it("puts tags where they cover no other place and no other tag", () => {
    const all = (list: string[]) => [...one.nodes.keys()].map((id): [string, Mark[]] => [id, list.map((icon) => ({ layer: "service", icon }))]);
    for (const [name, to] of [["system", home("One")], ["planet", at("Rock")], ["globe", at("Rock", { globe: true })]] as const) {
      const s = sceneOf(wish(to, all(["a", "b", "c"])));
      const tagged = s.labels.filter((l) => l.tags.length && !l.away);
      expect(tagged.length, name).toBeGreaterThan(1);
      for (const l of tagged) {
        const [x, y] = [l.x - l.half + l.badge[0], l.y - l.half + l.badge[1]];
        // Three symbols are 46 px wide.
        const clear = (a: number, b: number, c: number, d: number) => x >= c || x + 46 <= a || y >= d || y + 18 <= b;
        for (const o of tagged) {
          if (o === l) continue;
          if (o.layer > 1) expect(clear(o.x - 8, o.y - 8, o.x + 8, o.y + 8), `${name}: ${l.id} over ${o.id}`).toBe(true);
          const [ox, oy] = [o.x - o.half + o.badge[0], o.y - o.half + o.badge[1]];
          expect(clear(ox, oy, ox + 46, oy + 18), `${name}: ${l.id} over the tag of ${o.id}`).toBe(true);
        }
      }
    }
  });
  it("leaves tags on the corner they were at while that is free", () => {
    const marks: [string, Mark[]][] = [["Pebble", [{ layer: "service" }]]];
    const pebble = (corners?: Map<string, "bl">) => sceneOf({ ...wish(at("Rock"), marks), corners }).labels.find((l) => l.id === "Pebble")!;
    expect(pebble().corner).toBe("tr");
    expect(pebble(new Map([["Pebble", "bl"]])).corner).toBe("bl");
  });
  it("leaves L1 out of a globe's picture", () => {
    const ids = (to: ReturnType<typeof at>, marks: [string, Mark[]][]) => sceneOf(wish(to, marks)).dots.map((d) => d.node.id);
    const ore: [string, Mark[]][] = [["Near", [{ layer: "ore", share: 0.29 }]]];
    expect(ids(at("Rock", { globe: true }), ore)).not.toContain("Near");
    expect(ids(at("Pebble"), ore)).not.toContain("Near");
  });
  it("lays a globe under the places on it, so the pointer reaches them", () => {
    const labels = sceneOf(wish(at("Rock", { globe: true }), [["Rock", [{ layer: "ore", share: 0.3 }]]])).labels;
    const rock = labels.find((l) => l.id === "Rock")!;
    expect(labels.length).toBeGreaterThan(3);
    expect(labels.every((l) => l === rock || l.layer > rock.layer)).toBe(true);
  });
  it("keeps marks off a globe's middle that belong somewhere else", () => {
    const tags = (globe: boolean) => sceneOf(wish(at("Rock", { globe }), [["Near", [{ layer: "service" }]], ["Pebble", [{ layer: "service" }]]])).labels.find((l) => l.id === "Rock")!.tags;
    expect(tags(true)).toEqual([]);
  });
  it("draws no line from a moon to the ground", () => {
    const s = sceneOf(wish(at("Rock", { globe: true })));
    expect(s.drops.length).toBeLessThanOrEqual(1);
  });
  it("adds up a layer and keeps the best share", () => {
    const tags = tagsOf([{ layer: "items", count: 3 }, { layer: "items", count: 4 }, { layer: "ore", share: 0.1 }, { layer: "ore", share: 0.29 }, { layer: "service" }]);
    expect(tags.map((t) => t.text)).toEqual(["7", "29%", ""]);
    expect(tags[1].left).toBeGreaterThan(tags[0].left);
  });
  it("puts several services in one tag, with a number for what does not fit", () => {
    const tag = (...icons: string[]) => tagsOf(icons.map((icon) => ({ layer: "service", icon })))[0];
    expect([tag("a", "a").paths, tag("a", "a").text]).toEqual([["a"], "2"]);
    expect([tag("a", "b", "a").paths, tag("a", "b", "a").text]).toEqual([["a", "b"], ""]);
    expect([tag(..."abcdefg").paths?.length, tag(..."abcdefg").text]).toEqual([4, "+3"]);
  });
});

describe("services", () => {
  const about = { place: "Harbor", pads: ["S", "M", "L"], services: [], shops: [{ name: "Bay", sells: ["shipParts" as const, "shipWeapons" as const] }, { name: "Bar", sells: ["food" as const] }] };
  it("lists shops by what one goes there for, and once", () => {
    const o = offerOf(["clinic", "trade", "shipParts", "shipWeapons", "food"], about);
    expect(o.has).toEqual(["clinic", "trade"]);
    expect(o.shops).toEqual([
      { kind: "shipParts", names: ["Bay"] },
      { kind: "shipWeapons", names: ["Bay"] },
      { kind: "food", names: ["Bar"] },
    ]);
    expect(offerOf(["refinery"], null)).toEqual({ pads: "", has: ["refinery"], shops: [] });
  });
  it("keeps the small things off the card unless there is nothing else", () => {
    expect(inShort(["clinic", "clothing", "food"])).toEqual(["clinic"]);
    expect(inShort(["food"])).toEqual(["food"]);
  });
  it("names the pads by their range", () => {
    expect([padsOf(about), padsOf({ ...about, pads: ["M"] }), padsOf(null)]).toEqual(["S to L", "M", ""]);
  });
});

describe("going into a place", () => {
  it("leads around a station, and straight to the floor plan of what has no outside yet", () => {
    const into = (outside: boolean, maps: string[]) => intoOf({ ...node("Harbor"), outside, maps });
    expect([into(true, []), into(true, ["x"]), into(false, ["x"]), into(false, [])]).toEqual(["outside", "outside", "floors", null]);
  });
  it("comes before the zoom ends", () => {
    for (const [open, most] of [[1, 5], [0.6, 4000], [900, 5400]]) {
      expect(intoFrom(open, most, false)).toBeLessThan(open * 5);
      expect(intoFrom(open, most, true)).toBeLessThan(most);
      expect(intoFrom(open, most, true)).toBeGreaterThan(open);
    }
  });
});

describe("the panel", () => {
  const HAS: Record<string, Service[]> = { Town: ["refuel", "buyShips", "food"], Harbor: ["refuel", "cargo"], Near: ["refinery"] };
  const services = (n: { id: string }) => HAS[n.id] ?? [];
  const panel = (to: ReturnType<typeof at>, finds: Find[] = []) => panelOf({ atlas, at: to, here: null, trip: null, kind: "", finds, services });
  it("lists what a planet has, where one lands first", () => {
    const p = panel(at("Rock"));
    expect(p.sections.map((s) => [s.id, s.rows.map((r) => r.node.id)])).toEqual([
      ["towns", ["Town", "Harbor"]],
      ["moons", ["Pebble"]],
      ["stops", ["Near", "Stop"]],
    ]);
    expect(p.surface).toBe(true);
    expect(p.sections[0].rows.map((r) => r.has)).toEqual([["refuel", "buyShips"], ["refuel", "cargo"]]); // prettier-ignore
    expect(p.figures).toEqual([{ value: "2 h 30 min", label: "day length" }]);
  });
  it("lists outposts by kind at the surface", () => {
    const p = panel(at("Rock", { globe: true }));
    expect(p.kinds.map((k) => k.kind).sort()).toEqual(["camp", "mining"]);
    expect(p.surface).toBe(false);
  });
  it("counts a station of its own to the planet it lies beside", () => {
    const [s, ...more] = MAP.systems;
    const alone = { ...s.places.find((p) => p.id === "Near")!, id: "Alone", name: "Alone", point: null, around: null };
    const far = { ...alone, id: "Far", position: [-20, 0, 0] as [number, number, number] };
    const one = atlasOf({ ...MAP, systems: [{ ...s, places: [...s.places, alone, far] }, ...more] }).systems.get("One")!;
    expect(["Alone", "Far", "Near", "Stop", "Gate"].map((id) => nearTo(one, one.nodes.get(id)!)?.id)).toEqual(["Rock", undefined, "Rock", undefined, undefined]);
  });
  it("lists what the layers show around it, and where", () => {
    const trade: Find = { id: "trade", layer: "service", name: "Commodities", at: new Map(["Farm", "Near", "Stop", "Town", "Den"].map((id) => [id, ""])) };
    const found = (to: ReturnType<typeof at>) => panel(to, [trade]).found.map((f) => f.rows.map((r) => [r.node.id, r.small]));
    expect(found(at("Rock"))).toEqual([[["Town", ""], ["Near", ""], ["Farm", ""]]]); // prettier-ignore
    expect(found(at(""))).toEqual([[["Town", "Rock"], ["Near", "Rock"], ["Stop", ""], ["Farm", "Rock"]]]); // prettier-ignore
    expect(found(at("Pebble"))).toEqual([[]]);
  });
  it("says how far a place is only when it knows where you are", () => {
    expect(detailOf(atlas, node("Gate"), SYSTEM, null, 0).figures.map((f) => f.label)).toEqual(["from the star"]);
    expect(detailOf(atlas, node("Gate"), SYSTEM, node("Gate"), 0).figures[1].value).toBe("Here");
  });
  it("offers the way on: through a gateway, to the closest places", () => {
    expect(detailOf(atlas, node("Gate"), SYSTEM, null, 0).through?.id).toBe("Back");
    expect(detailOf(atlas, node("Farm"), "Rock", null, 0).near.map((n) => n.node.id)).toEqual(["Mine", "Town"]);
  });
  it("says in short what a place is, and where around a planet its marks are", () => {
    const facts = (n: { id: string }) => (n.id === "Near" ? [{ layer: "ore" as const, name: "Gold", small: "Rock finder", value: "29%" }] : []);
    const none = () => [];
    const rock = tipOf(atlas, node("Rock"), "Rock", [node("Near")], facts, none, 0);
    expect([rock.sub, rock.figures, rock.facts]).toEqual(["Planet", [], [{ layer: "ore", name: "Gold", small: "ROK L1", value: "29%" }]]);
    const near = tipOf(atlas, node("Near"), "Near", [node("Near")], facts, none, 0);
    expect([near.sub, near.figures[0].value, near.facts.map((f) => f.small)]).toEqual(["Station near Rock", "1.0 Gm", [""]]);
    expect(tipOf(atlas, node("Town"), "Town", [], facts, none, 0).sub).toBe("City on Rock");
    const many = (n: { id: string }) => Array.from({ length: 7 }, () => facts({ id: n.id === "Near" ? "Near" : "" })).flat();
    const busy = tipOf(atlas, node("Rock"), "Rock", [node("Near")], many, none, 0);
    expect([busy.facts.length, busy.more]).toEqual([4, 3]);
  });
  it("names up to three places with the same, and counts more", () => {
    const clinic = (n: { id: string }) => (n.id === "Rock" ? [] : [{ layer: "service" as const, name: "Clinic", small: "", value: "" }]);
    const where = (...ids: string[]) => tipOf(atlas, node("Rock"), "Rock", ids.map(node), clinic, () => [], 0).facts.map((f) => [f.name, f.small, f.value]);
    expect(where("Near", "Harbor")).toEqual([["Clinic", "Harbor, ROK L1", ""]]);
    expect(where("Near", "Harbor", "Farm", "Mine")).toEqual([["Clinic", "", "4 places"]]);
  });
  it("says of a planet what its cities and stations offer, else what is on the ground", () => {
    const tip = (id: string, has: typeof services) => tipOf(atlas, node(id), id, [], () => [], has, 0);
    expect(tip("Rock", services).offers).toEqual([
      { title: "Town and Harbor", of: ["refuel"] },
      { title: "Only Town", of: ["buyShips"] },
      { title: "Only Harbor", of: ["cargo"] },
    ]);
    expect(tip("Rock", services).kinds).toEqual([]);
    expect(tip("Rock", () => []).kinds.map((k) => k.kind)).toEqual(["camp", "mining"]);
    expect(tip("Town", services).offers).toEqual([{ title: "", of: ["refuel", "buyShips"] }]);
  });
  it("puts three places together by who has what", () => {
    const has = (name: string, ...of: Service[]) => ({ name, has: of });
    expect(offersOf([has("A", "refuel", "cargo"), has("B", "refuel", "cargo", "clinic"), has("C", "refuel")])).toEqual([
      { title: "A, B and C", of: ["refuel"] },
      { title: "A and B", of: ["cargo"] },
      { title: "Only B", of: ["clinic"] },
    ]);
    expect(offersOf([has("A"), has("B", "refuel")])).toEqual([{ title: "B", of: ["refuel"] }]);
  });
  it("finds places of every system, the best match first", () => {
    expect(search(atlas, "ro").map((n) => n.id)).toEqual(["Rock", "Near", "Stop"]);
    expect(search(atlas, "long name").map((n) => n.id)).toEqual(["Stop"]);
    expect(search(atlas, "r")).toEqual([]);
  });
});

describe("a globe's ground", () => {
  it("is read out of the bytes Rust packs", () => {
    const [wide, high] = [8, 4];
    const bytes = new ArrayBuffer(36 + wide * high * 2 + 4 * 2 * 4);
    new Uint32Array(bytes, 0, 4).set([wide, high, 4, 1]);
    new Float32Array(bytes, 16, 5).set([1000, -50, 150, -40, 100]);
    const heights = new Uint16Array(bytes, 36);
    new Uint8Array(bytes, 36 + wide * high * 2).set([50, 50, 50, 0]);
    heights[5] = 65535;
    const relief = reliefOf(bytes)!;
    expect(relief).toMatchObject({ wide, high, radius: 1000, floor: -50, ceiling: 150, usual: [-40, 100] });
    expect([relief.heights.length, relief.heights[5]]).toEqual([32, 65535]);
    expect([relief.tinted, relief.frozen, relief.tints.length, relief.tints[1]]).toEqual([4, true, 32, 50]);
    // Dark ground is shown brighter, up to a point.
    expect(relief.gain).toBeCloseTo(127.5 / 50);
    expect(gainOf(new Uint8Array([9, 9, 9, 0]))).toBe(2.6);
    expect(gainOf(new Uint8Array(0))).toBe(1);
    expect(reliefOf(new ArrayBuffer(0))).toBeNull();
  });
  it("counts how steep a body is by its own size", () => {
    const packed = (radius: number) => {
      const bytes = new ArrayBuffer(36 + 64 * 32 * 2);
      new Uint32Array(bytes, 0, 2).set([64, 32]);
      new Float32Array(bytes, 16, 5).set([radius, 0, 65535, 0, 1]);
      // Ten metres down with every row.
      new Uint16Array(bytes, 36).forEach((_, i, all) => (all[i] = 1000 - 10 * Math.floor(i / 64)));
      return reliefOf(bytes)!.steep;
    };
    expect(packed(1000)).toBeCloseTo(10 / ((Math.PI / 32) * 1000));
    expect(packed(2000)).toBeCloseTo(packed(1000) / 2);
  });
  it("ends where the line of sight grazes it", () => {
    const [ball, r]: [[number, number, number], number] = [[300, -200, 100], 900];
    const e = rimOf(ball, r);
    // The rim's lowest spot: just inside it the ball is hit, outside it is not.
    const hit = (x: number, y: number) => {
      const [a, b] = [x * x + y * y + EYE * EYE, (x - ball[0]) * x + (y - ball[1]) * y - ball[2] * EYE];
      return b * b - a * ((x - ball[0]) ** 2 + (y - ball[1]) ** 2 + ball[2] ** 2 - r * r) > 0;
    };
    expect([hit(e.x, e.y), hit(e.x + e.r * 0.98, e.y), hit(e.x + e.r * 1.03, e.y)]).toEqual([true, true, false]);
  });
  it("shows less than half of itself, and still its front past the eye", () => {
    const side = (r: number, deg: number) => inSight([0, 0, 0], [r * Math.cos((deg * Math.PI) / 180), 0, -r * Math.sin((deg * Math.PI) / 180)]);
    // The horizon of a ball half as big as the eye is far lies 30 degrees in.
    expect([side(EYE / 2, 29), side(EYE / 2, 31)]).toEqual([false, true]);
    expect(side(EYE * 1.4, 90)).toBe(true);
    expect(side(EYE * 1.4, -90)).toBe(false);
    expect(NEAR).toBeLessThan(EYE);
  });
});
