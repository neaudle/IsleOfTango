//! Hill path's last result. The clock here belongs to the spectator.
use super::*;
use sim_core::field_game::{
    play::{self, Happening, MINUTE, P2, TICKS},
    tape::Tape,
};
use std::{collections::VecDeque, sync::Arc};

#[derive(Clone)]
struct Viewer {
    tape: Arc<Tape>,
    cursor: f32,
    running: bool,
    speed: f32,
    play: play::Play,
    trail: VecDeque<P2>,
    selected: Option<u32>,
    center_row: bool,
}

impl Viewer {
    fn open(tape: Arc<Tape>) -> Self {
        let play = tape.minutes[0].play;
        let mut v = Self {
            tape,
            cursor: play.tick as f32,
            running: true,
            speed: 1.,
            play,
            trail: VecDeque::new(),
            selected: None,
            center_row: false,
        };
        let moments = &v.tape.highlights;
        let goal = moments.iter().rev().find(|(_, h)| matches!(h, Happening::Goal { .. }));
        if let Some(&(tick, _)) = goal.or(moments.last()) {
            v.cue(tick);
        }
        v
    }

    fn start(&self) -> u32 {
        self.tape.minutes[0].play.tick
    }

    fn end(&self) -> u32 {
        self.tape.minutes.last().unwrap().play.tick + MINUTE
    }

    fn cue(&mut self, tick: u32) {
        self.cursor = tick.saturating_sub(7 * TICKS).max(self.start()) as f32;
        self.running = true;
        self.selected = Some(tick);
        self.center_row = true;
    }

    fn seek(&mut self) {
        let target = self.cursor as u32;
        let base = self.tape.before(target);
        // Rewind and long seeks cost at most one minute of physics. Even
        // during continuous play, take the new wind and players at the seam.
        if self.play.tick > target || self.play.tick < base.play.tick {
            self.trail.clear();
            self.play = base.play;
        } else if self.play.tick == base.play.tick {
            self.play = base.play;
        }
        while self.play.tick < target {
            self.play.step();
            self.trail.push_back(self.play.ball);
            if self.trail.len() > 24 {
                self.trail.pop_front();
            }
        }
    }

    fn clock(&self, tick: u32) -> String {
        let seconds = (tick - self.start()) / TICKS;
        format!("{:02}:{:02}", seconds / 60, seconds % 60)
    }

