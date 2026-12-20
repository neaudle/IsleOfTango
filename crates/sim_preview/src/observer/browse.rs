//! A small browsing pattern for observer windows that page through bounded
//! data: a trail of pages with Back, Home, crumbs to each ancestor and
//! Previous / Next between siblings. The page type is the window's own, so a
//! later window (a resident's life, a place's history, a story) can reuse it
//! by naming its pages and saying how they nest.
use bevy_egui::egui;

/// How a window's pages fit together.
pub(crate) trait Pages: Copy + PartialEq {
    /// The first page, shown when the trail is empty.
    fn home() -> Self;
    /// The page that holds this one, if any, for the crumbs.
    fn parent(self) -> Option<Self>;
}

/// The pages the viewer has opened, newest last. Bounded: the oldest step is
/// forgotten past `DEPTH`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Trail<P> {
    pages: Vec<P>,
}
impl<P> Default for Trail<P> {
    fn default() -> Self {
        Self { pages: Vec::new() }
    }
}

impl<P: Pages> Trail<P> {
    const DEPTH: usize = 32;

    pub(crate) fn current(&self) -> P {
        self.pages.last().copied().unwrap_or_else(P::home)
    }
    /// Go to `page`, remembering where we were. Opening the page already
    /// shown does nothing.
    pub(crate) fn open(&mut self, page: P) {
        if self.current() == page {
            return;
        }
        self.pages.push(page);
        if self.pages.len() > Self::DEPTH {
            self.pages.remove(0);
        }
    }
    pub(crate) fn back(&mut self) {
        self.pages.pop();
    }
    /// Step back until `page` is shown again. Returns false, leaving the
    /// trail alone, when `page` is not on it.
    pub(crate) fn back_to(&mut self, page: P) -> bool {
        if self.current() == page {
            return true;
        }
        let Some(i) = self.pages.iter().rposition(|p| *p == page) else {
            return false;
        };
        self.pages.truncate(i + 1);
        true
    }
    pub(crate) fn can_go_back(&self) -> bool {
        !self.pages.is_empty()
    }
    /// The current page's ancestors, outermost first, ending with it.
    pub(crate) fn crumbs(&self) -> Vec<P> {
        let mut v = vec![self.current()];
        while let Some(up) = v.last().and_then(|p| p.parent()) {
            if v.contains(&up) {
                break;
            }
            v.push(up);
        }
        v.reverse();
        v
    }

    /// Draw Back and the crumbs; a clicked crumb or Back moves the trail.
    pub(crate) fn bar(&mut self, ui: &mut egui::Ui, title: impl Fn(P) -> String) {
        let mut go = None;
        let mut back = false;
        ui.horizontal_wrapped(|ui| {
            back = ui
                .add_enabled(self.can_go_back(), egui::Button::new("◀ Back"))
                .clicked();
            let crumbs = self.crumbs();
            let last = crumbs.len() - 1;
            for (i, page) in crumbs.into_iter().enumerate() {
                if i > 0 {
                    ui.weak("›");
                }
                if i == last {
                    ui.strong(title(page));
                } else if ui.link(title(page)).clicked() {
                    go = Some(page);
                }
            }
        });
        if back {
            self.back();
        } else if let Some(p) = go {
            self.open(p);
        }
    }

    /// Previous / Next between sibling pages.
    pub(crate) fn steps(
        &mut self,
        ui: &mut egui::Ui,
        (prev, next): (Option<P>, Option<P>),
        title: impl Fn(P) -> String,
    ) {
        let mut go = None;
        ui.horizontal(|ui| {
            if let Some(p) = prev {
                if ui.button(format!("◀ {}", title(p))).clicked() {
                    go = Some(p);
                }
            }
            if let Some(n) = next {
                if ui.button(format!("{} ▶", title(n))).clicked() {
                    go = Some(n);
                }
            }
        });
        if let Some(p) = go {
            self.open(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum P {
        Top,
        Group(u8),
        Item(u8),
    }
    impl Pages for P {
        fn home() -> Self {
            P::Top
        }
        fn parent(self) -> Option<Self> {
            match self {
                P::Top => None,
                P::Group(_) => Some(P::Top),
                P::Item(i) => Some(P::Group(i / 10)),
            }
        }
    }

    #[test]
    fn island_chronicle_trail_goes_back_and_names_its_crumbs() {
        let mut t = Trail::<P>::default();
        assert_eq!(t.current(), P::Top);
        assert!(!t.can_go_back());
        t.open(P::Item(23));
        assert_eq!(t.crumbs(), [P::Top, P::Group(2), P::Item(23)]);
        t.open(P::Item(23));
        t.open(P::Group(4));
        t.back();
        assert_eq!(
            t.current(),
            P::Item(23),
            "opening the same page is not a step"
        );
        t.back();
        assert_eq!(t.current(), P::Top);
        for i in 0..100 {
            t.open(P::Item(i));
        }
        assert_eq!(t.pages.len(), 32, "bounded");
        while t.can_go_back() {
            t.back();
        }
        assert_eq!(t.current(), P::Top);
    }
}
