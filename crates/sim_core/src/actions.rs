//! Commit plans, reserve capacity and apply elapsed activity effects.

use super::*;

/// The minutes a resident stands still for when the plan they were walking
/// comes apart on them: a room that turned out full, an order the hand that
/// carried it had already filled. One number for all of them, so a keeper's
/// day does not depend on which hand found the plan had nothing left in it.
const FAIL_PAUSE: u64 = 8;

impl Sim {
    pub(super) fn fatigue_after(fatigue: i32, act: Act, d: i32) -> i32 {
        if act == Rest {
            (fatigue - d / 2).max(0)
        } else {
            fatigue + d
        }
    }
    pub(super) fn start(&mut self, i: Id, act: Act, target: Id, d: u64) {
        let now = self.s.clock.now;
        // A chore cut short by something else keeps what was done.
        if self.get(i).chore_run.is_some() && self.get(i).end > now {
            self.break_off(i);
        }
        // A body that moves slowly is simply further from everywhere.
        let d = if act == Travel {
            self.paced_minutes(i, d)
        } else {
            d
        };
        if act == Travel && self.get(i).room != target {
            self.return_tools(i, self.get(i).room);
        }
        let session =
            if act == Personal && self.get(i).errand.is_none() && self.get(i).chore_run.is_none() {
                self.leisure_offer(i)
                    .filter(|(h, room, ..)| {
                        *room == target
                            && (self.s.data.hobby(*h).key != "fishing"
                                || matches!(self.s.data.rooms[*room].portal, Portal::Sea))
                    })
                    .map(|(h, ..)| h)
            } else {
                None
            };
        self.edit(i).session = session;
        self.s.clock.schedule(now + d, i);
        let a = self.edit(i);
        a.partner = None;
        a.start = now;
        a.end = now + d;
        a.act = act;
        a.target = target;
    }
    pub(super) fn finish(&mut self, i: Id) {
        let a = self.get(i);
        let (act, old, to, d) = (a.act, a.room, a.target, (a.end - a.start) as i32);
        assert_eq!(a.end, self.s.clock.now);
        if act == Travel {
            self.traffic(old, to);
            self.reserved[to] -= 1;
            if let Some(ferry) = self.s.data.ferry_between(old, to) {
                self.ferry_reserved[ferry] -= 1;
            }
            assert!(self.present[old].remove(&i) && self.present[to].insert(i));
            if matches!(self.s.data.rooms[to].portal, Portal::Sea)
                || matches!(self.s.data.rooms[old].portal, Portal::Sea)
            {
                self.arrive_by_boat(i, to, d as u64);
            }
            // A load carried for a deferred job is put down in the room that
            // asked for it, whoever arrives with it.
            if self.get(i).carried.is_some_and(|asked| asked.to == to) {
                self.deliver(i);
            }
            // A part carried for a station's order is put on that station's own
            // shelf, once, whoever walks it over - and by one hand only: when
            // the walk was the order's own plan, that plan is what fills it.
            let a = self.get(i);
            if a.order.is_some_and(|line| line.to == to)
                && !a.plan.as_ref().is_some_and(|plan| plan.act == Supply)
            {
                self.fill_order(i);
            }
        }
        let service = self.get(i).seat.map(|_| self.s.data.counter(old));
        if let Some(k) = service {
            self.seats[k] -= 1;
            self.edit(i).seat = None;
        }
        let p = &self.s.data.people[i];
        let machine = p.machine.is_some();
        let temp = self.temperature(to);
        let ideal = self.s.data.bodies[p.body].ideal;
        if act != Wake {
            self.s.stats.completed += 1;
        }
        // The seated serving was paid for on entry. Packing costs another serving.
        let mut relief = None;
        if act == Eat {
            if let Some(k) = service {
                let menu = &self.s.data.objects[k].resolved_meals;
                relief = Some(i32::MAX);
                if !menu.is_empty() {
                    // A dish is cooked from the day's harvest, so a cook reaches for
                    // it in proportion to how well stocked its scarcest ingredient is.
                    // Pantry fare is always at hand (weight 2), and nothing is ever off the menu.
                    let weight = |m: Id| {
                        self.s.data.items[m]
                            .resolved_ingredients
                            .iter()
                            .map(|&r| {
                                let limit = self.s.data.resources[r].limit;
                                (self.s.resources[r].source * 4 / limit.max(1)).min(3) as u64 + 1
                            })
                            .min()
                            .unwrap_or(2)
                    };
                    let total: u64 = menu.iter().map(|&m| weight(m)).sum();
                    let mut pick = draw(self.s.seed, i, self.s.clock.now) as u64 % total;
                    let item = *menu
                        .iter()
                        .find(|&&m| {
                            let w = weight(m);
                            let hit = pick < w;
                            pick = pick.saturating_sub(w);
                            hit
                        })
                        .unwrap();
                    let food = &self.s.data.items[item];
                    let note = format!("Ate {} at {}", food.name, self.s.data.rooms[old].name);
                    self.log(
                        i,
                        "items",
                        "ate",
                        None,
                        note,
                        Payload::Item {
                            item,
                            container: None,
                            quantity: 1,
                            used: true,
                        },
                        vec![],
                    );
                    let food = &self.s.data.items[item];
                    relief = Some(food.hunger);
                    let reserve = self.s.data.index.diners[self.s.data.district(old)] / 2;
                    // Before a shift even someone without a bag can carry
                    // one wrapped portion. A bag lets them pack at other times.
                    let capacity = self.carried_capacity(i);
                    let (open, work) = self.workday(i);
                    let now = self.s.clock.now % 1440;
                    let before_work = work > 0
                        && now <= open
                        && open - now <= 180
                        && self.s.clock.now / 1440 % 7 < 5;
                    if self.s.stock[k] > reserve
                        && self.packs_today(i)
                        && self.carried_meal(i).is_none()
                        && self.get(i).inventory[item].count < food.stack
                        && self.personal_item_count(i) < capacity.max(usize::from(before_work))
                    {
                        let note =
                            format!("Packed {} at {}", food.name, self.s.data.rooms[old].name);
                        self.draw_food(i, k, true);
                        self.edit(i).inventory[item].count += 1;
                        self.s.stats.item_taken += 1;
                        self.log(
                            i,
                            "items",
                            "packed",
                            None,
                            note,
                            Payload::Item {
                                item,
                                container: None,
                                quantity: 1,
                                used: false,
                            },
                            vec![],
                        );
                    }
                }
            } else if let Some(item) = self.edit(i).packed.take() {
                relief = Some(self.consume_meal(i, item).expect("reserved meal"));
            }
        }
        let effort = if act == Work {
            self.duty_effort(i)
        } else {
            100
        };
        {
            let a = self.edit(i);
            a.room = to;
            *a.counts.entry(act).or_default() += 1;
            if act != Wake {
                if !machine {
                    a.hunger += if act == Sleep { d / 3 } else { d };
                }
                // A break eases fatigue without replacing a night of sleep.
                a.fatigue = Self::fatigue_after(a.fatigue, act, d);
                a.cold = (temp - ideal).abs();
                a.strain = (a.strain
                    + match act {
                        Work => d * effort / 100,
                        Travel | Assist => d,
                        Rest | Service | Sleep => -3 * d,
                        _ => -d / 2,
                    })
                .max(0);
                if let Some(hunger) = relief {
                    a.hunger = a.hunger.saturating_sub(hunger).max(0);
                }
                if matches!(act, Sleep | Service) {
                    a.fatigue = 0
                }
                if a.hunger > 430 {
                    a.hungry += 1
                }
                a.mood = (a.mood * 9 + a.emotion * 3) / 10;
                a.emotion /= 2;
            }
        }
        // What the minutes just spent leave behind in the hands, in the skill,
        // and in the belief in it. A trade is only ever added to; the belief
        // moves both ways, and it is the leisure of the day that builds it.
        let session = self.edit(i).session.take();
        let errand = self.edit(i).errand.take();
        let chore = self.edit(i).chore_run.take();
        self.abandon_stale_task(i);
        let family = if machine || act == Wake {
            None
        } else if act == Personal {
            session.map(|k| self.s.data.hobby(k).domain_index)
        } else {
            self.work_domain(i).map(|d| d.index())
        };
        if let Some(family) = family {
            let builds = family;
            match act {
                Work | Service | Assist => {
                    // A shift at a place that has nothing to do its named duty
                    // with is spent in the dark: the minutes are the body's own
                    // and the trade is not the better for them.
                    if self.light_kept(i, to) {
                        self.practise(i, builds, d as u64);
                        let shown = self.taught_by_ask(i, to);
                        self.mastery(i, builds, d as u64, shown);
                        // The shift is a look at the part before it is worn.
                        self.inspect_duty_part(i, to);
                        // And a kept shift uses the part it was named for: the
                        // lamp that was lit this morning is one lamp poorer.
                        self.spend_duty_part(i, to);
                        if self.keeps_a_light(i, to) {
                            // A lit light is a thing to be proud of.
                            let a = self.edit(i);
                            a.emotion = (a.emotion + 4).min(1000);
                        }
                    } else {
                        self.light_unkept(i, to);
                        let a = self.edit(i);
                        a.emotion = (a.emotion - 6).max(-1000);
                    }
                }
                Personal => {
                    self.take_up(i, builds, d as u64);
                    self.mastery(i, builds, d as u64, true);
                    self.practise(i, builds, d as u64 / 4);
                }
                _ => self.decay(i, builds, d as u64),
            }
            for other in Domain::ALL {
                if other.index() != family {
                    self.neglect(i, other.index(), d as u64);
                }
            }
        }
        // What the minutes of a pastime leave behind is the heart, and the
        // reach of the body for it: the weather, the warmth of the room and the
        // crowd all decide what the minutes were worth. Tiredness is not among
        // it: the island takes the tiredness out of a body in its sleep, and
        // the body that is tired goes to bed.
        if !machine {
            if let Some(hobby) = session {
                let (name, mood) = {
                    let h = self.s.data.hobby(hobby);
                    (h.name.clone(), h.mood)
                };
                let at_venue = self
                    .s
                    .data
                    .hobby(hobby)
                    .venue_room
                    .iter()
                    .any(|&venue| venue == to);
                let body = &self.s.data.bodies[self.s.data.people[i].body];
                let (warm, reach, ideal) = (body.warm, body.reach, body.ideal);
                let wet = self.weather().precip && self.s.data.rooms[to].outdoor;
                // A room that warms the body is a room worth sitting in; a room
                // that chills it is a room the body pays for.
                let chill = (ideal + warm - self.temperature(to)).max(0);
                let crowd = self.present[to].len().min(6) as i32;
                // What the pastime does to the heart is the island's own
                // arithmetic: it moves the emotion of the day, which the
                // resident's mood follows and forgets in its own time. A lift
                // written straight into the mood would feed the score the next
                // pastime is chosen on, and the island would spend its whole
                // day on pastimes and forget to eat.
                let lift = mood as i32 * d / 60 * (100 + 5 * crowd) / 100;
                let cost = (if wet { 16 * d / 60 } else { 0 }
                    + if at_venue { 0 } else { 5 * d / 60 }
                    + chill * d / 120
                    + if reach < 70 { 6 * d / 60 } else { 0 }) as i32;
                self.edit(i).emotion = (self.get(i).emotion + lift - cost).clamp(-1000, 1000);
                self.log(
                    i,
                    "leisure",
                    "leisure",
                    None,
                    format!("{name} at the {}", self.s.data.rooms[to].name),
                    Payload::Activity {
                        act,
                        object: None,
                        hobby: Some(hobby),
                        precip: wet,
                    },
                    vec![],
                );
                self.record_visit(i, lift - cost);
            }
        }
        self.log(
            i,
            "activity",
            "complete",
            None,
            format!("{act:?}"),
            Payload::Activity {
                act,
                object: service,
                hobby: session,
                precip: self.weather().precip,
            },
            vec![],
        );
        if self.s.data.district(old) != self.s.data.district(to) {
            self.s.stats.crossings += 1;
        }
        self.expire_trial(i);
        if let Some(k) = errand
            && act == Personal
        {
            self.complete_errand(i, k, to, d as u64);
        }
        if let Some(k) = chore
            && act == Personal
        {
            self.progress_chore(i, k, d as u64);
        }
        if !machine {
            self.track_in(i, act, d, act == Travel);
            self.settle_home(i, act, to, old);
        }
        self.pick_up_bulletin(i, to, act == Travel && old != to);
        if act == Travel && old != to && self.get(i).postcard.is_some() {
            self.deliver_postcard(i, to);
        }
        if act == Personal {
            self.attend_festival(i, to);
        }
        // Resting at home among the things the island has given you.
        if act == Rest && to == self.s.data.people[i].home {
            let treasures = self.get(i).keepsakes.len().min(3) as i32;
            if treasures > 0 {
                let a = self.edit(i);
                a.emotion = (a.emotion + 2 * treasures).min(1000);
            }
        }
        if act == Wait {
            self.finish_workshop_step(i);
        }
        if act == Work {
            self.apprentice(i, to, d as u64);
            self.log_duty(i, d as u64);
            self.complete_work(i, to);
            self.pay_work(i);
            // The work takes its tool with it, if the tool is in the room's
            // cabinet and the resident's hands are empty of it.
            self.borrow_tool(i, to);
            self.begin_workshop_repair(i, to);
        }
        if self.s.data.primary(to) && act == Travel {
            self.observe(i)
        }
    }
    pub(super) fn paced_minutes(&self, i: Id, duration: Minute) -> Minute {
        (duration * 100 / self.s.data.bodies[self.s.data.people[i].body].pace.max(25) as u64).max(1)
    }