    fn draw(&mut self, ui: &mut egui::Ui, d: &sim_core::Content) {
        let end = self.end() as f32;
        if self.running {
            let dt = ui.input(|i| i.stable_dt.min(0.1));
            self.cursor = (self.cursor + dt * TICKS as f32 * self.speed).min(end);
            self.running = self.cursor < end;
            ui.ctx().request_repaint();
        }
        self.seek();
        let [gold, blue] = self.play.score;
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(GOLD, RichText::new(format!("Gold  {gold}")).strong());
            ui.monospace(self.clock(self.play.tick));
            ui.colored_label(BLUE, RichText::new(format!("{blue}  Blue")).strong());
            if ui.button(if self.running { "Pause" } else { "Play" }).clicked() {
                if self.cursor >= end {
                    self.cursor = self.start() as f32;
                }
                self.running = !self.running;
            }
            for (speed, label) in [(0.5, "½×"), (1., "1×"), (4., "4×")] {
                ui.selectable_value(&mut self.speed, speed, label);
            }
        });
        self.pitch(ui, d);
        self.timeline(ui);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Kickoff").clicked() {
                self.cue(self.start());
            }
            if !self.tape.highlights.is_empty() {
                ui.weak("Pick a moment to see the buildup");
            }
        });
        self.moments(ui, d);
    }

    fn timeline(&mut self, ui: &mut egui::Ui) {
        let size = egui::vec2(ui.available_width(), 26.);
        let (r, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        let track = r.shrink2(egui::vec2(7., 10.));
        let p = ui.painter();
        p.rect_filled(track, 3., theme::RAISED);
        let span = self.start() as f32..=self.end() as f32;
        let at = |tick| pos2(egui::remap(tick, span.clone(), track.x_range()), r.center().y);
        for &(tick, event) in &self.tape.highlights {
            if let Happening::Goal { side, .. } = event {
                p.circle_filled(at(tick as f32), 5., team(side));
            }
        }
        p.circle(at(self.cursor), 7., theme::BRIGHT, (1.5, theme::NIGHT));
        if let Some(pos) = response.interact_pointer_pos() {
            self.cursor = egui::remap_clamp(pos.x, track.x_range(), span);
            self.running = false;
            self.selected = None;
        }
    }

    fn moments(&mut self, ui: &mut egui::Ui, d: &sim_core::Content) {
        let tape = self.tape.clone();
        let center = std::mem::take(&mut self.center_row);
        let mut score = [0, 0];
        egui::ScrollArea::vertical().max_height(120.).show(ui, |ui| {
            for &(tick, event) in &tape.highlights {
                let game = tape.before(tick);
                let name = |slot: u8| {
                    game.players[slot as usize].map_or("?", |i| d.people[i].name.as_str())
                };
                let side_of = |slot: u8| game.play.men[slot as usize].side;
                let (side, line) = match event {
                    Happening::Goal { side, scorer, own, assist } => {
                        score[side as usize] += 1;
                        let who = match (own, assist) {
                            (true, _) => format!("Own goal · {}", name(scorer)),
                            (_, Some(a)) => format!("{} from {}", name(scorer), name(a)),
                            _ => name(scorer).to_owned(),
                        };
                        (side, format!("{}–{}   {who}", score[0], score[1]))
                    }
                    Happening::Save { keeper, shooter } => (
                        side_of(keeper), format!("{} saves from {}", name(keeper), name(shooter)),
                    ),
                    Happening::Post { shooter } => (
                        side_of(shooter), format!("{} hits the post", name(shooter)),
                    ),
                    Happening::Trip { down, over } if down == over => (
                        side_of(down), format!("{} trips over their own tail", name(down)),
                    ),
                    Happening::Trip { down, over } => (
                        side_of(down), format!("{} goes over {}’s tail", name(down), name(over)),
                    ),
                    Happening::Clobber { down, by } => (
                        side_of(by), format!("{}’s tail floors {}", name(by), name(down)),
                    ),
                    Happening::Juke { by, on, down: true } => (
                        side_of(by), format!("{} sits {} down", name(by), name(on)),
                    ),
                    Happening::Given { side, by, on, how, .. } => (
                        side,
                        match how {
                            play::How::Dive => format!("Free kick · {} went down by themselves", name(on)),
                            play::How::Sweep => format!("Free kick · {}’s tail on {}", name(by), name(on)),
                            play::How::Barge => format!("Free kick · {} through {}", name(by), name(on)),
                        },
                    ),
                    Happening::PlayOn { by, on, how } => (
                        side_of(on),
                        match how {
                            play::How::Dive => format!("{} dives · “Get up”", name(on)),
                            _ => format!("{} fouled by {} · not given", name(on), name(by)),
                        },
                    ),
                    _ => continue,
                };
                let text = RichText::new(format!("{}    {line}", self.clock(tick))).color(team(side));
                let chosen = self.selected == Some(tick);
                let row = ui.selectable_label(chosen, text);
                if chosen && center {
                    row.scroll_to_me(Some(egui::Align::Center));
                }
                if row.clicked() {
                    self.cue(tick);
                }
            }
        });
    }

    fn pitch(&self, ui: &mut egui::Ui, d: &sim_core::Content) {
        let width = ui.available_width();
        let size = egui::vec2(width, width * 0.67);
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
        let p = ui.painter_at(rect);
        let scale = width / 46.;
        let xy = |x: f32, z: f32| rect.center() + egui::vec2(x, z) * scale;
        let at = |v: P2| xy(v.x, v.z);
        p.rect_filled(rect, 6., theme::NIGHT);
        let chalk = egui::Stroke::new(1_f32, theme::FADED);
        let box_at = |x, z, w, h| {
            let r = egui::Rect::from_two_pos(xy(x, z), xy(w, h));
            p.rect_stroke(r, 0., chalk, egui::StrokeKind::Inside);
        };
        let l = play::HALF_LENGTH;
        let w = play::HALF_WIDTH;
        box_at(-l, -w, l, w);
        for sign in [-1., 1.] {
            let back = (l + play::GOAL_DEPTH) * sign;
            box_at(l * sign, -play::GOAL_HALF, back, play::GOAL_HALF);
            box_at(l * sign, -6., (l - 5.5) * sign, 6.);
        }
        p.line_segment([xy(0., -w), xy(0., w)], chalk);
        p.circle_stroke(rect.center(), 3. * scale, chalk);
        let game = self.tape.before(self.play.tick);
        let mut last = None;
        let possession = (0..play::MOST)
            .find(|&slot| self.play.throw_arms(slot).is_some())
            .map(|slot| slot as u8)
            .or(self.play.held)
            .or(self.play.last);
        let mut hovered = None;
        for (slot, m) in self.play.men.iter().enumerate().filter(|(_, m)| m.on) {
            let pos = at(m.at);
            let color = team(m.side);
            let radius = scale * 0.74;
            p.line_segment([pos, at(m.at - m.vel * 0.24)], (3., color.gamma_multiply(0.55)));
            p.circle(pos, radius, color, (1.5, theme::NIGHT));
            if self.play.keeper(slot) {
                p.circle_stroke(pos, radius + 1., (1., color));
            }
            if let Some(i) = game.players[slot] {
                let player = (pos, &d.people[i].name, color);
                if response.hover_pos().is_some_and(|a| a.distance(pos) < 14.) {
                    hovered = Some(player);
                }
                if possession == Some(slot as u8) {
                    last = Some(player);
                }
            }
        }
        for (k, (a, b)) in self.trail.iter().zip(self.trail.iter().skip(1)).enumerate() {
            let color = theme::BRIGHT.gamma_multiply((k + 1) as f32 / 24.);
            p.line_segment([at(*a), at(*b)], (2., color));
        }
        let ball = at(self.play.ball);
        if let Some((pos, name, color)) = hovered.or(last) {
            let below = pos.y < rect.top() + 30. || (pos.y - ball.y > 9. && pos.y - ball.y < 34.);
            let offset = egui::vec2(0., if below { 19. } else { -19. });
            label(&p, pos + offset, name, color);
        }
        let radius = 4. + self.play.height.clamp(0., 4.);
        p.circle(ball, radius, theme::BRIGHT, (1.5, theme::NIGHT));
    }
}

