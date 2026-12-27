//! The island wiki: what the visitor has found out for themselves.
//!
//! The island has names on its map and nothing behind most of them. A
//! page is written by going and looking. A name comes up first (on a page
//! already read, or said by someone within earshot), then the place is
//! seen from a distance, then the visitor has been there, by lens or on
//! the bot's own wheels. Each stage is kept with the minute it happened,
//! and nothing is ever forgotten or taken back.
//!
//! Out at the far places there is a tin under a cairn with a notebook in
//! it, the way there is on Needle Peak. Whoever really spends an hour
//! there for its own sake signs it, with whoever they came with, and not
//! again that week; a shift at the quarry is not a visit. The visitor
//! reads the book only after finding the tin.
//!
//! The words of a page are the preview's (`sim_preview::wiki`). This
//! keeps only the record, so it is saved with the island.
//!
//! What must stay true:
//! - Knowing more never changes what any resident does.
//! - A signature is a resident who was at that place at that hour.
use super::*;

/// How well a place is known, in the order it is found out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Known {
    /// Only the name.
    Heard,
    /// Laid eyes on from a distance.
    Seen,
    /// Been there.
    Been,
}

/// How a name first came up.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lead {
    /// Named on another page.
    Page(String),
    /// Said by this resident where the visitor could hear.
    Said(Id),
    /// Come upon with no name to go on.
    Sight,
}

/// One page as far as the visitor has got with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leaf {
    pub page: String,
    pub known: Known,
    pub lead: Lead,
    /// When the name was heard, the place seen and the visitor there.
    pub at: [Option<Minute>; 3],
    /// The bot has stood there on its own wheels.
    #[serde(default)]
    pub driven: bool,
    /// When the tin under the cairn was found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tin: Option<Minute>,
    /// Opened since it last grew.
    #[serde(default)]
    pub read: bool,
}

/// A name in the notebook in a tin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Signed {
    pub page: String,
    pub who: Id,
    pub at: Minute,
    /// Whoever was there with them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with: Vec<Id>,
}

/// Days before a regular thinks to sign the same book again.
const AGAIN: u64 = 7;
/// Names kept in each notebook; the oldest page falls out.
const BOOK: usize = 30;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wiki {
    pub leaves: Vec<Leaf>,
    /// Every notebook, oldest name first.
    pub signed: Vec<Signed>,
}

impl Wiki {
    pub fn is_empty(&self) -> bool {
        self.leaves.is_empty() && self.signed.is_empty()
    }

    pub fn leaf(&self, page: &str) -> Option<&Leaf> {
        self.leaves.iter().find(|l| l.page == page)
    }

    pub fn known(&self, page: &str) -> Option<Known> {
        self.leaf(page).map(|l| l.known)
    }

    /// The notebook at one place, newest name first.
    pub fn book<'a>(&'a self, page: &'a str) -> impl Iterator<Item = &'a Signed> + 'a {
        self.signed.iter().rev().filter(move |s| s.page == page)
    }

    /// Pages that have grown since they were last opened.
    pub fn unread(&self) -> usize {
        self.leaves.iter().filter(|l| !l.read && l.known > Known::Heard).count()
    }

    /// Takes in what the visitor has just found out. True if it was news.
    pub fn learn(&mut self, page: &str, known: Known, lead: Lead, driven: bool, now: Minute) -> bool {
        let Some(l) = self.leaves.iter_mut().find(|l| l.page == page) else {
            let mut at = [None; 3];
            at[known as usize] = Some(now);
            self.leaves.push(Leaf { page: page.into(), known, lead, at, driven, tin: None, read: false });
            return true;
        };
        let mut news = false;
        if known > l.known {
            l.known = known;
            l.at[known as usize] = Some(now);
            l.read = false;
            news = true;
        }
        if driven && !l.driven {
            l.driven = true;
            news = true;
        }
        news
    }
}

impl Sim {
    /// The visitor heard of a place, saw it or went there.
    pub fn wiki_learn(&mut self, page: &str, known: Known, lead: Lead, driven: bool) -> bool {
        let now = self.s.clock.now;
        self.s.wiki.learn(page, known, lead, driven, now)
    }

    /// The visitor found the tin at a place they have been to.
    pub fn wiki_tin(&mut self, page: &str) -> bool {
        let now = self.s.clock.now;
        match self.s.wiki.leaves.iter_mut().find(|l| l.page == page) {
            Some(l) if l.known == Known::Been && l.tin.is_none() => {
                l.tin = Some(now);
                l.read = false;
                true
            }
            _ => false,
        }
    }

    /// The visitor opened a page.
    pub fn wiki_read(&mut self, page: &str) {
        if let Some(l) = self.s.wiki.leaves.iter_mut().find(|l| l.page == page) {
            l.read = true;
        }
    }

