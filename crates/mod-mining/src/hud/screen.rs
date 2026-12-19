//! The scan panel read by sc-screenscan: the HUD placed from the game's own
//! layout data (no learned crops), read in the game's own fonts, and every
//! value voted over the frames a rock is shown on. A value is taken once
//! it has settled; a frame read wrong only delays that.
//!
//! What it needs comes in from outside (module rule 1): the HUD's layout
//! (svc-data cooks and keeps it), the game's font movie and its alias map,
//! the active localisation, and the catalog. Fonts and their renderings
//! stay in memory: nothing font-derived is ever written anywhere.
//!
//! [`Screen`] turns the session's updates into the [`ScanReading`] the overlay
//! already takes: the values as voted, unsure until settled, the model's
//! word on them ([`RockModel`], Starlume's model through sc-screenscan's
//! [`Model`] hook), and where the panel is ([`PanelSpot`], which the charge
//! arc is traced from).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use sc_screenscan::check::model::{hidden, reach};
use sc_screenscan::check::{
    Agreement, Model, ModelRow, ModelVerdict, PanelState, Prediction, RockView, Settled, Span,
    check_model,
};
use sc_screenscan::locate::{Card, Located};
use sc_screenscan::read::font::Fonts;
use sc_screenscan::read::image::Frame as ScreenFrame;
use sc_screenscan::read::register::{Registration, texts_in};
use sc_screenscan::read::scan::{self, Names, ScanRead, ScanReader, keys};
use sc_screenscan::session::{Event, Panel, Session};
use sc_screenscan::{Body, EyeFrom, Hud, Mining, OnScreen, View, eye_correction};
use svc_data::LocaleMap;

use super::check::Basis;
use super::names::{inert_name, ore_names};
use super::{PanelSpot, ScanReading, ScanRow};
use crate::catalog::Catalog;
use crate::solve::{EntryInput, LoadoutInput, RockInput, scanner_values};

/// The ship whose HUD is read when nothing names another: the Golem's is
/// the one measured. svc-data cooks the layouts of
/// `svc_data::hud::MINING_HUD_SHIPS`; the reader reads with the one it is
/// given.
pub const SHIP: &str = svc_data::hud::MINING_HUD_SHIP;

/// The vertical field of view the HUD is placed at by default, degrees,
/// with the data's eye as it is. Set by hand for the Golem at 2560x1440:
/// the registration absorbs a wrong one, and at 65 the 2026-12-09
/// recording registers at a median scale of 0.997. The player's own view
/// ([`ScanView::Player`]) places it as the game draws it, but the reader
/// is still tuned to this stand-in.
pub const FOV: f32 = 65.0;

/// The debug switch for the view the HUD is placed at: `player` for the
/// player's own ([`ScanView::Player`]), anything else the stand-in.
pub const VIEW_ENV: &str = "STARLUME_SCAN_VIEW";

/// The view the HUD is placed at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScanView {
    /// [`FOV`], the data's eye uncorrected: the default.
    Stand,
    /// The player's: the FOV the game renders their slider setting at in
    /// the pilot seat, and the ship's measured eye correction.
    Player { fov: f32, eye_correction: f32 },
}

impl ScanView {
    /// Whether [`VIEW_ENV`] asks for the player's view.
    pub fn player_wanted() -> bool {
        std::env::var(VIEW_ENV).is_ok_and(|v| v.eq_ignore_ascii_case("player"))
    }

    fn fov(self) -> f32 {
        match self {
            Self::Stand => FOV,
            Self::Player { fov, .. } => fov,
        }
    }

    fn eye_correction(self) -> f32 {
        match self {
            Self::Stand => 0.0,
            Self::Player { eye_correction, .. } => eye_correction,
        }
    }
}

/// The old reader's panel spot from the MASS label's pose: its offset
/// from the label's data rect, in reference px (the old spot is the top
/// left of the label's ink, the rect's line box starts above it), and its
/// scale against the pose's at the reference height (1440 px). Medians
/// over the 523 upright frames of the 2026-12-09 recording both readers
/// found the panel on (`examples/screen_replay`): the arc traced from
/// either spot is the same there.
const SPOT_DX: f32 = 1.5;
const SPOT_DY: f32 = 5.7;
const SPOT_SCALE: f32 = 1.003;
const REF_HEIGHT: f32 = 1440.0;
/// A tilt under this, degrees, is an upright panel: the charge arc is
/// traced on upright panels only.
const UPRIGHT: f32 = 2.0;

/// The frame the panel is judged on: the stand-in at the reference size.
const REF_SIZE: [f32; 2] = [2560.0, 1440.0];

/// What the reader is built from, once per worker.
pub struct Inputs {
    hud: Hud,
    view: ScanView,
    fonts: Fonts,
    texts: HashMap<String, String>,
    names: Names,
    vocab: Vocab,
}

/// The names the panel shows, as Starlume knows them.
#[derive(Debug, Clone, Default)]
pub struct Vocab {
    /// A name as the panel shows it → the catalog's element id.
    pub ids: HashMap<String, String>,
    /// The row that is no ore, as the panel shows it.
    pub inert: Option<String>,
}