    pub(super) fn travel_minutes(&self, i: Id, mut from: Id, to: Id) -> Minute {
        let mut total = 0;
        for next in self.s.data.route_for(i, from, to).unwrap_or_default() {
            total += self.paced_minutes(i, self.leg_minutes(from, next));
            from = next;
        }
        total
    }

    /// Unscaled duration of a permitted leg, before applying a resident's pace.
    pub(super) fn leg_minutes(&self, here: Id, next: Id) -> Minute {
        let r = &self.s.data.rooms[next];
        let src = &self.s.data.rooms[here];
        let ferry = self.s.data.ferry_between(here, next);
        if matches!(r.portal, Portal::Sea) || matches!(src.portal, Portal::Sea) {
            // An estimate, before anyone has boarded: the fastest boat there is.
            let metres = self.s.data.leg(here, next).length();
            let fog = if self.weather().fog { 5 } else { 0 };
            return (metres / self.nominal_boat_speed()).ceil() as Minute + fog;
        }
        if matches!(r.portal, Portal::Trail) || matches!(src.portal, Portal::Trail) {
            let leg = self.s.data.leg(here, next);
            return self.weather_drag(regional_minutes(leg.length(), leg.ascent()));
        }
        if self.s.data.district(next) != self.s.data.district(here) {
            ferry.map_or(36, |ferry| {
                self.s.data.ferry_minutes(ferry)
                    + if self.weather().fog {
                        // Under a lit lighthouse the skipper finds the quay in
                        // half the time the fog would otherwise cost.
                        let delay = self.s.data.ferry_fog_delay(ferry);
                        if self.lighthouse_lit() {
                            delay / 2
                        } else {
                            delay
                        }
                    } else {
                        0
                    }
            })
        } else {
            self.weather_drag(self.walk_minutes(here, next).unwrap_or_else(|| {
                (((r.x - src.x).abs() + (r.y - src.y).abs() + 30.0 * (r.z - src.z).abs()) / 70.0
                    + 1.0) as u64
            }))
        }
    }

