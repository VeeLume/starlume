//! The laser throttle readout ("NN%" over "LASER", under the charge arc).
//!
//! Its digits are the game's Audimat Mono, read from the user's own
//! `fonts_en.gfx` (as the scan panel's names are), rendered for every value
//! "0%".."100%". A reading finds the "%" in the readout's box, then scores
//! every value lined up on that "%" (all templates padded to one size,
//! right- and bottom-aligned, so a missing or extra digit shows as
//! unmatched ink). Ported from the 2026-10-17 prototype (tools/hud-ocr
//! series2.py), whose throttle series are the reference.
//!
//! The same place shows the HUD's other mode: in extraction mode the arc is
//! the CARGO gauge and the readout a rate, "N.NN" over "SCU/S". The label
//! under the value tells the two apart ([`ThrottleReader::read_hud`]), and
//! says where the value is: the box the traced arc gives for the readout
//! is only about right.

use svc_capture::gfxfont::Font;
use svc_capture::vision::{Gray, Scorer, Template};
use svc_capture::{Frame, Rect};

use super::Arc;

/// The readout's em size at the reference arc (557 px tall, 2560x1440),
/// the glow its text is drawn with and how much wider than the font it
/// reads: calibrated on the 2026-10-17 recordings (examples/throttle_calib:
/// the mean match 0.65 -> 0.84 against the font's own proportions).
pub const REF_PX: f32 = 31.0;
const BLUR: f32 = 0.7;
const STRETCH: f32 = 1.15;

/// The readout's face among the game's HUD fonts: of the two named
/// "Audimat Mono", the heavier (more ink in its digits), which is the one
/// the readout matches.
pub fn readout_font(movie: &[u8]) -> Option<Font> {
    let ink = |f: &Font| f.render("0123456789%", 32.0, 1.0).v.iter().sum::<f32>();
    svc_capture::gfxfont::parse_fonts(movie)
        .ok()?
        .into_iter()
        .filter(|f| f.name == "Audimat Mono")
        .max_by(|a, b| ink(a).total_cmp(&ink(b)))
}

/// One reading of the readout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Throttle {
    /// Percent, 0..100.
    pub value: u8,
    /// The best value's match (NCC).
    pub score: f32,
    /// How far ahead of the runner-up it is.
    pub margin: f32,
}

/// Which of its two gauges the mining HUD shows beside the arc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HudMode {
    /// The CHARGE LEVEL arc, the readout "NN%" over "LASER".
    Fracture,
    /// The CARGO arc in the same place, the readout "N.NN" over "SCU/S".
    Extraction,
    /// Neither label is legible (glare, a busy background, no HUD).
    Unknown,
}

impl HudMode {
    pub fn is_fracture(self) -> bool {
        self == Self::Fracture
    }

    pub fn is_extraction(self) -> bool {
        self == Self::Extraction
    }
}

/// One reading of the readout and its label ([`ThrottleReader::read_hud`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Readout {
    /// The mode its label names.
    pub mode: HudMode,
    /// The throttle as read; `None` in extraction mode (the readout is a
    /// rate then) and when no "%" is there.
    pub throttle: Option<Throttle>,
    /// The labels' best matches (NCC): "LASER" and "SCU/S".
    pub laser: f32,
    pub scu: f32,
    /// The mode's label's top-left in frame px: where the readout really
    /// is, which [`Arc::readout`] only knows to a few tens of px.
    pub label_at: Option<(f32, f32)>,
}