impl Inputs {
    /// `movie`: the game's HUD font movie (`fonts_en.gfx`); `font_config`
    /// its alias map (`FontConfig.xml`); `locale` the localisation the game
    /// shows.
    pub fn new(
        hud: Hud,
        movie: &[u8],
        font_config: Option<&[u8]>,
        locale: &LocaleMap,
        catalog: &Catalog,
    ) -> Result<Self, String> {
        let fonts = Fonts::from_bytes(movie, font_config).map_err(|e| e.to_string())?;
        // the locale is the one the game shows, already chosen (an override
        // shadows the stock file wholesale): nothing under it
        let texts = texts_in(locale, None, keys(&hud));
        let mut ids = HashMap::new();
        let mut ores: Vec<String> = Vec::new();
        for (id, text) in ore_names(catalog, locale) {
            let shown = text.trim().to_uppercase();
            if shown.is_empty() || ids.contains_key(&shown) {
                continue;
            }
            ids.insert(shown.clone(), id);
            ores.push(shown);
        }
        ores.sort();
        let inert = Some(inert_name(locale).trim().to_uppercase());
        let names = Names {
            rocks: ores.clone(),
            rows: ores,
            inert: inert.clone(),
        };
        Ok(Self {
            hud,
            view: ScanView::Stand,
            fonts,
            texts,
            names,
            vocab: Vocab { ids, inert },
        })
    }

    /// Places the HUD at the player's view: `slider_fov` is the FOV their
    /// profile sets (svc-data's `hud::player_fov`), rendered as the pilot
    /// seat does, with [`SHIP`]'s measured eye correction. Errs, leaving
    /// the view as it was, when the layout knows no FOV rule for the seat.
    pub fn use_player_view(&mut self, slider_fov: f32) -> Result<ScanView, String> {
        let fov = self
            .hud
            .rendered_fov(slider_fov, None)
            .ok_or("no FOV rule for the pilot seat in this layout")?;
        self.view = ScanView::Player {
            fov,
            eye_correction: eye_correction(&self.hud.ship),
        };
        Ok(self.view)
    }

    /// The view the HUD is placed at.
    pub fn scan_view(&self) -> ScanView {
        self.view
    }

    /// The ship and build the layout is of.
    pub fn hud(&self) -> &Hud {
        &self.hud
    }

    fn view(&self, width: u32, height: u32) -> View {
        View {
            eye: EyeFrom::Body(Body::Female),
            seat: None,
            vertical_fov: self.view.fov(),
            viewport: [width as f32, height as f32],
            eye_correction: self.view.eye_correction(),
        }
    }

    /// Where the seat sees the scan panel at the stand-in, 2560x1440.
    pub fn panel_place(&self) -> Option<PanelPlace> {
        panel_place(&self.hud)
    }

    /// Whether the layout places a panel that can be read: one whose
    /// labels come out at a readable size. The ROC's card is edge-on in
    /// the data, so its labels come out a fraction of a px tall.
    pub fn places_panel(&self) -> bool {
        self.panel_place().is_some_and(|p| p.readable())
    }

    /// Whether the charge arc may be traced from this layout's panel spot:
    /// the spot ([`PanelSpot`], from the MASS label) and the arc tracer
    /// that seeds from it are measured on the Golem, so the arc is traced
    /// on the Golem's own layout, and on another only where it sits
    /// against the label as on the Golem.
    pub fn arc_fits(&self) -> bool {
        self.hud.ship == SHIP || self.panel_place().is_some_and(|p| p.arc_fits())
    }
}

/// The scan panel as the seat sees it at the stand-in, 2560x1440: what
/// decides whether a layout's panel is read, and whether the charge arc is
/// traced from it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelPlace {
    /// The MASS label's rect, px: x, y, w, h.
    pub label: [f32; 4],
    /// Screen px per card px at the label, across and down.
    pub label_scale: [f32; 2],
    /// The charge arc's track (flat, as the data has it) against the
    /// label's top left, px: x, y, w, h.
    pub arc: Option<[f32; 4]>,
}

/// The Golem's [`PanelPlace::arc`] at the stand-in, 2560x1440: where the
/// spot calibration and the arc tracer were measured. From the Golem's
/// layout on LIVE 4.10 (`real_every_layout_builds_a_screen`). The MOLE's
/// arc starts 195 px above its label against the Golem's 44, the Hyun's
/// 157, the Prospector's 174, and each is a fifth or more shorter: the
/// tracer would seed mid-arc and expect a Golem-sized arc.
const GOLEM_ARC: [f32; 4] = [-222.4, -44.2, 11.4, 636.9];
/// How far another ship's arc may sit from the Golem's, px at 1440: the
/// HUD's own sway, which the tracer follows.
const ARC_PLACE_SLACK: f32 = 12.0;
/// How far its height may differ, as a share: the slack the overlay
/// grants a trace against the panel's size.
const ARC_SIZE_SLACK: f32 = 0.06;
/// The MASS label's least width and height on screen at 1440 for a panel
/// that can be read, px. The Golem's box is about 268 by 28, the
/// Prospector's (the smallest read) 175 by 18; the ROC's comes out 0.2 px
/// tall, its card edge-on.
const LABEL_MIN: [f32; 2] = [8.0, 6.0];

