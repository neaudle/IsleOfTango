//! A conversation read whole. The pair the player is with keep their lines
//! over their heads (see `voices`) a little after they part; each resident's last talk is kept for their own page;
//! and the talks going on now can be found from Join in.
use super::*;
use sim_core::{Line, pursuits::Pursuit};
use std::collections::HashMap;

/// Real seconds a finished exchange stays over the one who had it.
const LINGER_SECONDS: f64 = 9.;

/// The newest spoken exchange a resident was seen in.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Heard {
    pub event: u64,
    pub with: usize,
    pub room: usize,
    /// Island minutes the two stood together.
    pub start: u64,
    pub end: u64,
    pub said: Vec<Line>,
    /// Real time the talk was first and last seen going on.
    first: f64,
    live: f64,
    /// Reading progress belongs to the exchange, whichever speaker we follow.
    revealed: usize,
    hold_until: f64,
}

/// What every resident last said, as far as the player's frames saw it.
#[derive(Clone, Default)]
pub(super) struct Memory(HashMap<usize, Heard>);

impl Memory {
    /// Take in the talks of this frame. `now` is real time in seconds.
    pub fn listen(&mut self, frame: &bridge::Frame, now: f64) {
        for i in 0..frame.poses.len() {
            let Some((_, j)) = social_partner(frame, i) else { continue };
            if i > j {
                continue;
            }
            let Some((event, start, end)) = live_words(frame, i) else { continue };
            for (me, with) in [(i, j), (j, i)] {
                match self.0.get_mut(&me) {
                    Some(old) if old.event == event.id => old.live = now,
                    _ => {
                        self.0.insert(me, Heard {
                            event: event.id,
                            with,
                            room: event.room,
                            start,
                            end,
                            said: event.said.clone(),
                            first: now,
                            live: now,
                            revealed: 0,
                            hold_until: 0.,
                        });
                    }
                }
            }
        }
    }

    pub fn last(&self, who: usize) -> Option<&Heard> {
        self.0.get(&who)
    }

    /// The exchange to hold up over `who` now and how many of its lines
    /// have been said: the talk they are in, or one just over.
    pub fn showing(&mut self, who: usize, speed: u32, minute: u64, now: f64) -> Option<(&Heard, usize)> {
        let heard = self.0.get(&who)?;
        let lines = heard.said.len();
        let live = heard.live == now;
        let until = heard.live.max(heard.first + lines as f64 * LINE_SECONDS) + LINGER_SECONDS;
        // Pause can hold a card for reading, but never resurrect an old
        // exchange while its speakers are doing something else.
        if !live && now >= until.max(heard.hold_until) {
            return None;
        }
        let said = if speed <= 40 {
            ((now - heard.first).max(0.) / LINE_SECONDS) as usize + 1
        } else if live {
            line_now(lines, speed, minute, heard.start, heard.end, 0.)? + 1
        } else {
            lines
        };
        // Neither switching the clock nor following the other speaker
        // should take back words the player has already read.
        let said = said.min(lines).max(heard.revealed);
        let (event, with) = (heard.event, heard.with);
        for id in [who, with] {
            if let Some(copy) = self.0.get_mut(&id).filter(|h| h.event == event) {
                copy.revealed = said;
                if speed == 0 {
                    copy.hold_until = now + LINGER_SECONDS;
                }
            }
        }
        Some((self.0.get(&who)?, said))
    }
}

/// The island's remembered talks live with the interface, not the sim.
pub(super) fn memory<R>(ctx: &egui::Context, read: impl FnOnce(&mut Memory) -> R) -> R {
    ctx.data_mut(|data| read(data.get_temp_mut_or_default::<Memory>(egui::Id::new("talks heard"))))
}

use super::voices::first_name;