    /// The room a far place is, if it is one a person can stand in.
    pub fn wiki_room(&self, landmark: &str) -> Option<Id> {
        let key = Content::outpost_key(landmark);
        self.s.data.rooms.iter().position(|r| r.key == key)
    }

    /// Once an hour: whoever is out at a far place signs the book there,
    /// if they have not already today.
    pub(super) fn sign_tins(&mut self) {
        let now = self.s.clock.now;
        let day = now / 1440;
        for j in 0..self.s.data.landmarks.len() {
            let name = self.s.data.landmarks[j].name.clone();
            let Some(room) = self.wiki_room(&name) else { continue };
            let there: Vec<Id> = (0..self.agents.len())
                .filter(|&i| {
                    let a = self.get(i);
                    // Someone there for a shift is at work, not on a visit.
                    a.room == room
                        && !matches!(a.act, Travel | Work | Assist | Fetch | Supply | Service)
                        && self.active_resident(i).is_some()
                })
                .collect();
            for &who in &there {
                if self.s.wiki.signed.iter().any(|s| s.who == who && s.page == name && s.at / 1440 + AGAIN > day) {
                    continue;
                }
                let with = there.iter().copied().filter(|&o| o != who).take(4).collect();
                self.s.wiki.signed.push(Signed { page: name.clone(), who, at: now, with });
                // A new name in a book the visitor has read is news to them.
                if let Some(l) = self.s.wiki.leaves.iter_mut().find(|l| l.page == name && l.tin.is_some()) {
                    l.read = false;
                }
            }
            let kept = self.s.wiki.signed.iter().filter(|s| s.page == name).count();
            if kept > BOOK {
                let mut drop = kept - BOOK;
                self.s.wiki.signed.retain(|s| {
                    let out = drop > 0 && s.page == name;
                    drop -= out as usize;
                    !out
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_only_ever_grows() {
        let mut w = Wiki::default();
        assert!(w.learn("Old Airstrip", Known::Heard, Lead::Page("Lantern Bay".into()), false, 10));
        assert!(!w.learn("Old Airstrip", Known::Heard, Lead::Sight, false, 11));
        assert!(w.learn("Old Airstrip", Known::Been, Lead::Sight, false, 20));
        assert!(!w.learn("Old Airstrip", Known::Seen, Lead::Sight, false, 30));
        let l = w.leaf("Old Airstrip").unwrap();
        assert_eq!(l.known, Known::Been);
        assert_eq!(l.lead, Lead::Page("Lantern Bay".into()), "how the name first came up is kept");
        assert_eq!(l.at, [Some(10), None, Some(20)]);
        assert!(w.learn("Old Airstrip", Known::Been, Lead::Sight, true, 40), "the bot getting there is news");
        assert!(!w.learn("Old Airstrip", Known::Been, Lead::Sight, true, 50));
        assert_eq!(w.unread(), 1);
    }

    #[test]
    fn an_old_save_has_an_empty_wiki_and_the_tin_wants_a_visit() {
        assert!(Wiki::default().is_empty());
        let mut sim = Sim::new(42, crate::EVERYONE);
        assert!(!sim.wiki_tin("Needle Peak"), "no tin before the place has been reached");
        sim.wiki_learn("Needle Peak", Known::Seen, Lead::Sight, false);
        assert!(!sim.wiki_tin("Needle Peak"));
        sim.wiki_learn("Needle Peak", Known::Been, Lead::Sight, false);
        assert!(sim.wiki_tin("Needle Peak"));
        assert!(!sim.wiki_tin("Needle Peak"));
    }

    #[test]
    fn whoever_is_out_there_signs_once_a_visit() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        let name = sim
            .s
            .data
            .landmarks
            .iter()
            .map(|m| m.name.clone())
            .find(|n| sim.wiki_room(n).is_some())
            .expect("a far place with ground to stand on");
        let room = sim.wiki_room(&name).unwrap();
        let (a, b) = (0, 1);
        for i in [a, b] {
            sim.agents[i].room = room;
            sim.agents[i].act = Rest;
        }
        sim.sign_tins();
        sim.s.clock.now += 60;
        sim.sign_tins();
        let book: Vec<_> = sim.s.wiki.book(&name).collect();
        assert_eq!(book.len(), 2, "one line each, however long they stay");
        assert!(book.iter().any(|s| s.who == a && s.with == vec![b]));
        sim.s.clock.now += 1440;
        sim.sign_tins();
        assert_eq!(sim.s.wiki.book(&name).count(), 2, "a regular does not sign every day");
        sim.s.clock.now += AGAIN * 1440;
        sim.agents[b].act = Work;
        sim.sign_tins();
        assert_eq!(sim.s.wiki.book(&name).count(), 3, "a week on they do, but not for a shift");
    }
}