fn team(side: u8) -> C {
    if side == 0 { GOLD } else { BLUE }
}

fn key() -> egui::Id {
    egui::Id::new("hill path replay")
}

pub(super) fn button(ui: &mut egui::Ui, tape: &Arc<Tape>) {
    let [a, b] = tape.score;
    let text = format!("Replay · Gold {a}–{b} Blue");
    if icons::tinted(ui, Icon::Eye, text, GOLD).clicked() {
        ui.ctx().data_mut(|d| d.insert_temp(key(), Some(Viewer::open(tape.clone()))));
    }
}

pub(super) fn show(ctx: &egui::Context, feed: &Feed, v: &View, project: impl Fn(Vec3) -> Option<Pos2>) {
    if v.quiet_ui && !v.join {
        return;
    }
    if !v.quiet_ui && v.span < 125. && v.embodiment.is_none() && feed.view.field_game.is_none()
        && let Some(tape) = &feed.view.last_match
        && let Some(pos) = project(
            crate::field_game::pitch(&feed.data, tape.minutes[0].room) + Vec3::new(0., 2., -12.),
        )
        && ctx.available_rect().shrink(12.).contains(pos)
    {
        egui::Area::new("Hill path result".into())
            .pivot(egui::Align2::CENTER_CENTER)
            .fixed_pos(pos)
            .show(ctx, |ui| button(ui, tape));
    }
    let Some(mut viewer) = ctx.data_mut(|d| d.remove_temp::<Option<Viewer>>(key()).flatten()) else {
        return;
    };
    let day = viewer.tape.minutes[0].opened / 1440 + 1;
    let mut open = true;
    egui::Window::new(format!("Hill path   ·   Day {day}   ·   Soccer replay"))
        .id(egui::Id::new("Hill path board"))
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .default_pos(ctx.available_rect().center() - egui::vec2(240., 255.))
        .show(ctx, |ui| {
            let width = (ctx.content_rect().height() - 295.).clamp(330., 500.);
            ui.set_width(width.min(ctx.available_rect().width() - 36.));
            viewer.draw(ui, &feed.data);
        });
    if open {
        ctx.data_mut(|d| d.insert_temp(key(), Some(viewer)));
    }
}
