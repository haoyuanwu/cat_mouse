//! Resolve the visible window stack only for displays containing an overlay.
use mewstep_core::{motion::Bounds, stage::Stage};

#[derive(Clone, Copy, Default)]
pub struct Visibility {
    pub hide_cat: bool,
    pub hide_toy: bool,
}

impl Visibility {
    pub fn apply(self, stage: &mut Stage) {
        // Pause the ball's physics, hit testing and occlusion together. Its
        // position, momentum and the user's switch all survive this pause.
        stage.toy.visible = stage.prefs.desktop_yarn && !self.hide_toy;
    }
}

/// Full-screen surfaces can extend beyond a monitor, especially during a mode
/// change or when a game spans displays. Allow a small rounding error at edges.
pub fn covers(window: Bounds, screen: Bounds) -> bool {
    const EDGE: f32 = 2.;
    window.left <= screen.left + EDGE
        && window.top <= screen.top + EDGE
        && window.right >= screen.right - EDGE
        && window.bottom >= screen.bottom - EDGE
}

struct Display {
    bounds: Bounds,
    hidden: Option<bool>,
}

impl Display {
    fn new(bounds: Bounds) -> Self {
        Self {
            bounds,
            hidden: None,
        }
    }

    // Skip small popups and player controls. A substantial window in front
    // takes precedence over any full-screen application behind it.
    fn needs(&self, window: Bounds) -> bool {
        if self.hidden.is_some() {
            return false;
        }
        let b = self.bounds;
        let width = window.right.min(b.right) - window.left.max(b.left);
        let height = window.bottom.min(b.bottom) - window.top.max(b.top);
        width > 0. && height > 0. && width * height >= b.width() * b.height() * 0.25
    }
}

pub struct Scan {
    cat: Display,
    toy: Option<Display>,
}

impl Scan {
    pub fn new(stage: &Stage) -> Self {
        let area = stage.toy_bounds();
        Self {
            cat: Display::new(stage.bounds),
            toy: (stage.prefs.desktop_yarn && !stage.toy.held && area != stage.bounds)
                .then(|| Display::new(area)),
        }
    }

    pub fn needs(&self, window: Bounds) -> bool {
        self.cat.needs(window) || self.toy.as_ref().is_some_and(|d| d.needs(window))
    }

    pub fn covers_display(&self, window: Bounds) -> bool {
        covers(window, self.cat.bounds)
            || self.toy.as_ref().is_some_and(|d| covers(window, d.bounds))
    }

    fn complete(&self) -> bool {
        self.cat.hidden.is_some() && self.toy.as_ref().is_none_or(|d| d.hidden.is_some())
    }

    /// During a Windows drag, only the foreground application can hide the
    /// cat. A separate display with a toy still needs its normal window scan.
    #[cfg(windows)]
    pub fn finish_pointer_display(&mut self) -> bool {
        self.cat.hidden.get_or_insert(false);
        self.complete()
    }

    /// Visit visible windows front to back. Stop as soon as both displays
    /// have a decision, even when neither of them is full screen.
    pub fn visit(&mut self, window: Bounds, fullscreen: impl Fn(Bounds) -> bool) -> bool {
        if self.cat.needs(window) {
            self.cat.hidden = Some(fullscreen(self.cat.bounds));
        }
        if let Some(toy) = &mut self.toy {
            if toy.needs(window) {
                toy.hidden = Some(fullscreen(toy.bounds));
            }
        }
        self.complete()
    }

    pub fn result(self) -> Visibility {
        let hide_cat = self.cat.hidden.unwrap_or(false);
        Visibility {
            hide_cat,
            hide_toy: self.toy.map_or(hide_cat, |d| d.hidden.unwrap_or(false)),
        }
    }
}