impl PanelPlace {
    fn readable(&self) -> bool {
        let [_, _, w, h] = self.label;
        w >= LABEL_MIN[0] && h >= LABEL_MIN[1]
    }

    fn arc_fits(&self) -> bool {
        let Some([x, y, w, h]) = self.arc else {
            return false;
        };
        let [gx, gy, gw, gh] = GOLEM_ARC;
        (x - gx).abs() <= ARC_PLACE_SLACK
            && (y - gy).abs() <= ARC_PLACE_SLACK
            && (x + w - gx - gw).abs() <= ARC_PLACE_SLACK
            && gh > 0.0
            && (h / gh - 1.0).abs() <= ARC_SIZE_SLACK
    }
}

/// The stand-in view at the reference size.
fn stand_in(width: f32, height: f32) -> View {
    View {
        eye: EyeFrom::Body(Body::Female),
        seat: None,
        vertical_fov: FOV,
        viewport: [width, height],
        eye_correction: 0.0,
    }
}

/// The card the seat reads the panel on. A ship with a HUD card per seat
/// (the MOLE's pilot and copilot cards host the same dashboard) places the
/// panel once per card; the seat's is the one that places the mass nearest
/// the middle of the screen, as sc-screenscan's reader picks it.
fn seat_card<'h>(located: &Located<'h>, viewport: [f32; 2]) -> Option<&'h Card> {
    let off = |p: &OnScreen| {
        let r = p.rect;
        (r.x + r.w / 2.0 - viewport[0] / 2.0).hypot(r.y + r.h / 2.0 - viewport[1] / 2.0)
    };
    located
        .rows(Mining::Mass)
        .min_by(|a, b| off(a).total_cmp(&off(b)))
        .map(|p| p.card)
}

/// `id` on the seat's card (`card`), or the first one placed.
fn on_card<'h>(located: &Located<'h>, id: Mining, card: Option<&Card>) -> Option<OnScreen<'h>> {
    located
        .rows(id)
        .find(|p| card.is_none_or(|c| std::ptr::eq(p.card, c)))
        .copied()
}

fn panel_place(hud: &Hud) -> Option<PanelPlace> {
    let view = stand_in(REF_SIZE[0], REF_SIZE[1]);
    let located = hud.locate(&view);
    let card = seat_card(&located, view.viewport);
    let label = on_card(&located, Mining::MassLabel, card)?;
    let l = label.rect;
    let arc = on_card(&located, Mining::ChargeArc, card)
        .map(|a| [a.rect.x - l.x, a.rect.y - l.y, a.rect.w, a.rect.h]);
    Some(PanelPlace {
        label: [l.x, l.y, l.w, l.h],
        label_scale: label.scale,
        arc,
    })
}

/// One frame through [`Screen::read`].
#[derive(Debug, Clone)]
pub struct ScreenRead {
    /// The rock as voted so far: a value is unsure until it settles.
    pub reading: ScanReading,
    /// This frame's own read, every value unsure: `None` when the frame
    /// showed no scan, or was not read.
    pub raw: Option<ScanReading>,
    pub event: Event,
    /// The rock followed so far is gone: the panel shows another one, or
    /// none for long enough ([`Event::NewRock`], [`Event::Cleared`]).
    pub ended: bool,
    pub panel: Panel,
    /// Whether the frame was read: with no HUD known, the session searches
    /// the whole frame at most once a second.
    pub read: bool,
    /// Whether it was read without a registration to track from (the whole
    /// frame searched).
    pub cold: bool,
    pub ms: f32,
}

/// The reader for one frame size, and the rock it follows.
pub struct Screen<'i> {
    inputs: &'i Inputs,
    size: (u32, u32),
    session: Session<'i>,
    mass_label: Option<OnScreen<'i>>,
    /// The rock's name, per rock: its last sure read.
    rock_name: Option<(u64, String)>,
    tracking: bool,
}

impl<'i> Screen<'i> {
    /// Renders every template for frames of `width` x `height`: tens of
    /// ms, once per size.
    pub fn new(inputs: &'i Inputs, width: u32, height: u32) -> Result<Self, String> {
        let view = inputs.view(width, height);
        let reader = ScanReader::new(
            &inputs.hud,
            &view,
            &inputs.fonts,
            &inputs.texts,
            &inputs.names,
        )
        .map_err(|e| e.to_string())?;
        let located = inputs.hud.locate(&view);
        let card = seat_card(&located, view.viewport);
        let mass_label = on_card(&located, Mining::MassLabel, card);
        Ok(Self {
            inputs,
            size: (width, height),
            session: Session::new(reader, inputs.names.inert.clone(), None),
            mass_label,
            rock_name: None,
            tracking: false,
        })
    }

    /// The frame size it reads.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// Forgets the rock and where the HUD was.
    pub fn reset(&mut self) {
        self.session.reset();
        self.rock_name = None;
        self.tracking = false;
    }

