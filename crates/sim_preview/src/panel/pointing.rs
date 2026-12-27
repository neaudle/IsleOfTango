//! Pointing a trouble out to somebody (`sim_core::pointing`).
//!
//! While something is going wrong that one more person could put right,
//! the story strip's lit button names it. Pressing it goes there and holds
//! the island still; a card beside the trouble lists the few people near
//! enough to be told, each with the one thing worth knowing about them.
//! Choosing one lets the island run again with the camera on them, so
//! their answer is seen where it is given. Doing nothing is also a choice:
//! "Leave it be" lets the trouble end as it would have.
use crate::console::Keys as _;
use super::*;
use sim_core::pointing::{Answer, Asked, Fix, Near, Trouble};

/// How fast the island runs while an answer is being watched.
const WATCH_SPEED: u32 = 6;
/// How long an answer stays under the picture, island minutes.
const SHOWN: u64 = 8;

fn place(feed: &Feed, t: &Trouble) -> Vec3 {
    match (t.fix, t.who) {
        (Fix::Rope, Some(who)) => location(feed, who),
        _ => crate::scene::world(t.at),
    }
}

fn live(feed: &Feed) -> Option<&(Trouble, Vec<Near>)> {
    feed.view.troubles.iter().find(|(_, near)| !near.is_empty())
}

/// The lit button: something is wrong and somebody could be told.
pub(super) fn offer(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch) -> bool {
    if feed.view.seek.is_some() || v.pointing.is_some() {
        return false;
    }
    let Some((t, _)) = live(feed) else { return false };
    let icon = if t.fix == Fix::Rope { icons::Icon::Help } else { icons::Icon::Bot };
    if icons::action(ui, icon, &t.title, Some(theme::ON_LAMP), Some(theme::LAMP))
        .on_hover_text(format!("{} Go and see, and choose who to point it out to.", t.hint))
        .clicked()
    {
        open(v, feed, watch, t);
    }
    true
}

fn open(v: &mut View, feed: &Feed, watch: &mut observer::Watch, t: &Trouble) {
    watch.cinema = false;
    v.pointing = Some(t.fix);
    v.quiet_ui = false;
    v.join = false;
    match (t.fix, t.who) {
        (Fix::Rope, Some(who)) => crate::navigation::go(
            v,
            feed,
            watch,
            crate::navigation::Destination::Follow(who, Some(26.)),
            crate::navigation::Source::WatchActivity,
        ),
        _ => {
            watch.stop_tour(v);
            let at = place(feed, t);
            crate::navigation::change_camera(v, |v| focus(v, at, 30.));
            v.inspect = false;
            v.atlas = false;
        }
    }
    if feed.view.speed != 0 {
        let _ = feed.input.try_send(Cmd::Rate(0));
    }
}

fn resume(feed: &Feed) {
    let _ = feed.input.try_send(Cmd::Rate(feed.view.resume_speed.clamp(1, WATCH_SPEED)));
}

/// Point `fix` out to `who`, and go and watch them answer.
pub(crate) fn choose(v: &mut View, feed: &Feed, watch: &mut observer::Watch, fix: Fix, who: usize) {
    let _ = feed.input.try_send(Cmd::PointOut(fix, who));
    v.pointing = None;
    crate::navigation::go(
        v,
        feed,
        watch,
        crate::navigation::Destination::Follow(who, Some(20.)),
        crate::navigation::Source::WatchActivity,
    );
    // Stand well back and above: they are about to walk somewhere, and a
    // close shot at eye level loses them behind the first post or awning.
    v.zoom = v.zoom.max(22.);
    v.span = v.zoom;
    v.tilt = v.tilt.max(0.85);
    resume(feed);
}

/// What `a` came to, in a line for under the picture.
fn outcome(feed: &Feed, a: &Asked) -> String {
    let d = &feed.data;
    let first = |i: usize| d.people[i].name.split_whitespace().next().unwrap_or_default().to_owned();
    let thing = match a.fix {
        Fix::Rope => "the rope".to_owned(),
        Fix::Bot(k) => feed.view.town_bots.get(k as usize).map_or("the bot".to_owned(), |b| b.name.clone()),
        Fix::Own => "your bot".to_owned(),
    };
    let whom = first(a.whom);
    // A bot is pushed free a few minutes after whoever it is sets off.
    let there = a.fix == Fix::Rope || feed.view.minute >= a.at + sim_core::PUSH;
    match (a.answer, a.done.is_some(), a.open) {
        (Answer::Refuses, ..) => format!("{whom} would not go."),
        (Answer::Sends(j), true, _) if there => format!("{whom} would not go, but called {}, who did.", first(j)),
        (Answer::Sends(j), true, _) | (Answer::Sends(j), false, true) => {
            format!("{whom} would not go, but called {}, who is on the way.", first(j))
        }
        (Answer::Sends(j), false, false) => format!("{whom} called {}, who set off for {thing} too late.", first(j)),
        (Answer::Comes, true, _) if there && a.fix == Fix::Rope => format!("{whom} took the other end."),
        (Answer::Comes, true, _) if there => format!("{whom} got {thing} going again."),
        (Answer::Comes, true, _) | (Answer::Comes, false, true) => format!("{whom} is going over to {thing}."),
        (Answer::Comes, false, false) => format!("{whom} set off for {thing} too late."),
    }
}

/// The newest answer, while it is still news.
pub(super) fn latest(feed: &Feed) -> Option<(&Asked, String)> {
    let a = feed.view.pointed.last()?;
    (feed.view.minute < a.at + SHOWN).then(|| (a, outcome(feed, a)))
}