/// The label's em size against the value's, its width stretch and its
/// letter spacing (em; the HUD's layout data gives 0.058). Swept on the
/// 2026-12-09 playtest: sizes 0.64..0.72, stretches 1.05..1.25 and
/// spacings 0.03..0.09 match within 0.05 of each other along a ridge of
/// equal width; this one keeps the two labels furthest apart (the 5th
/// percentile of right label minus wrong label is 0.18 in both modes).
const LABEL_PX: f32 = 0.68;
const LABEL_STRETCH: f32 = 1.15;
const LABEL_TRACK: f32 = 0.058;
/// The font's units per em (svc-capture's gfxfont).
const EM: f32 = 20480.0;
/// A label names the mode from this match up, this far ahead of the other.
/// The wrong label matches up to 0.57 by itself (2026-12-09), the right one
/// 0.62 or more on a sharp frame.
const LABEL_MIN: f32 = 0.6;
const LABEL_LEAD: f32 = 0.1;
/// How far around [`Arc::readout`]'s box the readout is looked for, in px
/// of the reference arc. The box hangs on the traced arc's bottom end and
/// height, and a trace ends a little differently every time; the readout
/// also hangs nearer the arc or further from it with the head's position.
/// On the 2026-12-09 playtest the label sat from 20 px left to 23 px right
/// of its place in the box and from 27 px above to 36 px below it, and the
/// box alone held a whole "NN%" on 574 of 824 fracture frames.
const AROUND: (f32, f32) = (40.0, 36.0);
/// The charge track right of the separator, in reference px: nothing up to
/// its start is text, and on it the fill isn't. The label reaches into it
/// (the readout hangs nearer the arc from some head positions: "LASER"
/// began 18 px from the separator on 2026-12-09), so there only the fill's
/// yellow is left out: red less than this above green. The text's orange
/// keeps them 59 or more apart on a dark background, the fill 11 or less.
const TRACK: (f32, f32) = (5.0, 26.0);
const YELLOW: i32 = 30;
/// The "%" against the "LASER" under it, top-left to top-left, in px of
/// the reference arc (65.5..69.9 and -35.4..-31.7 on every frame of the
/// playtest), and how far around that it is looked for, in px.
const PCT_FROM_LABEL: (f32, f32) = (66.5, -33.2);
const PCT_SLACK: i64 = 6;
/// A window is scored for a shape only when it holds this share of the
/// shape's ink: on the usual dark background that leaves the text's own
/// rows.
const INKED: f32 = 0.4;

/// A shape to look for: its template and how much ink it holds.
struct Shape {
    t: Template,
    ink: f32,
}

impl Shape {
    fn new(g: &Gray) -> Option<Self> {
        Some(Self {
            t: Template::new(g)?,
            ink: g.v.iter().sum(),
        })
    }
}

/// An ink image's summed-area table: a window's ink in four lookups.
struct Sums {
    w: usize,
    v: Vec<f64>,
}

impl Sums {
    fn new(g: &Gray) -> Self {
        let w = g.w + 1;
        let mut v = vec![0.0f64; w * (g.h + 1)];
        for y in 0..g.h {
            let mut row = 0.0;
            for x in 0..g.w {
                row += g.v[y * g.w + x] as f64;
                v[(y + 1) * w + x + 1] = v[y * w + x + 1] + row;
            }
        }
        Self { w, v }
    }

    fn window(&self, x: usize, y: usize, w: usize, h: usize) -> f32 {
        let at = |x: usize, y: usize| self.v[y * self.w + x];
        (at(x + w, y + h) - at(x, y + h) - at(x + w, y) + at(x, y)) as f32
    }
}

/// The best match of `shape` in the scorer's image (score, x, y), over the
/// windows that hold enough ink for it.
fn find(scorer: &Scorer, sums: &Sums, shape: &Shape) -> Option<(f32, usize, usize)> {
    let img = scorer.image();
    let (w, h) = shape.t.size();
    if w > img.w || h > img.h {
        return None;
    }
    let need = INKED * shape.ink;
    let inked = |x: usize, y: usize| sums.window(x, y, w, h) >= need;
    let mut best: Option<(f32, usize, usize)> = None;
    for y in 0..=img.h - h {
        let mut xs = 0..=img.w - w;
        let (Some(lo), Some(hi)) = (xs.find(|&x| inked(x, y)), xs.rfind(|&x| inked(x, y))) else {
            continue;
        };
        let (y0, y1) = (y as i64, y as i64 + 1);
        if let Some(b) = scorer.best(&shape.t, lo as i64..hi as i64 + 1, y0..y1, 0.0)
            && best.is_none_or(|a| b.0 > a.0)
        {
            best = Some(b);
        }
    }
    best
}

/// The rendered values, ready to read readouts with.
pub struct ThrottleReader {
    pct: Shape,
    pct_size: (usize, usize),
    /// Every value "0%".."100%", padded to one size.
    values: Vec<Template>,
    size: (usize, usize),
    px: f32,
    /// The readout's label in each mode: "LASER" and "SCU/S".
    laser: Shape,
    scu: Shape,
}