/// A resident's last talk on their own page, every line, with the way to
/// the other speaker.
pub(super) fn last_talk(ui: &mut egui::Ui, v: &mut View, feed: &Feed, i: usize) {
    let Some(heard) = memory(ui.ctx(), |m| m.last(i).cloned()) else { return };
    let (d, f) = (&feed.data, &feed.view);
    let going = social_partner(f, i).is_some_and(|(_, j)| j == heard.with) && f.minute < heard.end;
    ui.horizontal_wrapped(|ui| {
        let place = d.rooms.get(heard.room).map_or("", |r| r.name.as_str());
        ui.weak(if going {
            format!("Talking with {} at {place}", first_name(d, heard.with))
        } else {
            format!("Last talk · {} · with {} at {place}", event_time(heard.start, f.minute), first_name(d, heard.with))
        });
        if ui.small_button(first_name(d, heard.with)).on_hover_text("Go to the other speaker").clicked() {
            select(v, feed, heard.with);
        }
    });
    observer::news::show_words(ui, d, &heard.said);
    ui.separator();
}

/// The spoken talks going on now, the ones with the most left to hear first.
pub(super) fn live(frame: &bridge::Frame) -> Vec<(usize, usize, u64)> {
    let mut talks: Vec<_> = (0..frame.poses.len())
        .filter_map(|i| {
            let (_, j) = social_partner(frame, i)?;
            let (event, start, end) = live_words(frame, i)?;
            (i < j && event.said.len() > 1).then_some((i, j, start, end))
        })
        .collect();
    talks.sort_by_key(|&(_, _, start, end)| (std::cmp::Reverse(start), std::cmp::Reverse(end)));
    talks.into_iter().map(|(i, j, _, end)| (i, j, end.saturating_sub(frame.minute))).collect()
}