    /// Reads `frame` (RGBA, this reader's size) captured at `at` (since
    /// any fixed moment, the same for every frame). The model is held
    /// against the voted rock with the calculator's `loadout`.
    pub fn read(
        &mut self,
        frame: &[u8],
        at: Duration,
        catalog: &Catalog,
        loadout: Option<&LoadoutInput>,
    ) -> ScreenRead {
        let (w, h) = self.size;
        let Some(f) = ScreenFrame::rgba(frame, w as usize, h as usize) else {
            return ScreenRead {
                reading: ScanReading::default(),
                raw: None,
                event: Event::Idle,
                ended: false,
                panel: Panel::None,
                read: false,
                cold: false,
                ms: 0.0,
            };
        };
        let cold = !self.tracking;
        let t = Instant::now();
        let update = self.session.feed_at(&f, at);
        let ms = t.elapsed().as_secs_f32() * 1000.0;
        self.tracking = update.registration().is_some();
        let model = RockModel {
            catalog,
            loadout,
            ids: &self.inputs.vocab.ids,
        };
        // as the session itself holds a model against the rock: a lagging
        // panel's rows are a stand-in
        let verdict = update
            .rock
            .as_ref()
            .filter(|r| r.state == PanelState::Complete)
            .map(|r| check_model(&model, &r.scan()));
        let read = update.read.as_ref();
        let raw = read
            .filter(|r| r.state == scan::PanelState::Scanned && r.registration.is_some())
            .map(|r| self.inputs.vocab.raw(r));
        let mut reading = match &update.rock {
            Some(rock) => {
                self.inputs
                    .vocab
                    .voted(rock, read, verdict.as_ref(), &mut self.rock_name)
            }
            None => raw.clone().unwrap_or_default(),
        };
        reading.panel = update.registration().and_then(|r| self.spot(r));
        ScreenRead {
            reading,
            raw,
            event: update.event,
            ended: matches!(update.event, Event::NewRock | Event::Cleared),
            panel: update.panel,
            read: read.is_some(),
            cold: cold && read.is_some(),
            ms,
        }
    }

    /// The old reader's spot for a registered frame: the MASS label's pose,
    /// moved to where the old reader puts it. A tilted panel's spot is in
    /// the pixels of the frame turned upright, as the old reader gives it.
    fn spot(&self, reg: &Registration) -> Option<PanelSpot> {
        let on = self.mass_label.as_ref()?;
        let pose = reg.place(on);
        let scale = pose.scale * self.size.1 as f32 / REF_HEIGHT * SPOT_SCALE;
        let (angle, [x, y]) = if pose.angle.abs() < UPRIGHT {
            (0.0, [pose.x, pose.y])
        } else {
            // the pose's tilt is clockwise: the frame is turned back by it
            (
                pose.angle,
                into_turned([pose.x, pose.y], pose.angle, self.size),
            )
        };
        Some(PanelSpot {
            x: x + SPOT_DX * scale,
            y: y + SPOT_DY * scale,
            scale,
            score: reg.confidence,
            parts: reg.inliers().min(255) as u8,
            angle,
        })
    }
}

impl Vocab {
    fn row(&self, percent: Option<f32>, name: Option<String>, quality: Option<u16>) -> ScanRow {
        let inert = name.is_some() && name == self.inert;
        ScanRow {
            percent,
            element: name
                .as_ref()
                .filter(|_| !inert)
                .and_then(|n| self.ids.get(n).cloned()),
            name,
            inert,
            quality,
            ..Default::default()
        }
    }

    /// One frame's read, every value unsure.
    pub fn raw(&self, r: &ScanRead) -> ScanReading {
        let mut out = ScanReading {
            rock_name: r.rock.as_ref().map(|n| n.value.clone()),
            mass: r.mass.map(|m| m.value),
            resistance: r.resistance.map(|v| f32::from(v.value)),
            instability: r.instability.map(|v| v.value),
            difficulty: r.difficulty.as_ref().map(|d| d.value.clone()),
            rows: r
                .rows
                .iter()
                .map(|w| {
                    self.row(
                        w.percent.map(|p| p.value),
                        w.name.as_ref().map(|n| n.value.clone()),
                        w.quality.map(|q| q.value),
                    )
                })
                .collect(),
            ..ScanReading::default()
        };
        out.unsure = unsure_all(&out);
        out.notes
            .push("one frame's read: nothing voted yet".to_string());
        out
    }