/// The card beside the trouble: who could be told, and the choice not to.
pub(super) fn scene(
    ctx: &egui::Context,
    v: &mut View,
    feed: &Feed,
    watch: &mut observer::Watch,
    project: impl Fn(Vec3) -> Option<Pos2>,
    flying: bool,
) {
    let Some(fix) = v.pointing else {
        answer(ctx, v, feed, &project);
        return;
    };
    if flying || v.atlas || v.embodiment.is_some() || v.reading_width > 0. {
        v.pointing = None;
        return;
    }
    let bounds = ctx.available_rect();
    let d = &feed.data;
    let Some((t, near)) = feed.view.troubles.iter().find(|(t, _)| t.fix == fix) else {
        // It has come right, or gone, while the card was up.
        v.pointing = None;
        if feed.view.speed == 0 {
            resume(feed);
        }
        return;
    };
    let anchor = project(place(feed, t)).filter(|p| bounds.contains(*p)).unwrap_or(bounds.center());
    let mut chosen = None;
    let mut left = false;
    egui::Area::new(egui::Id::new(("pointing", t.since)))
        .movable(false)
        .pivot(egui::Align2::LEFT_CENTER)
        .fixed_pos(anchor + egui::vec2(120., 0.))
        .constrain_to(bounds)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).inner_margin(12.).show(ui, |ui| {
                ui.set_width((bounds.width() - 30.).clamp(180., 300.));
                ui.label(theme::headline(&t.title));
                ui.label(&t.hint);
                ui.add_space(6.);
                if near.is_empty() {
                    ui.weak("Nobody is near enough to be told.");
                } else {
                    ui.weak("Point it out to");
                }
                for n in near {
                    let name = &d.people[n.who].name;
                    let key = ui
                        .add(crate::console::Key::new(RichText::new(format!("{name}  ·  {} m", n.metres)).color(theme::BRIGHT)))
                        .on_hover_text(observer::news::doing(d, &feed.view, n.who));
                    ui.label(RichText::new(&n.hint).color(MINT).italics().size(13.5));
                    ui.add_space(2.);
                    if key.clicked() {
                        chosen = Some(n.who);
                    }
                }
                ui.add_space(4.);
                if ui.key("Leave it be").on_hover_text("Let it end the way it would have").clicked() {
                    left = true;
                }
            });
        });
    if let Some(who) = chosen {
        choose(v, feed, watch, fix, who);
    } else if left {
        v.pointing = None;
        resume(feed);
    }
}

/// What the one asked said, under their feet for as long as it is news
/// and the camera is still with them or with whoever they called.
fn answer(ctx: &egui::Context, v: &View, feed: &Feed, project: &impl Fn(Vec3) -> Option<Pos2>) {
    let Some((a, came)) = latest(feed) else { return };
    let with = a.comer().unwrap_or(a.whom);
    if !v.follow || (v.selected != a.whom && v.selected != with) || v.inspect || v.join || v.atlas || v.menu.is_some() {
        return;
    }
    let bounds = ctx.available_rect();
    let d = &feed.data;
    let Some(feet) = project(location(feed, v.selected)).filter(|p| bounds.contains(*p)) else { return };
    egui::Area::new(egui::Id::new(("pointing answer", a.serial)))
        .movable(false)
        .interactable(false)
        .pivot(egui::Align2::CENTER_TOP)
        .fixed_pos(feet + egui::vec2(0., 34.))
        .constrain_to(bounds)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).inner_margin(10.).show(ui, |ui| {
                ui.set_max_width((bounds.width() - 30.).clamp(180., 360.));
                for line in &a.said {
                    let name = d.people[line.who].name.split_whitespace().next().unwrap_or_default();
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(MINT, RichText::new(name).strong());
                        ui.label(RichText::new(format!("“{}”", line.text)).italics().color(theme::BRIGHT));
                    });
                }
                ui.colored_label(GOLD, came);
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A trouble reaches the player with the people who could be told, and
    /// what the one chosen answers comes back in the frame.
    #[test]
    fn a_trouble_reaches_the_frame_and_an_answer_comes_back() {
        let mut sim = sim_core::Sim::new(42, sim_core::ISLAND);
        let mut cache = crate::bridge::FrameCache::default();
        for minute in 1..=4 * 1440 {
            sim.advance(minute);
            let Some(t) = sim.troubles().into_iter().find(|t| !sim.within_call(t.fix).is_empty()) else { continue };
            let f = crate::bridge::Frame::read_cached(&sim, 0, &mut cache);
            let (shown, near) = f.troubles.iter().find(|(x, _)| x.fix == t.fix).expect("the trouble is in the frame");
            assert_eq!(shown.title, t.title);
            assert!(!near.is_empty() && near.len() <= 4);
            let who = near[0].who;
            let answer = sim.point_out(t.fix, who).unwrap();
            let feed = Feed::from_sim(42, sim, minute);
            let name = feed.data.people[who].name.clone();
            let (asked, line) = latest(&feed).expect("the answer is news");
            assert_eq!((asked.whom, asked.answer), (who, answer));
            assert!(!asked.said.is_empty() && asked.said[0].who == who);
            assert!(line.starts_with(name.split(' ').next().unwrap()), "{line}");
            // Whoever is going, the trouble is no longer on offer to them.
            assert!(feed.view.troubles.iter().all(|(x, near)| x.fix != t.fix || near.iter().all(|n| n.who != who)));
            return;
        }
        panic!("nothing went wrong in four days");
    }
}