    /// How this resident takes their midday meal, a habit of the person: most
    /// wrap a portion at the counter, some always buy where they are, and some
    /// carry only a snack, a wrapped portion on every other day.
    pub fn lunch_habit(&self, i: Id) -> LunchHabit {
        match draw(self.s.seed, i, 8830) % 100 {
            0..55 => LunchHabit::Packs,
            55..85 => LunchHabit::Buys,
            _ => LunchHabit::Snacks,
        }
    }
    fn packs_today(&self, i: Id) -> bool {
        match self.lunch_habit(i) {
            LunchHabit::Packs => true,
            LunchHabit::Buys => false,
            LunchHabit::Snacks => self.s.clock.now / 1440 % 2 == i as u64 % 2,
        }
    }

    /// A walk takes longer in weather that makes it hard going: a gale in the
    /// face, rain, fog hiding the path, frozen ground.
    pub(super) fn weather_drag(&self, minutes: Minute) -> Minute {
        let w = self.weather();
        let mut pct = 100;
        pct += match w.wind_kmh {
            50.. => 25,
            35.. => 10,
            _ => 0,
        };
        pct += if w.precip { 10 } else { 0 };
        pct += if w.fog { 10 } else { 0 };
        pct += if w.celsius <= 0 { 10 } else { 0 };
        (minutes * pct).div_ceil(100)
    }