/// How the readout's text is drawn: em size, glow blur, width stretch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub px: f32,
    pub blur: f32,
    pub stretch: f32,
}

fn render(font: &Font, text: &str, look: Look) -> Gray {
    font.render(text, look.px, look.stretch)
        .blur(look.blur)
        .padded(2)
}

/// The label's font and look beside a value drawn with `look`: smaller,
/// and letter-spaced as the HUD's layout sets it.
fn label_look(font: &Font, look: Look) -> (Font, Look) {
    let mut spaced = font.clone();
    for g in spaced.glyphs.values_mut() {
        g.advance += LABEL_TRACK * EM;
    }
    let label = Look {
        px: look.px * LABEL_PX,
        blur: look.blur,
        stretch: LABEL_STRETCH,
    };
    (spaced, label)
}

/// `t` padded on the left and top to `w` x `h` (right- and bottom-aligned).
fn pad_to(t: &Gray, w: usize, h: usize) -> Gray {
    let mut out = Gray::new(w, h);
    let (ox, oy) = (w - t.w, h - t.h);
    for y in 0..t.h {
        out.v[(oy + y) * w + ox..(oy + y) * w + ox + t.w]
            .copy_from_slice(&t.v[y * t.w..(y + 1) * t.w]);
    }
    out
}

/// The readout's ink: orange text (red well above blue, grey rock and snow
/// are neutral) and bright (warm sandy rock is much darker).
fn ink(frame: &Frame, r: Rect) -> Gray {
    let mut g = Gray::new(r.w as usize, r.h as usize);
    for y in 0..r.h {
        for x in 0..r.w {
            let (px, py) = (r.x + x, r.y + y);
            if px >= frame.width() || py >= frame.height() {
                continue;
            }
            let p = frame.get_pixel(px, py).0;
            let (red, blue) = (p[0] as f32, p[2] as f32);
            let v = ((red - blue - 40.0) / 80.0).clamp(0.0, 1.0)
                * ((red - 200.0) / 40.0).clamp(0.0, 1.0);
            g.v[(y * r.w + x) as usize] = v;
        }
    }
    g
}

impl ThrottleReader {
    /// Render the values in `font` (the game's Audimat Mono) at `px` em
    /// size: [`REF_PX`] scaled by the arc's size against the reference.
    pub fn new(font: &Font, px: f32) -> Option<Self> {
        Self::with_look(
            font,
            Look {
                px,
                blur: BLUR,
                stretch: STRETCH,
            },
        )
    }

    /// [`ThrottleReader::new`] with every rendering choice given.
    pub fn with_look(font: &Font, look: Look) -> Option<Self> {
        let pct_g = render(font, "%", look);
        let raw: Vec<Gray> = (0..=100)
            .map(|v| render(font, &format!("{v}%"), look))
            .collect();
        let w = raw.iter().map(|t| t.w).max()?;
        let h = raw.iter().map(|t| t.h).max()?;
        let values = raw
            .iter()
            .map(|t| Template::new(&pad_to(t, w, h)))
            .collect::<Option<Vec<_>>>()?;
        let (spaced, label) = label_look(font, look);
        Some(Self {
            pct_size: (pct_g.w, pct_g.h),
            pct: Shape::new(&pct_g)?,
            values,
            size: (w, h),
            px: look.px,
            laser: Shape::new(&render(&spaced, "LASER", label))?,
            scu: Shape::new(&render(&spaced, "SCU/S", label))?,
        })
    }

    /// The em size the values were rendered at.
    pub fn px(&self) -> f32 {
        self.px
    }

    /// Read the readout in `frame` within `bx` (left, top, right, bottom;
    /// [`super::Arc::readout`]). `None` when no "%" is there.
    pub fn read(&self, frame: &Frame, bx: (f32, f32, f32, f32)) -> Option<Throttle> {
        let (l, t, r, b) = bx;
        let x0 = (l - 6.0).max(0.0) as u32;
        let y0 = (t - 4.0).max(0.0) as u32;
        let area = Rect {
            x: x0,
            y: y0,
            w: (r + 6.0) as u32 - x0,
            h: (b + 4.0) as u32 - y0,
        };
        let img = ink(frame, area);
        let scorer = Scorer::new(&img);
        let pct = scorer.best(&self.pct.t, 0..i64::MAX, 0..i64::MAX, 0.0)?;
        Some(self.value(&scorer, pct))
    }