/// Join in's row for listening: go and stand with a pair who are talking,
/// slow enough to read along.
pub(super) fn listen_row(ui: &mut egui::Ui, v: &mut View, feed: &Feed, watch: &mut observer::Watch) {
    let (d, f) = (&feed.data, &feed.view);
    let talks = live(f);
    ui.horizontal_wrapped(|ui| {
        let side = ui.text_style_height(&egui::TextStyle::Button);
        let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(side), egui::Sense::hover());
        let color = if talks.is_empty() { ui.visuals().text_color() } else { MINT };
        ConversationTopic::Talk.draw(ui.painter(), rect.center(), color);
        ui.strong("Conversations").on_hover_text("Stand with two residents and read what they say from the first line");
        if icons::button(ui, Icon::Skip, "Skip to next talk")
            .on_hover_text("Run ahead to the first line of a new conversation and follow a speaker")
            .clicked()
        {
            let _ = feed.input.try_send(Cmd::Seek(Pursuit::Conversation));
        }
    });
    if talks.is_empty() {
        ui.weak("Nobody is talking just now.");
    }
    ui.horizontal_wrapped(|ui| {
        for &(i, j, left) in talks.iter().take(4) {
            let text = format!("Listen to {} and {}", first_name(d, i), first_name(d, j));
            if icons::button(ui, Icon::Eye, text)
                .on_hover_text(format!("{} and {} · about {left} min left", d.people[i].name, d.people[j].name))
                .clicked()
            {
                join::watch_activity(v, feed, watch, Pursuit::Conversation, i);
                if f.speed > 10 {
                    let _ = feed.input.try_send(Cmd::Rate(10));
                }
            }
        }
        if talks.len() > 4 {
            ui.weak(format!("and {} more", talks.len() - 4));
        }
    });
    ui.separator();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run seed 42 to a spoken talk of at least three lines and hand back
    /// the feed with the pair in it.
    fn talking() -> (Feed, usize, usize) {
        let mut sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        for m in 1..=2880 {
            sim.advance(m);
            let spoken = sim.state().events.iter().rev().take_while(|e| e.time == m).any(|e| {
                e.said.len() >= 3 && e.system == "social" && e.kind == "accepted" && e.peer.is_some()
            });
            if !spoken {
                continue;
            }
            let feed = Feed::from_sim(42, sim, m);
            let (i, j, _) = *live(&feed.view)
                .iter()
                .find(|&&(i, ..)| live_words(&feed.view, i).is_some_and(|(e, ..)| e.said.len() >= 3))
                .expect("the talk just begun is in the frame");
            return (feed, i, j);
        }
        panic!("nobody spoke three lines in two days");
    }

    #[test]
    fn paused_tour_keeps_the_line_until_next_story() {
        let (feed, _, _) = talking();
        let mut v = View { quiet_ui: true, cut: true, ..default() };
        let mut watch = observer::Watch::default();
        watch.auto = true;
        watch.direct(0., &feed, &mut v);
        let id = watch.subtitle().unwrap().0.id;
        let room = v.story_room;
        v.keyboard = true;
        watch.direct(30., &feed, &mut v);
        assert!(watch.has_dialogue_scene());
        assert_eq!(v.story_room, room);
        assert_eq!(watch.subtitle().map(|(e, at)| (e.id, at)), Some((id, 0)));
        v.keyboard = false;
        watch.direct(60., &feed, &mut v);
        assert_eq!(watch.subtitle().map(|(e, at)| (e.id, at)), Some((id, 0)));
        watch.next_story();
        watch.direct(61., &feed, &mut v);
        assert!(watch.subtitle().is_none_or(|(e, _)| e.id != id));
    }

    #[test]
    #[ignore = "follow an entire overnight trip through the preview"]
    fn filmed_trip() {
        use crate::bridge::Promise;
        use sim_core::trek::{Advice, Gear};
        let mut feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::ISLAND), 720);
        let mut v = View { quiet_ui: true, cut: true, ..default() };
        let mut watch = observer::Watch::default();
        watch.auto = true;
        let mut after = None;
        let mut heard = false;
        for step in 0..35 {
            feed.input.send(Cmd::Promise(Promise::Trip(after))).unwrap();
            let start = std::time::Instant::now();
            while feed.view.found.is_none_or(|(serial, ..)| serial == v.found_seen) {
                assert!(start.elapsed().as_secs() < 150, "stuck at {}", feed.view.minute);
                std::thread::sleep(std::time::Duration::from_millis(10));
                feed.refresh();
            }
            watch.direct(step as f64, &feed, &mut v);
            join::found(&mut v, &feed, &mut watch);
            let j = feed.view.journey.as_ref().unwrap();
            let t = &j.trip;
            println!("{} {}", feed.view.minute, t.steps.last().unwrap().1);
            assert_eq!(watch.story_person(), Some(j.actor));
            assert_eq!(v.story_room, Some(feed.view.poses[j.actor].room));
            if let Some((id, n)) = after {
                assert_eq!(t.serial, id);
                assert!(t.steps.len() > n);
                assert!(!t.advice.is_empty());
            } else {
                feed.input.send(Cmd::AdviseTrip(t.serial, Advice::Bring(Gear::Rope))).unwrap();
            }
            heard |= watch.subtitle().is_some();
            if t.end.is_some() {
                assert!(t.packed && heard);
                assert_eq!(t.has(Gear::Rope), t.advice[0].2);
                watch.next_story();
                assert!(watch.story_person().is_none());
                return;
            }
            after = Some((t.serial, t.steps.len() + usize::from(step == 0)));
        }
        panic!("trip never ended");
    }

    #[test]
    fn filmed_promise() {
        follow_promises(1);
    }

    #[test]
    #[ignore = "follow a week of invitations on the full island"]
    fn filmed_promises_through_a_no_show() {
        assert!(follow_promises(10));
    }

    fn follow_promises(count: usize) -> bool {
        use crate::bridge::Promise;
        use sim_core::meetup::End;
        let mut feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::ISLAND), 720);
        let mut v = View { quiet_ui: true, cut: true, ..default() };
        let mut watch = observer::Watch::default();
        watch.auto = true;
        let mut now = 0.;
        let mut kept = false;
        let mut missed = false;
        for _ in 0..count {
            let mut action = if kept { Promise::LeftWaiting } else { Promise::Invitation };
            loop {
                let opening = action == Promise::Invitation;
                feed.input.send(Cmd::Promise(action)).unwrap();
                let start = std::time::Instant::now();
                while feed.view.found.is_none_or(|(serial, ..)| serial == v.found_seen) {
                    assert!(start.elapsed().as_secs() < 90, "stuck at {}", feed.view.minute);
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    feed.refresh();
                }
                now += 1.;
                watch.direct(now, &feed, &mut v);
                join::found(&mut v, &feed, &mut watch);
                assert!(watch.auto);
                let plan = feed.view.filmed_plan.as_ref().unwrap();
                println!("{} #{} {:?} {:?}", feed.view.minute, plan.serial, plan.end, plan.steps);
                if let Promise::Apology(id) = action {
                    assert!(plan.serial == id || plan.after == Some(id));
                    if plan.serial == id && !plan.mended {
                        assert_eq!(feed.view.minute, plan.end.unwrap().0 + 2880);
                        assert!(watch.compact_story(&feed, &v).0.contains("still hasn't"));
                        break;
                    }
                    let (event, line) = watch.subtitle().unwrap();
                    assert_eq!(event.kind, "said sorry");
                    assert_eq!(line, 0);
                    assert_eq!(v.story_room, Some(event.room));
                    println!("Apology {:?}", event.said);
                    if plan.serial == id { break; }
                    assert_eq!(plan.said, event.said);
                    action = Promise::Outcome(plan.serial);
                    continue;
                }
                if opening {
                    assert_eq!(plan.made, feed.view.minute);
                    assert!(plan.end.is_none());
                    action = Promise::Outcome(plan.serial);
                } else {
                    if action == Promise::LeftWaiting {
                        assert_eq!(plan.end.unwrap().1, End::StoodUp);
                    } else {
                        assert_eq!(action, Promise::Outcome(plan.serial));
                    }
                    let (at, end) = plan.end.unwrap();
                    assert_eq!(at, feed.view.minute);
                    assert_eq!(v.story_room, Some(plan.room));
                    if end != End::Kept {
                        if end == End::StoodUp {
                            assert_eq!(watch.subtitle().unwrap().0.id, plan.event);
                            v.keyboard = true;
                            now += LINE_SECONDS;
                            watch.direct(now, &feed, &mut v);
                            assert_eq!(watch.compact_story(&feed, &v).0, plan.steps.last().unwrap().1);
                            assert!(watch.has_dialogue_scene());
                            v.keyboard = false;
                            missed = true;
                            if count > 1 {
                                action = Promise::Apology(plan.serial);
                                continue;
                            }
                        }
                        break;
                    }
                    kept = true;
                }
                let (event, line) = watch.subtitle().unwrap();
                assert_eq!(line, 0);
                assert!(matches!((event.actor, event.peer), (a, Some(b))
                    if [a,b] == [plan.who, plan.with] || [b,a] == [plan.who, plan.with]));
                if opening && event.system == "social" {
                    assert_eq!(event.said, plan.said);
                }
                println!("{:?}", event.said);
                now += event.said.len() as f64 * LINE_SECONDS;
                watch.direct(now, &feed, &mut v);
                if !opening { break; }
            }
            if kept && missed { break; }
        }
        assert!(kept || count == 1);
        missed
    }

    #[test]
    fn filmed_exchange() {
        let mut feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::ISLAND), 720);
        feed.input.send(Cmd::Seek(Pursuit::Conversation)).unwrap();
        let start = std::time::Instant::now();
        while feed.view.found.is_none() {
            assert!(start.elapsed().as_secs() < 30);
            std::thread::sleep(std::time::Duration::from_millis(5));
            feed.refresh();
        }
        let mut v = View { quiet_ui: true, cut: true, ..default() };
        let mut watch = observer::Watch::default();
        watch.auto = true;
        watch.direct(0., &feed, &mut v);
        join::found(&mut v, &feed, &mut watch);
        assert!(watch.auto);
        let (event, at) = watch.subtitle().unwrap();
        let id = event.id;
        let n = event.said.len();
        let peer = event.peer.unwrap();
        let a = crate::location(&feed, event.actor);
        let b = crate::location(&feed, peer);
        assert!((a.lerp(b, 0.5) - v.aim).xz().length() < 0.01);
        let back = Quat::from_rotation_y(v.yaw) * Vec3::Z;
        assert!((a - b).dot(back).abs() < 0.01);
        assert_eq!(at, 0);
        assert_eq!(v.story_room, Some(event.room));
        assert_eq!(v.focus, v.aim);
        assert!(v.zoom < 12.);
        v.zoom = 5.;
        v.yaw = 0.9;
        for line in 1..n {
            v.keyboard = line % 2 == 1;
            watch.direct(line as f64 * LINE_SECONDS, &feed, &mut v);
            assert_eq!(watch.subtitle().map(|(e, at)| (e.id, at)), Some((id, line)));
            assert_eq!((v.zoom, v.yaw), (5., 0.9));
        }
        watch.direct(n as f64 * LINE_SECONDS, &feed, &mut v);
        assert!(watch.subtitle().is_none_or(|(e, _)| e.id != id));
    }

    /// Clicking a speaker or their room while a filmed talk plays opens the
    /// inspector. The words must stay with the pair.
    #[test]
    fn a_click_into_a_filmed_talk_keeps_its_words() {
        use crate::navigation::{Destination, Source, go};
        for place in [false, true] {
            let mut feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::ISLAND), 720);
            feed.input.send(Cmd::Seek(Pursuit::Conversation)).unwrap();
            let start = std::time::Instant::now();
            while feed.view.found.is_none() {
                assert!(start.elapsed().as_secs() < 30);
                std::thread::sleep(std::time::Duration::from_millis(5));
                feed.refresh();
            }
            let mut v = View { quiet_ui: true, cut: true, ..default() };
            let mut watch = observer::Watch::default();
            watch.auto = true;
            watch.cinema = true;
            watch.direct(0., &feed, &mut v);
            join::found(&mut v, &feed, &mut watch);
            let (event, _) = watch.subtitle().expect("filmed talk");
            let (id, actor, room) = (event.id, event.actor, event.room);
            watch.cinema = false;
            let target = if place { finder::Target::Place(room) } else { finder::Target::Resident(actor) };
            go(&mut v, &feed, &mut watch, Destination::Inspect(target), Source::Scene);
            watch.direct(1., &feed, &mut v);
            assert_eq!(watch.subtitle().map(|(e, _)| e.id), Some(id),
                "place {place} auto {} quiet {} follow {} room {:?} keyboard {}",
                watch.auto, v.quiet_ui, v.follow, v.room, v.keyboard);
            // The second line arrives on time with the inspector open.
            watch.direct(LINE_SECONDS + 0.1, &feed, &mut v);
            assert_eq!(watch.subtitle().map(|(e, at)| (e.id, at)), Some((id, 1)));
        }
    }

    #[test]
    fn focusing_on_a_pair_quiets_the_other_conversation() {
        let mut sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let mut cache = bridge::FrameCache::default();
        let (minute, a, b) = (1..=2880).find_map(|minute| {
            sim.advance(minute);
            if !sim.state().events.iter().rev().take_while(|e| e.time == minute)
                .any(|e| e.said.len() >= 2) {
                return None;
            }
            let pairs = live(&bridge::Frame::read_cached(&sim, 0, &mut cache));
            Some((minute, *pairs.first()?, *pairs.get(1)?))
        }).expect("two simultaneous conversations");
        let feed = Feed::from_sim(42, sim, minute);
        let ctx = egui::Context::default();
        let mut positions = vec![None; feed.view.poses.len()];
        for ((i, j, _), x) in [(a, 250.), (b, 750.)] {
            positions[i] = Some(pos2(x, 300.));
            positions[j] = Some(pos2(x + 70., 300.));
        }
        let draw = |view: View| {
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                memory(ctx, |m| m.listen(&feed.view, 0.));
                let painter = ctx.layer_painter(egui::LayerId::background());
                spoken_cues(ctx, &painter, &view, &feed, &positions, None, &mut Vec::new());
            });
            output.shapes.into_iter().filter_map(|s| match s.shape {
                egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                _ => None,
            }).collect::<Vec<_>>()
        };
        for selected in [a.0, b.1] {
            let words = draw(View { follow: true, selected, ..Default::default() });
            // One line up: the speaker's name and what they said.
            assert_eq!(words.len(), 2, "{words:?}");
            let first = &live_words(&feed.view, selected).unwrap().0.said[0];
            assert!(words.contains(&first.text));
        }
        assert_eq!(draw(View::default()).len(), 4);
    }

    /// In a close shot the heads can be far apart or cropped. The words stay.
    #[test]
    fn a_close_shot_keeps_the_words_of_the_pair() {
        let (feed, i, j) = talking();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let screen = egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(1280., 720.));
        let mut clock = 0.;
        let mut words = |view: &View, a: Option<Pos2>, b: Option<Pos2>| {
            let mut positions = vec![None; feed.view.poses.len()];
            positions[i] = a;
            positions[j] = b;
            clock += 0.1;
            let input = egui::RawInput { screen_rect: Some(screen), time: Some(clock), ..Default::default() };
            let output = ctx.run(input, |ctx| {
                memory(ctx, |m| m.listen(&feed.view, clock));
                let painter = ctx.layer_painter(egui::LayerId::background());
                spoken_cues(ctx, &painter, view, &feed, &positions, None, &mut Vec::new());
            });
            output.shapes.iter().filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.visual_bounding_rect()),
                _ => None,
            }).inspect(|rect| assert!(screen.contains_rect(*rect))).count() / 2
        };
        // Following one speaker whose head the close shot crops.
        let follow = View { follow: true, selected: i, ..Default::default() };
        assert_eq!(words(&follow, Some(pos2(500., -90.)), Some(pos2(900., 300.))), 1);
        assert_eq!(words(&follow, None, None), 1);
        // Looking into their room names nobody, and still shows their card.
        let room = View { inspect: true, room: Some(feed.view.poses[i].room), ..Default::default() };
        assert_eq!(words(&room, Some(pos2(400., 300.)), Some(pos2(900., 300.))), 1);
        // Just passing: the line is up though the two are far apart on screen.
        assert!(words(&View::default(), Some(pos2(400., 300.)), Some(pos2(900., 300.))) >= 1);
    }

    #[test]
    fn listening_follows_either_speaker_with_speech_visible() {
        let (feed, i, j) = talking();
        let mut watch = observer::Watch::new(false);
        for who in [i, j] {
            let mut v = View { join: true, conversation_cues: false, atlas: true, ..Default::default() };
            join::watch_activity(&mut v, &feed, &mut watch, Pursuit::Conversation, who);
            assert_eq!(v.selected, who);
            assert!(v.follow && v.conversation_cues && v.zoom <= 38.);
            assert!(!v.join && !v.inspect && !v.atlas);
        }
    }

    #[test]
    fn a_talk_is_read_from_its_first_line_and_kept_after() {
        let (feed, i, j) = talking();
        let (frame, minute) = (&*feed.view, feed.view.minute);
        let mut memory = Memory::default();
        memory.listen(frame, 100.);
        let lines = memory.last(i).unwrap().said.len();
        assert_eq!(memory.last(j).unwrap().with, i);
        assert_eq!(memory.showing(i, 1, minute, 100.).unwrap().1, 1);
        // Lines come one at a time and none is taken away again.
        memory.listen(frame, 100. + LINE_SECONDS * 1.5);
        assert_eq!(memory.showing(j, 1, minute, 100. + LINE_SECONDS * 1.5).unwrap().1, 2);
        let late = 100. + LINE_SECONDS * (lines as f64 + 2.);
        memory.listen(frame, late);
        assert_eq!(memory.showing(i, 1, minute, late).unwrap().1, lines);
        // They part (no frame has them talking any more): the whole
        // exchange stays up a while, then clears, but is still on each
        // speaker's page.
        assert_eq!(memory.showing(i, 1, minute + 9, late + 1.).unwrap().1, lines);
        assert!(memory.showing(i, 1, minute + 9, late + LINGER_SECONDS + 1.).is_none());
        assert!(memory.showing(i, 0, minute + 9, late + 500.).is_none());
        assert_eq!(memory.last(i).unwrap().said.len(), lines);
    }

    #[test]
    fn a_fast_talk_is_whole_once_it_is_over() {
        let (feed, i, _) = talking();
        let mut memory = Memory::default();
        memory.listen(&feed.view, 5.);
        let (heard, said) = memory.showing(i, 600, feed.view.minute, 5.).unwrap();
        assert!((1..=heard.said.len()).contains(&said));
        let lines = heard.said.len();
        let partner = heard.with;
        assert_eq!(memory.showing(i, 600, feed.view.minute + 30, 6.).unwrap().1, lines);
        // Pause as the pair part, switch speakers, then resume slowly.
        for t in 7..60 {
            assert_eq!(memory.showing(partner, 0, feed.view.minute + 30, t as f64).unwrap().1, lines);
        }
        assert_eq!(memory.showing(i, 1, feed.view.minute + 30, 60.).unwrap().1, lines);
        assert!(memory.showing(i, 1, feed.view.minute + 30, 70.).is_none());
    }
}