    pub(super) fn run_plan(&mut self, i: Id, plan: Plan) {
        if plan.act != Fetch {
            // A load promised for a deferred job is only promised while the
            // walk for it is the plan.
            self.drop_ask(i);
        }
        if plan.act != Supply {
            // A part spoken for at the depot is only spoken for while the walk
            // for it is the plan.
            self.drop_order(i);
        }
        let current_end = self.get(i).end;
        self.s.clock.queue.remove(&(current_end, i));
        let here = self.get(i).room;
        let to = plan.to;
        if here != to {
            let Some(path) = self.s.data.route_for(i, here, to) else {
                return self.fail(i, "no permitted route");
            };
            let next = path[0];
            let sea_destination = matches!(self.s.data.rooms[next].portal, Portal::Sea);
            let capacity = self.s.data.rooms[next].capacity;
            let ferry = self.s.data.ferry_between(here, next);
            let weather = self.weather();
            // A boat does not put out into a sea that is running too high; one
            // already out always comes home.
            let at_sea = sea_destination || matches!(self.s.data.rooms[here].portal, Portal::Sea);
            let mut boat = None;
            if sea_destination {
                // Putting out: a boat has to be lying ready, and fit for the
                // sea as it is.
                if !self.boat_free_at(here) {
                    return self.fail(i, "no boat ready");
                }
                let leisure = plan.act == Personal;
                let next_boat = self.ready_boat_for(here, leisure);
                if self.rough_water(next, next_boat) {
                    let delay = 180 - self.s.clock.now % 180;
                    // Everyone sent back from the slip by the same sea has
                    // taken the same disappointment together.
                    let wind = self.weather().wind_kmh;
                    self.share_hardship(i, wind);
                    return self.fail_after(i, "too rough to put out", delay);
                }
            } else if at_sea {
                boat = self.get(i).boat;
                if boat.is_none() {
                    return self.fail(i, "no boat to come home in");
                }
            }
            if let Some(ferry) = ferry {
                if weather.wind_kmh > self.s.data.ferry_max_wind(ferry) {
                    let delay = 180 - self.s.clock.now % 180;
                    self.share_hardship(i, weather.wind_kmh);
                    return self.fail_after(i, "ferry suspended by wind", delay);
                }
                if self.ferry_reserved[ferry] >= self.s.data.ferry_capacity(ferry) {
                    return self.fail(i, "ferry at capacity");
                }
            }
            if self.present[next].len() + self.reserved[next] >= capacity {
                return self.fail(i, "full room");
            }
            if plan.act == Fetch && self.get(i).carried.is_none() {
                // The ask is written down the moment they set out, with the
                // choice that asked for it as its cause.
                let Some(asked) = self.material_request(i) else {
                    return self.fail(i, "nothing to fetch");
                };
                let request = self.get(i).cause;
                self.edit(i).carried = Some(Carried { request, ..asked });
            }
            if plan.act == Supply && self.get(i).order.is_none() {
                // The depot's own stock is spoken for the moment they set out,
                // with the choice that asked for it as its cause.
                if !self.reserve_for_order(i) {
                    return self.fail(i, "no station order to walk");
                }
            }
            if sea_destination {
                boat = self.board(i, here, plan.act == Personal);
            }
            let d = match boat {
                Some(b) => {
                    let metres = self.s.data.leg(here, next).length();
                    self.sail_minutes(b, metres)
                }
                None => self.leg_minutes(here, next),
            };
            if let Some(b) = boat
                && sea_destination
            {
                self.log(
                    i,
                    "vessel",
                    "voyage",
                    None,
                    format!(
                        "put out from {} to {} in {} ({d} min)",
                        self.s.data.rooms[here].name,
                        self.s.data.rooms[next].name,
                        self.things.name(b)
                    ),
                    Payload::Voyage {
                        thing: b,
                        from: here,
                        to: next,
                        minutes: d,
                    },
                    vec![],
                );
            }
            self.reserved[next] += 1;
            if let Some(ferry) = ferry {
                self.ferry_reserved[ferry] += 1;
            }
            self.edit(i).plan = Some(plan);
            self.start(i, Travel, next, d);
            return;
        }
        if self.start_workshop_step(i, &plan) {
            return;
        }
        if plan.act == Fetch {
            // Arrived where the material was said to lie. What the bench lacks
            // is lifted into the hands, as far as the room still has it.
            match self.get(i).carried.filter(|asked| asked.from == to) {
                Some(asked) => self.lift(i, asked),
                // The load is already in the room that asked for it.
                None if self.get(i).carried.is_some() => self.start(i, Wait, to, 5),
                None => self.fail(i, "nothing to fetch"),
            }
            return;
        }
        if plan.act == Personal && plan.chore.is_some() {
            return self.begin_chore(i, plan);
        }
        if plan.act == Supply {
            // Arrived where the part was said to lie: what the depot gave up is
            // taken in hand, as far as it has given it up. Arrived where the
            // part was asked for, with it in hand: the same walk walked back,
            // and the station's own shelf is filled.
            let carried = self.get(i).order;
            if carried.is_some_and(|line| line.from == to) {
                self.lift_order(i);
            } else if carried.is_some_and(|line| line.to == to) {
                self.fill_order(i);
                // Putting the lamp down, or keeping it because the shelf is
                // full, ends this plan: the keeper goes back on the island's
                // clock for the standing pause the island already gave that
                // minute, so the walk costs them the minute of setting the lamp
                // down and not the rest of their day.
                self.start(i, Wait, to, FAIL_PAUSE);
            } else {
                self.fail(i, "no station order to walk");
            }
            return;
        }
        if plan.act == Personal
            && let Some(j) = plan.peer
            && let Some(origin) = self.get(i).bonds[&j].favor_event
        {
            self.edit(i).bonds.get_mut(&j).unwrap().revisit = None;
            let available = self.present[here].contains(&j) && self.available(j);
            self.log(
                i,
                "social",
                "revisit",
                Some(j),
                format!("looking to repay #{origin}, available {available}"),
                Payload::Revisit { origin, available },
                vec![origin],
            );
            if available {
                return self.talk(i, j);
            }
            self.start(i, Personal, here, 30);
            return;
        }
        let p = &self.s.data.people[i];
        let d = match plan.act {
            Service => {
                assert!(p.machine.is_some() && here == p.home);
                90
            }
            Sleep => self.s.data.bodies[p.body].sleep,
            Work => {
                assert!(here == p.job || self.s.data.field_workplace(here, p.job));
                // The shift is spent on one of the workplace's duties, which
                // sets how long it runs.
                let duty = self.pick_duty(i, here);
                self.edit(i).duty = duty;
                duty.map_or(100, |k| self.s.data.duties[k].minutes)
            }
            Rest => 50,
            // A pastime lasts the hours the day leaves over, and no more: a
            // body that has to be at the mill at six goes home at ten.
            Personal if plan.errand.is_some() => {
                // An errand takes the time its kind takes and is settled
                // when it ends.
                let k = plan.errand.unwrap();
                self.edit(i).errand = Some(k);
                // Where the body has come out to the coast for the day, the
                // minute the outing begins at the water is the minute the pair
                // of them standing there eat off the one packed serving one of
                // them carried out, if they came out with a serving in hand.
                self.share_packed_serving(i);
                self.s.data.errands[k].minutes
            }
            Personal => self
                .leisure_offer(i)
                .filter(|(_, room, _, _)| *room == to)
                .map_or(65, |(_, _, minutes, _)| minutes.clamp(45, 240) as u64),
            Eat => {
                if plan.packed.is_some() || self.s.data.index.counters[here].is_none() {
                    // Legacy v3 plans for home meals have no item ID.
                    let Some(item) = plan.packed.or_else(|| self.carried_meal(i)) else {
                        return self.fail(i, "no carried meal");
                    };
                    if self.get(i).inventory[item].count == 0
                        && let Some(k) = self.bag_with(i, item)
                    {
                        self.take_item_from_container(i, item, k);
                    }
                    let my_home = self.s.data.people[i].home;
                    if self.get(i).inventory[item].count == 0
                        && here == my_home
                        && let Some(l) = self.larder(here)
                    {
                        self.take_item_from_container(i, item, l);
                    }
                    if self.s.data.items[item].category != "meal"
                        || self.get(i).inventory[item].count == 0
                    {
                        return self.fail(i, "no carried meal");
                    }
                    self.edit(i).packed = Some(item);
                    25
                } else {
                    let k = self.s.data.counter(here);
                    let obj = &self.s.data.objects[k];
                    assert_eq!(obj.room, here);
                    if self.s.data.primary(here) && self.closed(self.s.data.district(here)) {
                        self.observe(i);
                        self.defer_counter(i, k);
                        return self.fail(i, "counter closed");
                    }
                    if self.seats[k] >= obj.slots || self.s.stock[k] == 0 {
                        if self.s.stock[k] == 0 {
                            self.defer_counter(i, k);
                            self.went_without(i, k);
                        }
                        return self.fail(i, "no seat or meal");
                    }
                    let minutes = obj.minutes;
                    let taken: BTreeSet<_> = self.present[here]
                        .iter()
                        .filter_map(|&j| self.get(j).seat)
                        .collect();
                    let slot = (0..obj.slots).find(|s| !taken.contains(s)).unwrap();
                    self.edit(i).seat = Some(slot);
                    self.draw_food(i, k, false);
                    self.seats[k] += 1;
                    minutes
                }
            }
            Talk => return self.talk(i, plan.peer.unwrap()),
            _ => unreachable!(),
        };
        self.start(i, plan.act, to, d)
    }
    fn defer_counter(&mut self, i: Id, k: Id) {
        let now = self.s.clock.now;
        let until = now + 90 + draw(self.s.seed, i, now) % 61;
        self.edit(i).retry_meal.insert(k, until);
    }
    pub(super) fn fail(&mut self, i: Id, reason: &str) {
        self.fail_after(i, reason, FAIL_PAUSE)
    }
    fn fail_after(&mut self, i: Id, reason: &str, delay: u64) {
        self.s.stats.failed += 1;
        self.log(
            i,
            "activity",
            "failed",
            None,
            reason.into(),
            Payload::Failure,
            vec![],
        );
        self.start(i, Wait, self.get(i).room, delay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{relocate, room};
    #[test]
    fn offshore_work_waits_when_no_vessel_is_ready() {
        let sim = Sim::new(42, VILLAGE);
        let (mut state, mut agents) = sim.snapshot();
        let sea = state
            .data
            .rooms
            .iter()
            .position(|r| r.key == "sea-south-shoals")
            .unwrap();
        let harbor = state.data.rooms[sea].parent;
        for thing in &mut state.things {
            if state.data.thing_kinds[thing.kind].class == "vessel" {
                thing.left = 0;
            }
        }
        agents[0].room = harbor;
        agents[0].target = harbor;
        agents[0].act = Wait;
        agents[0].plan = None;
        agents[0].seat = None;
        let mut sim = Sim::restore(state, agents).unwrap();
        sim.run_plan(
            0,
            Plan {
                packed: None,
                errand: None,
                chore: None,
                act: Work,
                to: sea,
                peer: None,
                score: 1,
            },
        );
        assert_eq!(sim.get(0).act, Wait);
        assert_eq!(sim.get(0).room, harbor);
        assert!(sim.get(0).boat.is_none());
        assert_eq!(sim.s.events.back().unwrap().detail, "no boat ready");
    }

    #[test]
    fn vertical_and_locked() {
        let mut sim = Sim::new(42, 15);
        let d = &sim.s.data;
        assert_eq!(d.route(12, 0, 12).unwrap(), [8, 0]);
        assert!(d.route(0, 10, 12).is_none());
        assert!(d.route(0, 13, 12).is_none());
        for m in 360..1440 {
            sim.advance(m);
            let pos = sim.position(14);
            if pos.xyz[2] > 0. && pos.xyz[2] < 4. {
                assert_eq!(pos.xyz[0], 260.125);
                return;
            }
        }
        panic!("no stair use")
    }
    #[test]
    fn diners_keep_their_seats_after_departure_and_restore() {
        let mut sim = Sim::new(42, VILLAGE);
        for minute in 1..2880 {
            let prior: Vec<_> = (0..VILLAGE)
                .filter_map(|i| {
                    let a = sim.get(i);
                    a.seat.map(|slot| (i, a.room, slot, a.end))
                })
                .collect();
            sim.advance(minute);
            for &(i, room, slot, end) in &prior {
                if end > minute
                    && prior
                        .iter()
                        .any(|&(_, r, s, t)| r == room && s < slot && t == minute)
                {
                    assert_eq!(sim.get(i).seat, Some(slot));
                    let (state, agents) = sim.snapshot();
                    let copy = Sim::restore(state.clone(), agents.clone()).unwrap();
                    assert_eq!(copy.get(i).seat, Some(slot));
                    let mut invalid = agents;
                    invalid[i].seat = Some(usize::MAX);
                    assert!(Sim::restore(state, invalid).is_err());
                    return;
                }
            }
        }
        panic!("no overlapping meals")
    }
    #[test]
    fn takeaway_needs_surplus_space_and_an_empty_lunch_bag() {
        // A seed in which the resident is one who wraps a portion.
        let seed = (42..)
            .find(|&seed| Sim::new(seed, VILLAGE).lunch_habit(0) == LunchHabit::Packs)
            .unwrap();
        for (stock, loaded, expected) in [(100, false, 1), (1, false, 0), (100, true, 0)] {
            let mut s = Sim::new(seed, VILLAGE);
            let item = s.s.data.objects[0].resolved_meals[0];
            s.edit(0).inventory.fill(ItemStack::default());
            if loaded {
                s.edit(0).inventory[item].count = s.s.data.items[item].stack;
            }
            let before = s
                .get(0)
                .inventory
                .iter()
                .map(|slot| slot.count)
                .sum::<usize>();
            let home = s.get(0).room;
            s.present[home].remove(&0);
            s.present[1].insert(0);
            s.edit(0).room = 1;
            s.s.stock[0] = stock;
            s.s.rebase_food();
            s.run_plan(
                0,
                Plan {
                    packed: None,
                    errand: None,
                    chore: None,
                    act: Eat,
                    to: 1,
                    peer: None,
                    score: 1,
                },
            );
            assert_eq!(s.get(0).act, Eat);
            s.s.clock.now = s.get(0).end;
            s.finish(0);
            assert_eq!(s.s.stock[0], stock - 1 - expected);
            assert_eq!(
                s.get(0)
                    .inventory
                    .iter()
                    .map(|slot| slot.count)
                    .sum::<usize>(),
                before + expected
            );
        }
    }
    #[test]
    fn compete_for_last_meal() {
        let mut s = Sim::new(42, 15);
        s.s.stock[0] = 1;
        s.s.rebase_food();
        for i in 0..2 {
            let end = s.get(i).end;
            s.s.clock.queue.remove(&(end, i));
            let home = s.get(i).room;
            s.present[home].remove(&i);
            s.present[1].insert(i);
            s.edit(i).room = 1;
            s.run_plan(
                i,
                Plan {
                    packed: None,
                    errand: None,
                    chore: None,
                    act: Eat,
                    to: 1,
                    peer: None,
                    score: 1,
                },
            );
        }
        s.check();
        assert_eq!(s.seats[0], 1);
        assert_eq!(s.s.stock[0], 0);
        assert_eq!(s.get(1).act, Wait)
    }
    #[test]
    fn ferry_capacity_is_shared_restored_and_released() {
        let mut sim = Sim::new(42, VILLAGE);
        let ferry = room(&sim.s.data, "bay-ferry");
        let harbor = room(&sim.s.data, "reach-harbor");
        let pier = room(&sim.s.data, "bay-pier-walk");
        sim.s.data.rooms[ferry].ferry.as_mut().unwrap().capacity = 1;
        sim.s.data.rooms[ferry].ferry.as_mut().unwrap().max_wind_kmh = 62;
        relocate(&mut sim, 0, harbor);
        relocate(&mut sim, 1, ferry);
        sim.run_plan(
            0,
            Plan {
                packed: None,
                errand: None,
                chore: None,
                act: Personal,
                to: pier,
                peer: None,
                score: 1,
            },
        );
        let arrival = sim.get(0).end;
        assert_eq!(sim.get(0).act, Travel);
        assert_eq!(sim.get(0).target, ferry);
        assert_eq!(sim.ferry_reserved[ferry], 1);
        sim.run_plan(
            1,
            Plan {
                packed: None,
                errand: None,
                chore: None,
                act: Personal,
                to: harbor,
                peer: None,
                score: 1,
            },
        );
        assert_eq!(sim.get(1).act, Wait);
        assert_eq!(sim.s.events.back().unwrap().detail, "ferry at capacity");

        let (state, mut agents) = sim.snapshot();
        let restored = Sim::restore(state.clone(), agents.clone()).unwrap();
        assert_eq!(restored.ferry_reserved[ferry], 1);
        agents[1].act = Travel;
        agents[1].target = harbor;
        assert!(
            Sim::restore(state, agents)
                .err()
                .unwrap()
                .contains("ferry capacity")
        );

        let end = sim.get(1).end;
        assert!(sim.s.clock.queue.remove(&(end, 1)));
        sim.s.clock.schedule(arrival + 1, 1);
        {
            let agent = sim.edit(1);
            agent.start = 0;
            agent.end = arrival + 1;
            agent.target = ferry;
        }
        sim.advance(arrival);
        assert_eq!(sim.ferry_reserved[ferry], 0);
        sim.check();
    }

    #[test]
    fn wind_suspends_departure_until_next_weather_sample() {
        let mut sim = Sim::new(42, VILLAGE);
        let ferry = room(&sim.s.data, "bay-ferry");
        let harbor = room(&sim.s.data, "reach-harbor");
        let pier = room(&sim.s.data, "bay-pier-walk");
        sim.s.data.rooms[ferry].ferry.as_mut().unwrap().max_wind_kmh = 0;
        relocate(&mut sim, 0, harbor);
        sim.run_plan(
            0,
            Plan {
                packed: None,
                errand: None,
                chore: None,
                act: Personal,
                to: pier,
                peer: None,
                score: 1,
            },
        );
        assert_eq!(sim.get(0).act, Wait);
        assert_eq!(sim.get(0).end, 180);
        assert_eq!(sim.ferry_reserved[ferry], 0);
        assert_eq!(
            sim.s.events.back().unwrap().detail,
            "ferry suspended by wind"
        );
    }

    #[test]
    fn fog_delay_is_fixed_when_a_ferry_trip_starts() {
        let seed = (0..100)
            .find(|&seed| Sim::new(seed, VILLAGE).weather().fog)
            .expect("a seeded sample with fog");
        let mut sim = Sim::new(seed, VILLAGE);
        let ferry = room(&sim.s.data, "bay-ferry");
        let harbor = room(&sim.s.data, "reach-harbor");
        let pier = room(&sim.s.data, "bay-pier-walk");
        let service = sim.s.data.rooms[ferry].ferry.as_mut().unwrap();
        service.max_wind_kmh = 62;
        service.fog_delay_minutes = 17;
        assert!(sim.weather().fog);
        relocate(&mut sim, 0, harbor);
        sim.run_plan(
            0,
            Plan {
                packed: None,
                errand: None,
                chore: None,
                act: Personal,
                to: pier,
                peer: None,
                score: 1,
            },
        );
        assert_eq!(sim.get(0).act, Travel);
        assert_eq!(sim.get(0).end - sim.get(0).start, 53);
        let (state, agents) = sim.snapshot();
        let restored = Sim::restore(state, agents).unwrap();
        assert_eq!(restored.get(0).end - restored.get(0).start, 53);
    }
}

/// How a resident usually handles the midday meal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LunchHabit {
    Packs,
    Buys,
    Snacks,
}

#[cfg(test)]
mod lunch_tests {
    use super::*;
    #[test]
    fn residents_differ_in_how_they_take_lunch_and_buyers_never_wrap_a_portion() {
        let mut sim = Sim::new(42, VILLAGE);
        let habits: Vec<_> = (0..VILLAGE).map(|i| sim.lunch_habit(i)).collect();
        for h in [LunchHabit::Packs, LunchHabit::Buys, LunchHabit::Snacks] {
            assert!(habits.iter().filter(|&&x| x == h).count() >= 5, "{h:?}");
        }
        let mut wrapped = [0u32; 3];
        let mut last = 0;
        for day in 1..=20 {
            sim.advance(day * 1440);
            let seen = last;
            last = sim.s.stats.events;
            for e in sim
                .s
                .events
                .iter()
                .filter(|e| e.id > seen && e.kind == "packed")
            {
                let k = match habits[e.actor] {
                    LunchHabit::Packs => 0,
                    LunchHabit::Buys => 1,
                    LunchHabit::Snacks => 2,
                };
                wrapped[k] += 1;
            }
        }
        assert_eq!(wrapped[1], 0, "a buyer wrapped a portion");
        assert!(wrapped[0] > 0, "{wrapped:?}");
    }
}