    /// The value in the scorer's image, given its "%" (score, x, y): every
    /// value lined up on it.
    fn value(&self, scorer: &Scorer, pct: (f32, usize, usize)) -> Throttle {
        let (_, px, py) = pct;
        let right = (px + self.pct_size.0) as i64;
        let bottom = (py + self.pct_size.1) as i64;
        let (w, h) = (self.size.0 as i64, self.size.1 as i64);
        let (x, y) = (right - w, bottom - h);
        let mut scores: Vec<(f32, u8)> = self
            .values
            .iter()
            .enumerate()
            .map(|(v, t)| {
                let s = scorer
                    .best(t, x - 1..x + 2, y - 2..y + 3, 0.0)
                    .map_or(-1.0, |b| b.0);
                (s, v as u8)
            })
            .collect();
        scores.sort_by(|a, b| b.0.total_cmp(&a.0));
        let (score, value) = scores[0];
        Throttle {
            value,
            score,
            margin: score - scores[1].0,
        }
    }

    /// Read the readout beside `arc` in a frame with `shift`
    /// ([`super::Charge::shift`]): which mode its label names, and the
    /// throttle in fracture mode.
    ///
    /// The label is looked for around the box [`Arc::readout`] gives, the
    /// charge fill left out; "LASER" then says where the "%" is. Without a
    /// legible label the mode is unknown and the best "%" around stands in
    /// (a value that reads without its label is still the throttle).
    pub fn read_hud(&self, frame: &Frame, arc: &Arc, shift: (i32, i32)) -> Readout {
        let mut out = Readout {
            mode: HudMode::Unknown,
            throttle: None,
            laser: 0.0,
            scu: 0.0,
            label_at: None,
        };
        let k = arc.scale();
        let (l, t, r, b) = arc.readout(shift);
        let (mx, my) = (AROUND.0 * k, AROUND.1 * k);
        let x0 = (l - mx).max(0.0) as u32;
        let y0 = (t - my).max(0.0) as u32;
        let x1 = ((r + mx).max(0.0) as u32).min(frame.width());
        let y1 = ((b + my).max(0.0) as u32).min(frame.height());
        if x1 <= x0 || y1 <= y0 {
            return out;
        }
        let area = Rect {
            x: x0,
            y: y0,
            w: x1 - x0,
            h: y1 - y0,
        };
        let mut img = ink(frame, area);
        for y in 0..area.h {
            let Some(x) = arc.x_at((area.y + y) as i32, shift) else {
                continue;
            };
            let col = |v: f32| {
                ((x + v * k).ceil() as i64 - area.x as i64).clamp(0, area.w as i64) as usize
            };
            let row = (y * area.w) as usize;
            let (a, b) = (col(TRACK.0), col(TRACK.1));
            img.v[row..row + a].fill(0.0);
            for i in a..b {
                let p = frame.get_pixel(area.x + i as u32, area.y + y).0;
                if (p[0] as i32 - p[1] as i32) < YELLOW {
                    img.v[row + i] = 0.0;
                }
            }
        }
        let scorer = Scorer::new(&img);
        let sums = Sums::new(&img);
        let laser = find(&scorer, &sums, &self.laser);
        let scu = find(&scorer, &sums, &self.scu);
        out.laser = laser.map_or(0.0, |m| m.0);
        out.scu = scu.map_or(0.0, |m| m.0);
        let named = |a: f32, b: f32| a >= LABEL_MIN && a - b >= LABEL_LEAD;
        let at = |m: (f32, usize, usize)| {
            (
                (area.x as usize + m.1) as f32,
                (area.y as usize + m.2) as f32,
            )
        };
        if let Some(m) = scu.filter(|_| named(out.scu, out.laser)) {
            out.mode = HudMode::Extraction;
            out.label_at = Some(at(m));
            return out;
        }
        let pct = match laser.filter(|_| named(out.laser, out.scu)) {
            Some(m) => {
                out.mode = HudMode::Fracture;
                out.label_at = Some(at(m));
                let x = m.1 as i64 + (PCT_FROM_LABEL.0 * k).round() as i64;
                let y = m.2 as i64 + (PCT_FROM_LABEL.1 * k).round() as i64;
                let around = |v: i64| v - PCT_SLACK..v + PCT_SLACK + 1;
                scorer.best(&self.pct.t, around(x), around(y), 0.0)
            }
            None => find(&scorer, &sums, &self.pct),
        };
        out.throttle = pct.map(|p| self.value(&scorer, p));
        out
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use svc_capture::gfxfont::Glyph;

    use super::*;

    /// A font of 3x5-cell block glyphs for the readout's characters: the
    /// reader only needs shapes that differ, as the game's do.
    fn toy_font() -> Font {
        const CELL: f32 = 3000.0;
        let shapes: [(char, [u8; 5]); 20] = [
            ('0', [7, 5, 5, 5, 7]),
            ('1', [2, 6, 2, 2, 7]),
            ('2', [7, 1, 7, 4, 7]),
            ('3', [7, 1, 7, 1, 7]),
            ('4', [5, 5, 7, 1, 1]),
            ('5', [7, 4, 7, 1, 7]),
            ('6', [7, 4, 7, 5, 7]),
            ('7', [7, 1, 2, 2, 2]),
            ('8', [7, 5, 7, 5, 7]),
            ('9', [7, 5, 7, 1, 7]),
            ('%', [5, 1, 2, 4, 5]),
            ('.', [0, 0, 0, 0, 2]),
            ('/', [1, 1, 2, 4, 4]),
            ('L', [4, 4, 4, 4, 7]),
            ('A', [2, 5, 7, 5, 5]),
            ('S', [3, 4, 2, 1, 6]),
            ('E', [7, 4, 6, 4, 7]),
            ('R', [6, 5, 6, 5, 5]),
            ('C', [3, 4, 4, 4, 3]),
            ('U', [5, 5, 5, 5, 7]),
        ];
        let glyphs = shapes
            .into_iter()
            .map(|(ch, rows)| {
                let mut contours = Vec::new();
                for (r, bits) in rows.into_iter().enumerate() {
                    for c in 0..3 {
                        if bits & (4 >> c) != 0 {
                            let (x, y) = (c as f32 * CELL, (r as f32 - 5.0) * CELL);
                            contours.push(vec![
                                (x, y),
                                (x + CELL, y),
                                (x + CELL, y + CELL),
                                (x, y + CELL),
                            ]);
                        }
                    }
                }
                let glyph = Glyph {
                    contours,
                    advance: 4.0 * CELL,
                };
                (ch, glyph)
            })
            .collect();
        Font {
            name: "toy".into(),
            ascent: 16000.0,
            descent: 4000.0,
            glyphs,
            kerning: HashMap::new(),
        }
    }

    const BACK: [u8; 3] = [18, 20, 24];
    const ORANGE: [u8; 3] = [255, 170, 60];

    /// `g` painted in orange with its top-left at (x, y).
    fn paint(img: &mut image::RgbaImage, g: &Gray, x: i32, y: i32) {
        for gy in 0..g.h {
            for gx in 0..g.w {
                let v = g.v[gy * g.w + gx];
                let mix =
                    |c: usize| (BACK[c] as f32 + v * (ORANGE[c] as f32 - BACK[c] as f32)) as u8;
                img.put_pixel(
                    (x + gx as i32) as u32,
                    (y + gy as i32) as u32,
                    image::Rgba([mix(0), mix(1), mix(2), 255]),
                );
            }
        }
    }

    /// A frame with an arc (its track filled past the readout's height) and
    /// a readout `off` px from its place in the arc's box: the frame, the
    /// arc traced on it, the reader and where the label is.
    fn hud(value: &str, label: &str, off: (i32, i32)) -> (Frame, Arc, ThrottleReader, (i32, i32)) {
        let back = image::Rgba([BACK[0], BACK[1], BACK[2], 255]);
        let mut img = image::RgbaImage::from_pixel(2560, 1440, back);
        let sep = |y: f32| 1712.0 - 120.0 * ((y - 814.0) / 280.0).powi(2);
        for y in 534..=1094 {
            let x = sep(y as f32).round() as u32;
            for dx in 0..3 {
                img.put_pixel(x + dx - 1, y, image::Rgba([240, 150, 60, 255]));
            }
        }
        let arc = Arc::trace(&Frame(img.clone()), 600, 1560, 1700).expect("traced");
        for y in 800..=1094 {
            let x = sep(y as f32).round() as u32;
            for dx in 5..14 {
                img.put_pixel(x + dx, y, image::Rgba([230, 235, 60, 255]));
            }
        }
        let font = toy_font();
        let look = Look {
            px: REF_PX * arc.scale(),
            blur: BLUR,
            stretch: STRETCH,
        };
        let reader = ThrottleReader::with_look(&font, look).expect("rendered");
        let (l, t, _, _) = arc.readout((0, 0));
        let at = (l as i32 + 13 + off.0, t as i32 + 34 + off.1);
        let (spaced, label_look) = label_look(&font, look);
        paint(&mut img, &render(&spaced, label, label_look), at.0, at.1);
        // the value right-aligned over the label, ending where a "%" would
        let v = render(&font, value, look);
        let pct = render(&font, "%", look);
        let k = arc.scale();
        let right = at.0 + (PCT_FROM_LABEL.0 * k) as i32 + pct.w as i32;
        let top = at.1 + (PCT_FROM_LABEL.1 * k) as i32;
        paint(&mut img, &v, right - v.w as i32, top);
        (Frame(img), arc, reader, at)
    }

    #[test]
    fn the_label_names_the_mode_and_finds_the_value() {
        for off in [(0, 0), (30, 32), (-18, -24)] {
            let (frame, arc, reader, at) = hud("57%", "LASER", off);
            let r = reader.read_hud(&frame, &arc, (0, 0));
            assert_eq!(r.mode, HudMode::Fracture, "{off:?}: {r:?}");
            let t = r.throttle.expect("a value");
            assert_eq!(t.value, 57, "{off:?}: {r:?}");
            assert!(t.score > 0.8, "{off:?}: {r:?}");
            let (x, y) = r.label_at.expect("the label's place");
            assert!(
                (x - at.0 as f32).abs() <= 1.0 && (y - at.1 as f32).abs() <= 1.0,
                "{off:?}: label at {x}, {y}, drawn at {at:?}"
            );
        }
    }

    #[test]
    fn a_rate_over_scu_is_extraction_mode_without_a_throttle() {
        for (value, off) in [("0.00", (0, 0)), ("0.13", (22, -15))] {
            let (frame, arc, reader, _) = hud(value, "SCU/S", off);
            let r = reader.read_hud(&frame, &arc, (0, 0));
            assert_eq!(r.mode, HudMode::Extraction, "{value}: {r:?}");
            assert_eq!(r.throttle, None);
        }
    }

    #[test]
    fn a_hidden_label_is_unknown_not_the_other_mode() {
        // glare over the label: the value still reads, the mode doesn't
        let (mut frame, arc, reader, at) = hud("20%", "LASER", (0, 0));
        for y in at.1 - 3..at.1 + 22 {
            for x in at.0 - 6..at.0 + 110 {
                frame
                    .0
                    .put_pixel(x as u32, y as u32, image::Rgba([250, 250, 250, 255]));
            }
        }
        let r = reader.read_hud(&frame, &arc, (0, 0));
        assert_eq!(r.mode, HudMode::Unknown, "{r:?}");
        assert_eq!(r.throttle.map(|t| t.value), Some(20), "{r:?}");
        // no readout at all
        let (mut frame, arc, reader, _) = hud("20%", "LASER", (0, 0));
        let (l, t, r, b) = arc.readout((0, 0));
        let back = image::Rgba([BACK[0], BACK[1], BACK[2], 255]);
        for y in t as u32 - 40..b as u32 + 40 {
            for x in l as u32..r as u32 + 60 {
                frame.0.put_pixel(x, y, back);
            }
        }
        let r = reader.read_hud(&frame, &arc, (0, 0));
        assert_eq!((r.mode, r.throttle), (HudMode::Unknown, None), "{r:?}");
    }

    #[test]
    fn window_sums_add_up() {
        let mut g = Gray::new(5, 4);
        for (i, v) in g.v.iter_mut().enumerate() {
            *v = i as f32;
        }
        let s = Sums::new(&g);
        assert_eq!(s.window(0, 0, 5, 4), (0..20).sum::<i32>() as f32);
        assert_eq!(s.window(1, 2, 2, 2), 11.0 + 12.0 + 16.0 + 17.0);
    }
}