    /// The rock as voted, with this frame's read for what the vote doesn't
    /// hold (the difficulty, a mass's decimals, the rock's name: the last
    /// sure read of it, kept per rock in `named`).
    pub fn voted(
        &self,
        rock: &RockView,
        read: Option<&ScanRead>,
        verdict: Option<&ModelVerdict>,
        named: &mut Option<(u64, String)>,
    ) -> ScanReading {
        if let Some(n) = read.and_then(|r| r.rock.as_ref()).filter(|n| n.sure) {
            *named = Some((rock.id, n.value.clone()));
        }
        let rock_name = match named {
            Some((id, n)) if *id == rock.id => Some(n.clone()),
            _ => read.and_then(|r| r.rock.as_ref()).map(|n| n.value.clone()),
        };
        // the vote is in whole tonnes; a small rock's decimals from this
        // frame when it reads the same tonnes
        let mass = rock.mass.as_ref().map(|m| {
            read.and_then(|r| r.mass)
                .map(|r| r.value)
                .filter(|v| v.max(0.0) as u32 == m.value)
                .unwrap_or(m.value as f32)
        });
        let mut out = ScanReading {
            rock_name,
            mass,
            resistance: rock.resistance.as_ref().map(|v| v.value as f32),
            instability: rock.instability.as_ref().map(|v| v.value as f32 / 100.0),
            difficulty: read
                .and_then(|r| r.difficulty.as_ref())
                .map(|d| d.value.clone()),
            rows: rock
                .rows
                .iter()
                .map(|w| {
                    let mut row = self.row(
                        w.percent.as_ref().map(|p| p.value as f32 / 100.0),
                        w.name.as_ref().map(|n| n.value.clone()),
                        w.quality
                            .as_ref()
                            .map(|q| u16::try_from(q.value).unwrap_or(u16::MAX)),
                    );
                    // the session's own call on which row is inert
                    row.inert = w.inert;
                    if w.inert {
                        row.element = None;
                    }
                    row
                })
                .collect(),
            ..ScanReading::default()
        };
        let mut unsure = Vec::new();
        let mut doubt = |what: String, s: Option<bool>| {
            if s != Some(true) {
                unsure.push(what);
            }
        };
        let settled = |s: &Option<Settled<u32>>| s.as_ref().map(|s| s.settled);
        doubt("mass".into(), settled(&rock.mass));
        doubt("resistance".into(), settled(&rock.resistance));
        doubt("instability".into(), settled(&rock.instability));
        for (i, w) in rock.rows.iter().enumerate() {
            doubt(format!("row {} %", i + 1), settled(&w.percent));
            doubt(
                format!("row {} name", i + 1),
                w.name.as_ref().map(|n| n.settled),
            );
            if !w.inert {
                doubt(format!("row {} quality", i + 1), settled(&w.quality));
            }
        }
        if rock.state != PanelState::Complete {
            unsure.push("composition".into());
            out.notes
                .push("the game's scan is incomplete: scan the rock again".into());
        }
        if unsure.is_empty() {
            out.verified
                .push(format!("every value settled over {} readings", rock.reads));
        }
        out.unsure = unsure;
        if let Some(v) = verdict {
            match (v.basis, v.resistance, v.instability) {
                (Some(b), ..) => {
                    let basis = if b == 0 { Basis::Bare } else { Basis::Beam };
                    out.basis = Some(basis);
                    out.verified.push(match basis {
                        Basis::Bare => {
                            "resistance and instability match the composition (bare rock)".into()
                        }
                        Basis::Beam => {
                            "resistance and instability match the composition (your beam on it)"
                                .into()
                        }
                    });
                }
                (None, Agreement::Disagrees, _) | (None, _, Agreement::Disagrees) => {
                    out.notes.push(
                        "resistance and instability don't match the model for this composition"
                            .into(),
                    );
                }
                _ => {}
            }
        }
        out
    }
}

/// Where the frame point `p` lands in the frame turned `degrees`
/// counter-clockwise about its centre (`svc_capture::vision::rotate_frame`).
fn into_turned(p: [f32; 2], degrees: f32, (w, h): (u32, u32)) -> [f32; 2] {
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let (s, c) = degrees.to_radians().sin_cos();
    let (dx, dy) = (p[0] - cx, p[1] - cy);
    // counter-clockwise on a screen whose y runs down
    [cx + dx * c + dy * s, cy - dx * s + dy * c]
}

/// Every value a reading holds, as unsure.
fn unsure_all(r: &ScanReading) -> Vec<String> {
    let mut out = Vec::new();
    for (what, has) in [
        ("mass", r.mass.is_some()),
        ("resistance", r.resistance.is_some()),
        ("instability", r.instability.is_some()),
    ] {
        if has {
            out.push(what.to_string());
        }
    }
    for i in 0..r.rows.len() {
        out.push(format!("row {} %", i + 1));
    }
    if out.is_empty() {
        out.push("panel".into());
    }
    out
}

/// Starlume's model of a rock as sc-screenscan's [`Model`]: the scanner's
/// resistance and instability from the mass and the composition, bare and
/// under the calculator's loadout, each over the digits the panel cuts off.
pub struct RockModel<'a> {
    pub catalog: &'a Catalog,
    pub loadout: Option<&'a LoadoutInput>,
    /// A row's name as shown → the catalog's element id.
    pub ids: &'a HashMap<String, String>,
}

impl RockModel<'_> {
    /// The rock as the model takes it, with a hundredth more on row `bump`.
    fn rock(&self, mass: f32, rows: &[ModelRow], bump: Option<usize>) -> Option<RockInput> {
        let entries = rows
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.inert)
            .map(|(i, r)| {
                let extra = if bump == Some(i) { 1 } else { 0 };
                Some(EntryInput {
                    element: self.ids.get(&r.name)?.clone(),
                    percent: (r.percent + extra) as f32 / 100.0,
                    quality: r.quality.and_then(|q| u16::try_from(q).ok()),
                })
            })
            .collect::<Option<Vec<_>>>()?;
        (!entries.is_empty() && mass > 0.0).then_some(RockInput {
            mass,
            entries,
            surface: None,
        })
    }
}

