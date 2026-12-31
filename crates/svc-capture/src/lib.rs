//! Capture service — the game window as a [`Frame`], and the tools to read
//! HUD panels on it. Starlume's facade over sc-nav, which owns the screen
//! reading (module rule 1: modules read panels through this service; what
//! a panel means stays in the module).
//!
//! - [`capture_game`]: one frame of the Star Citizen window (Windows
//!   Graphics Capture, sc-nav-capture), on demand; a [`Session`] kept open
//!   while something reads it several times a second.
//! - [`Frame`]: an RGBA image, from a capture or a screenshot file.
//! - [`vision`]: grey feature images, rotation, resampled bands and
//!   whole-image template matching (sc-nav-vision; the [`vision::Gray`]
//!   type is sc-nav-glyph's).
//! - [`gfxfont`]: the game's HUD fonts, read from its own `fonts_en.gfx`
//!   and rendered, for matching HUD text against exact glyphs (sc-nav-font).
//!
//! Nothing here touches the network.

mod frame;

pub use frame::{Frame, FrameError, Rect};
pub use sc_nav_capture::CaptureError;

/// Capture the game window now.
pub fn capture_game() -> Result<Frame, CaptureError> {
    sc_nav_capture::capture_game().map(Frame)
}

/// A capture of the game window kept open, for reading several times a
/// second: set up once, each call hands out the newest frame, whole or
/// only a rectangle of it (all that leaves the GPU). Dropping it ends the
/// capture. It may move between threads.
pub struct Session(sc_nav_capture::Session);

impl Session {
    /// Open a capture of the game window.
    pub fn open() -> Result<Self, CaptureError> {
        sc_nav_capture::Session::open().map(Self)
    }

    /// Open a capture of another program's window (`notepad.exe`), as a dev
    /// build's overlay follows one.
    pub fn open_exe(exe: &str) -> Result<Self, CaptureError> {
        sc_nav_capture::Session::open_exe(exe).map(Self)
    }

    /// The newest frame, whole.
    pub fn frame(&mut self) -> Result<Frame, CaptureError> {
        self.0.frame().map(Frame)
    }

    /// The rectangle `r` of the newest frame, clamped to the window, and
    /// where it sits.
    pub fn region(&mut self, r: Rect) -> Result<(Rect, Frame), CaptureError> {
        let g = self.0.region(r.x, r.y, r.w, r.h)?;
        let at = Rect {
            x: g.x,
            y: g.y,
            w: g.image.width(),
            h: g.image.height(),
        };
        Ok((at, Frame(g.image)))
    }

    /// The top right corner of the newest frame, `w` by `h`.
    pub fn corner(&mut self, w: u32, h: u32) -> Result<Frame, CaptureError> {
        let (width, _) = self.0.newest_size()?;
        let g = self.0.region(width.saturating_sub(w), 0, w, h)?;
        Ok(Frame(g.image))
    }
}

/// The vision tools (sc-nav-vision), with Starlume's frame type.
pub mod vision {
    pub use sc_nav_vision::{
        Correlator, Features, Gray, Prepared, Scorer, Template, brightest, patch, peaks,
    };

    use crate::{Frame, Rect};

    /// `frame` rotated by `degrees` (counter-clockwise) about its centre.
    pub fn rotate_frame(frame: &Frame, degrees: f32) -> Frame {
        Frame(sc_nav_vision::rotate(frame, degrees))
    }

    /// The rectangle `r` of [`rotate_frame`]`(frame, degrees)`, turning only
    /// those pixels (exactly the same ones).
    pub fn rotate_rect(frame: &Frame, degrees: f32, r: Rect) -> Frame {
        Frame(sc_nav_vision::rotate_rect(
            frame,
            degrees,
            (r.x, r.y, r.w, r.h),
        ))
    }
}

/// The game's HUD fonts (sc-nav-font).
pub mod gfxfont {
    pub use sc_nav_font::{Font, FontError, Glyph, find_font, parse_fonts};
}
