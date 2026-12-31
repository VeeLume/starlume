// What the mining figures mean, said where one points at them. One place, so
// a figure is explained the same way on every page.
export const TIPS = {
  mass: "What the scanner shows. A heavier rock needs more power.",
  volume: "The volume of the whole rock, with the part that is not ore.",
  resistance: "How much of your power the rock swallows. Lower is easier.",
  instability: "How far each wave throws the charge. Lower is calmer.",
  window: "How much wider your lasers make the green part of the bar. Wider forgives more.",
  power: "What your heads put on the rock together, at full throttle.",
  clean: "Of 100 simulated tries, the ones that broke the rock without an overcharge.",
  overcharge: "Tries where the charge ran over the top. That costs ore and can hurt the ship.",
  time: "The middle one of those tries, from the first beam to the crack.",
  kept: "The ore left on average. An overcharge drops pieces and their ore.",
  heaviest: "The heaviest rock of this mix your ship still breaks.",
} as const;