impl Model for RockModel<'_> {
    fn predict(&self, mass: u32, rows: &[ModelRow]) -> Vec<Prediction> {
        let at = |mass: u32, bump: Option<usize>| {
            scanner_values(
                self.catalog,
                self.loadout,
                &self.rock(mass as f32, rows, bump)?,
            )
            .ok()
        };
        let (Some(v), Some(tonne)) = (at(mass, None), at(mass + 1, None)) else {
            return Vec::new();
        };
        // what one hidden hundredth on each row adds (inert: nothing, the
        // model takes it as the remainder)
        let mut bare = Vec::with_capacity(rows.len());
        let mut beam = Vec::with_capacity(rows.len());
        for (i, r) in rows.iter().enumerate() {
            if r.inert {
                bare.push(0.0);
                beam.push(0.0);
                continue;
            }
            let Some(w) = at(mass, Some(i)) else {
                return Vec::new();
            };
            bare.push(w.bare_instability - v.bare_instability);
            beam.push(w.beam_instability.unwrap_or(0.0) - v.beam_instability.unwrap_or(0.0));
        }
        let rest = hidden(rows);
        // the resistance is shown rounded: a cut-off span half a percent up
        let resistance = |r: f32| Span::point(r + 0.5);
        let mut out = vec![Prediction {
            resistance: resistance(v.bare_resistance_pct),
            instability: reach(
                v.bare_instability,
                &bare,
                tonne.bare_instability - v.bare_instability,
                rest,
            ),
        }];
        if let (Some(r), Some(i), Some(t)) = (
            v.beam_resistance_pct,
            v.beam_instability,
            tonne.beam_instability,
        ) {
            out.push(Prediction {
                resistance: resistance(r),
                instability: reach(i, &beam, t - i, rest),
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sc_screenscan::check::RowView;
    use svc_capture::Frame;

    #[test]
    fn a_point_lands_where_the_turned_frame_shows_it() {
        let (w, h) = (400u32, 300u32);
        let mut px = vec![0u8; (w * h * 4) as usize];
        let (x, y) = (310usize, 90usize);
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let i = ((y + dy) * w as usize + x + dx) * 4;
            px[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
        }
        let frame = Frame::from_rgba(w, h, px).unwrap();
        for degrees in [8.0f32, -16.0] {
            let turned = svc_capture::vision::rotate_frame(&frame, degrees);
            let (mut best, mut at) = (0u32, (0, 0));
            for (tx, ty, p) in turned.enumerate_pixels() {
                let v = u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
                if v > best {
                    (best, at) = (v, (tx, ty));
                }
            }
            let [ex, ey] = into_turned([x as f32 + 1.0, y as f32 + 1.0], degrees, (w, h));
            let off = (ex - at.0 as f32).hypot(ey - at.1 as f32);
            assert!(off < 2.0, "{degrees}: {at:?} against ({ex:.1}, {ey:.1})");
        }
    }

    const IRON: &str = "IRON (ORE)";
    const INERT: &str = "INERT MATERIALS";

    fn vocab() -> Vocab {
        Vocab {
            ids: [(IRON.to_string(), "iron".to_string())].into(),
            inert: Some(INERT.into()),
        }
    }

    fn settled<T>(value: T, settled: bool) -> Option<Settled<T>> {
        Some(Settled {
            value,
            confidence: if settled { 0.9 } else { 0.2 },
            settled,
            reads: 4,
        })
    }

    fn row(name: &str, percent: u32, quality: u32, sure: bool) -> RowView {
        RowView {
            name: settled(name.to_string(), sure),
            percent: settled(percent, sure),
            quality: if name == INERT {
                None
            } else {
                settled(quality, sure)
            },
            inert: name == INERT,
        }
    }

    /// The recording's rock B: 11153 t, 13.62 / 83.68 / 2.68.
    fn rock(sure: bool) -> RockView {
        RockView {
            id: 2,
            reads: 6,
            state: PanelState::Complete,
            mass: settled(11153, true),
            resistance: settled(0, true),
            instability: settled(1377, true),
            rows: vec![
                row(IRON, 1362, 710, true),
                row(IRON, 8368, 325, sure),
                row(INERT, 268, 0, true),
            ],
        }
    }

    fn read<T>(value: T, sure: bool) -> Option<scan::Read<T>> {
        Some(scan::Read {
            value,
            score: 0.9,
            margin: 0.5,
            sure,
        })
    }

    fn frame_read() -> ScanRead {
        ScanRead {
            state: scan::PanelState::Scanned,
            registration: None,
            rock: read(IRON.to_string(), true),
            mass: read(11153.0, true),
            resistance: read(0u8, true),
            instability: read(13.77, true),
            difficulty: read("EASY".to_string(), true),
            rows: vec![scan::Row {
                percent: read(13.62, true),
                name: read(INERT.to_string(), true),
                quality: None,
            }],
        }
    }

    #[test]
    fn a_settled_rock_becomes_a_reading_to_take() {
        let mut named = None;
        let r = vocab().voted(&rock(true), Some(&frame_read()), None, &mut named);
        assert!(r.unsure.is_empty(), "{:?}", r.unsure);
        assert_eq!((r.mass, r.resistance), (Some(11153.0), Some(0.0)));
        assert!((r.instability.unwrap() - 13.77).abs() < 1e-4);
        assert_eq!(r.rock_name.as_deref(), Some(IRON));
        assert_eq!(named, Some((2, IRON.to_string())));
        assert_eq!(r.rows.len(), 3);
        assert_eq!(r.rows[0].element.as_deref(), Some("iron"));
        assert!((r.rows[1].percent.unwrap() - 83.68).abs() < 1e-4);
        assert_eq!(r.rows[1].quality, Some(325));
        assert!(r.rows[2].inert && r.rows[2].element.is_none());
        assert!(r.rock().is_some());
    }

    #[test]
    fn what_has_not_settled_is_unsure() {
        let mut named = None;
        let r = vocab().voted(&rock(false), None, None, &mut named);
        assert_eq!(r.unsure, ["row 2 %", "row 2 name", "row 2 quality"]);
        // the inert row has no quality to settle
        let mut lagging = rock(true);
        lagging.state = PanelState::Lagging;
        let r = vocab().voted(&lagging, None, None, &mut named);
        assert_eq!(r.unsure, ["composition"]);
    }

    #[test]
    fn the_rock_keeps_its_name_through_an_unsure_frame() {
        let mut named = None;
        vocab().voted(&rock(true), Some(&frame_read()), None, &mut named);
        let mut unsure = frame_read();
        unsure.rock = read("COPPER (ORE)".to_string(), false);
        let r = vocab().voted(&rock(true), Some(&unsure), None, &mut named);
        assert_eq!(r.rock_name.as_deref(), Some(IRON));
        // another rock: its own read
        let mut next = rock(true);
        next.id = 3;
        let r = vocab().voted(&next, Some(&unsure), None, &mut named);
        assert_eq!(r.rock_name.as_deref(), Some("COPPER (ORE)"));
    }

    #[test]
    fn the_models_basis_places_the_reading() {
        let verdict = |basis| ModelVerdict {
            resistance: Agreement::Agrees,
            instability: Agreement::Agrees,
            basis,
            proposal: None,
            refused: None,
        };
        let mut named = None;
        let r = vocab().voted(&rock(true), None, Some(&verdict(Some(1))), &mut named);
        assert_eq!(r.basis, Some(Basis::Beam));
        let r = vocab().voted(&rock(true), None, Some(&verdict(Some(0))), &mut named);
        assert_eq!(r.basis, Some(Basis::Bare));
        let off = ModelVerdict {
            instability: Agreement::Disagrees,
            ..verdict(None)
        };
        let r = vocab().voted(&rock(true), None, Some(&off), &mut named);
        assert_eq!(r.basis, None);
        assert!(r.notes.iter().any(|n| n.contains("don't match")));
    }

    #[test]
    fn a_frames_own_read_is_all_unsure() {
        let r = vocab().raw(&frame_read());
        assert_eq!(r.unsure, ["mass", "resistance", "instability", "row 1 %"]);
        assert!(r.rows[0].inert && r.rows[0].element.is_none());
    }

    /// The model through sc-screenscan's hook on the 2026-12-09 titanium
    /// rock: 10393 t at 24.87, right, though the model's own figure is
    /// 24.81 (the digits the panel cuts off).
    /// ```text
    /// STARLUME_REAL_P4K="C:\Games\StarCitizen\LIVE\Data.p4k" \
    ///   cargo test -p mod-mining --lib screen::tests::the_model -- --ignored
    /// ```
    #[test]
    #[ignore = "needs a real Data.p4k: set STARLUME_REAL_P4K"]
    fn the_model_agrees_with_a_rock_read_right() {
        let p4k = std::env::var("STARLUME_REAL_P4K").expect("set STARLUME_REAL_P4K");
        let install = svc_data::InstallRef {
            channel_key: "real-test".into(),
            p4k_path: p4k.into(),
            build_id: "real-test-build".into(),
            version: "real-test".into(),
        };
        let service =
            svc_data::DataService::new(std::env::temp_dir().join("starlume-svcdata-real-test"));
        let cooked = service.load(&install, |_| {}).expect("load real install");
        let catalog = Catalog::build(&cooked.mining, &cooked.locale).expect("ship ruleset");
        // the catalog's ids, as the old reader's test of the same rock
        let ids: HashMap<String, String> = [
            ("agricium", "d61d6c33-e428-4014-9326-0b06034de16a"),
            ("aslarite", "9bd0e34c-2b34-42a3-b41d-381088ff6fed"),
            ("titanium", "7b9055e5-6d62-44dd-a725-a31d838301eb"),
        ]
        .map(|(n, id)| (n.to_string(), id.to_string()))
        .into();
        let row = |name: &str, percent: u32, quality: Option<u32>| ModelRow {
            name: name.into(),
            percent,
            quality,
            inert: name == "inert",
        };
        let rows = [
            row("agricium", 413, Some(588)),
            row("aslarite", 337, Some(575)),
            row("titanium", 1036, Some(622)),
            row("titanium", 4139, Some(295)),
            row("inert", 4072, None),
        ];
        let model = RockModel {
            catalog: &catalog,
            loadout: None,
            ids: &ids,
        };
        let p = model.predict(10393, &rows);
        assert_eq!(p.len(), 1, "no loadout: the bare rock only");
        assert!(p[0].resistance.shows(20, 1.0), "{:?}", p[0].resistance);
        assert!(p[0].instability.shows(2487, 0.01), "{:?}", p[0].instability);
        assert!(!p[0].instability.shows(2467, 0.01));
        // an ore the model doesn't know: no answer
        let mut odd = rows.clone();
        odd[0].name = "unknown".into();
        assert!(model.predict(10393, &odd).is_empty());
    }

    /// The places measured on LIVE 4.10 (`real_every_layout_builds_a_screen`).
    fn place(label: [f32; 4], arc: [f32; 4]) -> PanelPlace {
        PanelPlace {
            label,
            label_scale: [1.0, 1.0],
            arc: Some(arc),
        }
    }

    #[test]
    fn the_arc_is_traced_only_where_it_sits_as_on_the_golem() {
        let golem = place([1874.1, 526.5, 267.9, 28.4], GOLEM_ARC);
        assert!(golem.readable() && golem.arc_fits());
        let swayed = place(golem.label, [-215.0, -50.0, 11.0, 640.0]);
        assert!(swayed.arc_fits());
        let mole = place([1741.6, 648.0, 213.8, 22.9], [-177.5, -195.2, 5.9, 505.7]);
        let hyun = place([1734.7, 490.5, 210.7, 22.5], [-175.0, -157.1, 5.6, 498.7]);
        let prospector = place([1654.2, 80.3, 174.9, 17.7], [-173.6, -174.2, 75.2, 379.6]);
        for p in [mole, hyun, prospector] {
            assert!(p.readable() && !p.arc_fits(), "{p:?}");
        }
        let no_arc = PanelPlace { arc: None, ..golem };
        assert!(!no_arc.arc_fits());
    }

    #[test]
    fn an_edge_on_card_places_no_panel_to_read() {
        let roc = place([1729.2, 730.6, 253.5, 0.24], [-219.3, -2.2, 126.7, 4.4]);
        assert!(!roc.readable() && !roc.arc_fits());
    }

    /// Every layout svc-data's real HUD test kept in `STARLUME_HUD_TEST_DIR`
    /// built into a reader at three sizes, with where it places the panel.
    /// ```text
    /// STARLUME_REAL_P4K="C:\Games\StarCitizen\LIVE\Data.p4k" \
    /// STARLUME_HUD_TEST_DIR=<the dir svc-data's test cooked into> \
    ///   cargo test -p mod-mining --lib screen::tests::real -- --ignored --nocapture
    /// ```
    #[test]
    #[ignore = "needs a real Data.p4k and svc-data's real HUD test run first"]
    fn real_every_layout_builds_a_screen() {
        let p4k = std::env::var("STARLUME_REAL_P4K").expect("set STARLUME_REAL_P4K");
        let root = std::env::var("STARLUME_HUD_TEST_DIR").expect("set STARLUME_HUD_TEST_DIR");
        let install = svc_data::InstallRef {
            channel_key: "live".into(),
            p4k_path: p4k.clone().into(),
            build_id: "ships-test".into(),
            version: "ships-test".into(),
        };
        let service = svc_data::DataService::new(root.into());
        let cooked = service.load(&install, |_| {}).expect("load");
        let catalog = Catalog::build(&cooked.mining, &cooked.locale).expect("ship ruleset");
        let p4k = std::path::Path::new(&p4k);
        let movie = svc_data::read_p4k_file(p4k, None, svc_data::HUD_FONTS).expect("fonts");
        let config = svc_data::read_p4k_file(p4k, None, svc_data::HUD_FONT_CONFIG).ok();
        let (locale, _) = svc_data::active_locale(p4k, None).expect("locale");
        let mut golem = None;
        for &ship in svc_data::hud::MINING_HUD_SHIPS {
            let Some(hud) = service.mining_hud(&install, ship) else {
                println!(
                    "{ship}: no layout (failed: {})",
                    service.mining_hud_failed(&install, ship)
                );
                continue;
            };
            let inputs =
                Inputs::new(hud, &movie, config.as_deref(), &locale, &catalog).expect("inputs");
            println!(
                "{ship}: {:?}; panel {}, arc {}",
                inputs.panel_place(),
                inputs.places_panel(),
                inputs.arc_fits()
            );
            for (w, h) in [(1920, 1080), (2560, 1440), (3840, 2160)] {
                let t = Instant::now();
                let built = Screen::new(&inputs, w, h).map(|_| ());
                println!(
                    "  {w}x{h}: {:?} in {:.0} ms",
                    built,
                    t.elapsed().as_secs_f32() * 1e3
                );
            }
            if ship == SHIP {
                golem = Some((
                    inputs.places_panel(),
                    inputs.panel_place().unwrap().arc_fits(),
                ));
            }
        }
        assert_eq!(golem, Some((true, true)), "the Golem reads, arc and all");
    }

    #[test]
    fn the_resistance_span_rounds_as_the_panel_does() {
        let shows = |model: f32, shown: u32| Span::point(model + 0.5).shows(shown, 1.0);
        assert!(shows(0.0, 0) && !shows(0.0, 1));
        assert!(shows(24.4, 24) && !shows(24.4, 25));
        assert!(shows(24.6, 25) && !shows(24.6, 24));
    }
}
