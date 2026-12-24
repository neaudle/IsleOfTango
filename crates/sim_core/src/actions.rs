//! Start and finish a resident's actions. Starting claims space or supplies;
//! finishing records the action's effects and frees its reservations.

use super::*;

mod crowd;
#[cfg(test)]
mod door_tests;
#[cfg(test)]
mod seat_tests;

/// How long a resident waits when a plan no longer works, such as when the
/// room filled or an order was already delivered. Use the same wait whichever
/// check notices that the plan can't go ahead.
const FAIL_PAUSE: u64 = 8;

/// Hunger a body works up between two minutes of the island clock. A plate
/// takes off about 205, so at four parts in seven of a minute's worth awake
/// (and a third of that asleep) a day asks for three meals about six hours
/// apart. At one for one it asked for five or six, and the island looked as
/// if it did little but eat. Counted from the clock itself, so short actions
/// lose nothing to rounding.
pub(crate) fn appetite(start: Minute, end: Minute, asleep: bool) -> i32 {
    let per = if asleep { 21 } else { 7 };
    (end * 4 / per - start * 4 / per) as i32
}

impl Sim {
    pub(super) fn fatigue_after(fatigue: i32, act: Act, d: i32) -> i32 {
        if act == Rest {
            (fatigue - d / 2).max(0)
        } else {
            fatigue + d
        }
    }
    pub(super) fn start(&mut self, i: Id, act: Act, target: Id, d: u64) {
        self.start_action(i, act, target, d, false, false);
    }

    fn start_action(
        &mut self,
        i: Id,
        act: Act,
        target: Id,
        d: u64,
        riding: bool,
        reading_allowed: bool,
    ) {
        let now = self.s.clock.now;
        self.return_comic(i);
        self.stow_umbrella(i, self.get(i).room);
        if self.get(i).end > now {
            self.release_road_ride(i, None);
            self.cancel_road_patch(i);
        }
        self.cancel_smokehouse_batch(i);
        self.interrupt_construction_shift(i);
        self.leave_table_game(i);
        self.leave_field_game(i);
        self.pause_tool_lesson(i);
        let d = if act == Work {
            let minutes = self.begin_tool_lesson(i, target).unwrap_or(d);
            self.icon_work_minutes(i, minutes)
        } else {
            d
        };
        // A chore cut short by something else keeps what was done.
        if self.get(i).chore_run.is_some() && self.get(i).end > now {
            self.break_off(i);
        }
        // A seat at a counter belongs to the meal eaten there. Anything else
        // that takes the resident over mid-meal gives the seat back, or the
        // counter would count a diner who has already left.
        let a = self.get(i);
        if a.seat.is_some() && !(act == Eat && target == a.room) {
            let k = self.s.data.counter(a.room);
            self.seats[k] -= 1;
            self.edit(i).seat = None;
        }
        // A meal set aside for eating that is cut short by anything other than
        // eating stays uneaten in the hands; only an Eat holds the reservation.
        if act != Eat && self.get(i).packed.is_some() {
            self.edit(i).packed = None;
        }
        // A body that moves slowly is simply further from everywhere.
        let d = if act == Travel
            && !self.driving_freight(i, self.get(i).room, target)
            && !self.riding_service(i)
            && !riding
        {
            self.walking_party_minutes(i, d)
        } else {
            d
        };
        let d = if act == Travel && self.get(i).icon_battery.returning && !riding {
            d + d.div_ceil(2)
        } else {
            d
        };
        if act == Travel && self.get(i).room != target {
            self.repack_field_tool(i);
            self.return_tools(i, self.get(i).room);
            self.leaving_table(i, self.get(i).room);
            if self.rain_exposed(self.get(i).room) || self.rain_exposed(target) {
                self.dress_for_departure(i);
                self.take_umbrella(i, target, d);
            }
        }
        let session =
            if act == Personal && self.get(i).errand.is_none() && self.get(i).chore_run.is_none() {
                self.leisure_offer(i)
                    .filter(|(h, room, ..)| {
                        *room == target
                            && (self.s.data.hobby(*h).key != "hiking" || !self.needle_peak_capped())
                            && (self.s.data.hobby(*h).key != "comics" || reading_allowed)
                            && (self.s.data.hobby(*h).key != "fishing"
                                || matches!(self.s.data.rooms[*room].portal, Portal::Sea))
                    })
                    .map(|(h, _, minutes, _)| (h, minutes))
            } else {
                None
            };
        let (session, d) = match session {
            Some((h, minutes)) if self.s.data.hobby(h).key == "comics" => {
                let duration = d.min(u64::from(minutes));
                (
                    self.borrow_comic(i, target, duration).then_some(h),
                    duration,
                )
            }
            _ => (session.map(|(h, _)| h), d),
        };
        self.edit(i).session = session;
        if act == Work && self.get(i).room == target {
            self.unpack_field_tool(i, target);
        }
        // The day's pastime minutes are booked when it is taken up, so a
        // session broken off by a chat still counts against the day off.
        if session.is_some() {
            let today = now / 1440;
            let (day, spent) = self.get(i).pastime_today;
            let spent = if day == today { spent } else { 0 };
            self.edit(i).pastime_today = (today, spent.saturating_add(d as u32));
        }
        // An interruption replaces the old turn. Otherwise the resident
        // could wake twice: when the old action ends and when the new one ends.
        let previous_end = self.get(i).end;
        self.s.clock.queue.remove(&(previous_end, i));
        self.s.clock.schedule(now + d, i);
        let a = self.edit(i);
        a.partner = None;
        a.started_talk = false;
        // An interrupted outing must not complete when its replacement ends.
        if act != Personal {
            a.errand = None;
        }
        a.start = now;
        a.end = now + d;
        a.act = act;
        a.activity_reason = None;
        a.target = target;
        // Every new action walks the route unless its departure chose open ground.
        a.crossing = None;
        a.crowd_wait = None;
        a.counter_wait = None;
        if act == Work && self.get(i).room == target {
            self.begin_smokehouse_batch(i);
            self.begin_pot(i);
        }
    }
    /// How long an hour of their own in a room runs: the pastime's minutes
    /// when the pastime is here, else an hour and five.
    pub(super) fn idle_hour_minutes(&self, i: Id, to: Id) -> u64 {
        self.leisure_offer(i)
            .filter(|(_, room, _, _)| *room == to)
            .map_or(65, |(_, _, minutes, _)| minutes.clamp(45, 240) as u64)
    }
    pub(super) fn counter_dish(&self, i: Id, counter: Id) -> Option<Id> {
        let menu = &self.s.data.objects[counter].resolved_meals;
        if menu.is_empty() {
            return None;
        }
        if self.s.data.objects[counter].key == "bay-main"
            && let Some(item) = self.favorite_meal(i)
            && menu.contains(&item)
        {
            return Some(item);
        }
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
        menu.iter().copied().find(|&item| {
            let w = weight(item);
            let hit = pick < w;
            pick = pick.saturating_sub(w);
            hit
        })
    }

    pub(super) fn finish(&mut self, i: Id) {
        let a = self.get(i);
        let (act, old, to, start) = (a.act, a.room, a.target, a.start);
        let d = (a.end - start) as i32;
        assert_eq!(a.end, self.s.clock.now);
        let ride_slot = self.shared_ride(i).map(|(slot, _)| slot);
        let refueling = self.shared_ride(i).is_some_and(|(_, ride)| ride.refueling);
        let parked = self.release_road_ride(i, Some(to));
        let exposed = self.rain_exposed(to) || (act == Travel && self.rain_exposed(old));
        let rain = exposed && (self.weather().precip || self.weather_at(start).precip);
        let wet = rain
            && (act == Travel || !self.construction_shelters(to))
            && !self.wearing_raincoat(i)
            && self.open_umbrella(i).is_none();
        if act == Personal && wet && d >= 30 {
            self.observe_yard_shelter_shortfall(i, to);
        }
        self.settle_hygiene(i, act, to, d as Minute);
        self.soil_clothes(i, act, start, rain);
        self.stow_umbrella(i, to);
        self.finish_gangway_task(i);
        if act == Travel {
            let crossing = self.get(i).crossing;
            match crossing.filter(|&c| self.s.data.crossing_joins(c, old, to)) {
                Some(c) => self.tread_crossing(c),
                None => self.traffic(old, to),
            }
            self.note_ford_resumed(i, to);
            if old != to {
                self.leave_unlifted_parcels(i, old);
            }
            self.use_door(i, old, to);
            self.note_settling_leg(i, to);
            self.reserved[to] -= 1;
            if let Some(ferry) = self.s.data.ferry_between(old, to) {
                self.ferry_reserved[ferry] -= 1;
                self.note_restored_ferry_use(i, ferry, to, false);
                self.ferry_sailed(i, ferry, to, start);
            }
            assert!(
                self.present[old].remove(&i) && self.present[to].insert(i),
                "{} traveled from {} to {} at minute {} with inconsistent room occupancy",
                self.name(i),
                self.s.data.rooms[old].key,
                self.s.data.rooms[to].key,
                self.s.clock.now
            );
            if matches!(self.s.data.rooms[to].portal, Portal::Sea)
                || matches!(self.s.data.rooms[old].portal, Portal::Sea)
            {
                self.arrive_by_boat(i, to, d as u64);
            }
            // A load carried for a deferred job is put down in the room that
            // asked for it, whoever arrives with it.
            if self.get(i).carried.is_some_and(|asked| asked.to == to)
                && !self.carrying_for_construction(i)
            {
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
        let outdoor_rest = act == Rest
            && self.get(i).activity_reason.as_ref().is_some_and(|active| {
                active.reason.room_choice.as_deref() == Some(crate::thermal::COOL_OFF)
            });
        let soaking = act == Rest
            && self.s.data.rooms[old].key == crate::thermal::SPRINGS_ROOM
            && self.get(i).activity_reason.as_ref().is_some_and(|active| {
                active.reason.room_choice.as_deref() == Some(crate::thermal::SPRINGS_SOAK)
            });
        let temp = if soaking {
            self.s.data.bodies[p.body].ideal
        } else if outdoor_rest {
            self.outdoor_rest_temperature(i)
        } else {
            self.temperature(to) + self.stove_warmth_for(i, to)
        };
        let protected = !outdoor_rest
            && (self.s.data.rooms[to].outdoor || (act == Travel && self.s.data.rooms[old].outdoor))
            && self.warm_outerwear(i);
        let ideal = self.s.data.bodies[p.body].ideal;
        if act != Wake {
            self.s.stats.completed += 1;
        }
        // The seated serving was paid for on entry. Packing costs another serving.
        let mut relief = None;
        if act == Eat {
            if let Some(k) = service {
                relief = Some(i32::MAX);
                let hunger_before = self.get(i).hunger;
                if let Some((item, pot)) = self.ladle(i, k) {
                    let food = &self.s.data.items[item];
                    let note = format!("Ate {} at {}", food.name, self.s.data.rooms[old].name);
                    let ate = self.log(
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
                        pot.into_iter().collect(),
                    );
                    if pot.is_some() {
                        self.after_bowl(i, ate, hunger_before);
                        self.think_of_absent(i, k);
                    }
                    self.appreciate_meal(i, item);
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
                    if self.s.data.objects[k].key != BEER_HALL
                        && self.s.stock[k] > reserve
                        && self.packs_today(i)
                        && self.carried_meal(i).is_none()
                        && self.get(i).inventory[item].count < food.stack
                        && self.personal_item_count(i) < capacity.max(usize::from(before_work))
                    {
                        let note =
                            format!("Packed {} at {}", food.name, self.s.data.rooms[old].name);
                        self.take_serving(k);
                        if pot.is_some() {
                            self.pack_from_pot(i);
                        }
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
                let plate = self.edit(i).plate.take().filter(|p| p.item == item);
                relief = Some(self.consume_meal(i, item).expect("reserved meal"));
                // A burnt pot does not win anyone over to the dish.
                if self.taste_plate(i, plate) {
                    self.appreciate_meal(i, item);
                }
            }
        }
        // Sitting up away from home in the small hours is company, not rest:
        // it keeps a body up and does not take the day's tiredness off.
        let small_hours = !(5..22).contains(&(start % 1440 / 60));
        let exertion = if self.construction_worker(i) {
            Work
        } else if act == Rest
            && small_hours
            && self.s.data.household_room(to) != self.s.data.people[i].home
        {
            Personal
        } else {
            act
        };
        let effort = if act == Work {
            self.duty_effort(i)
        } else {
            100
        };
        {
            let a = self.edit(i);
            if a.storm_lodging
                .is_some_and(|bed| bed.room == old && old != to)
            {
                a.storm_lodging = None;
            }
            a.room = to;
            *a.counts.entry(act).or_default() += 1;
            if act != Wake {
                if !machine {
                    a.hunger += appetite(start, start + d as u64, act == Sleep);
                }
                // A break eases fatigue without replacing a night of sleep.
                a.fatigue = Self::fatigue_after(a.fatigue, exertion, d);
                a.cold = (temp - ideal).abs() + if wet { 3 } else { 0 }
                    - if protected {
                        (ideal - temp).clamp(0, 4)
                    } else {
                        0
                    };
                a.strain = (a.strain
                    + match exertion {
                        Work => d * effort / 100,
                        Travel | Assist | MendBoat => d,
                        Rest | Service | Sleep => -3 * d,
                        _ => -d / 2,
                    })
                .max(0);
                if let Some(hunger) = relief {
                    a.hunger = a.hunger.saturating_sub(hunger).max(0);
                }
                if matches!(act, Sleep | Service) {
                    a.fatigue = 0;
                    a.woke = a.end;
                }
                if a.hunger > 430 {
                    a.hungry += 1
                }
                a.mood = (a.mood * 9 + a.emotion * 3) / 10;
                a.emotion /= 2;
            }
        }
        if exposed && matches!(act, Travel | Work) {
            self.weather_outerwear(i, start, rain, act == Work);
        }
        if act == Travel && to != old && to == self.s.data.people[i].home {
            self.hang_outerwear(i, to);
        }
        if act == Travel
            && matches!(self.s.data.rooms[old].portal, Portal::Sea)
            && !matches!(self.s.data.rooms[to].portal, Portal::Sea)
        {
            self.land_boat_catch(i);
        }
        if let Some(kind) = exercise::active(self.get(i)) {
            self.finish_exercise(i, kind, d);
        }
        // What the minutes just spent leave behind in the hands, in the skill,
        // and in the belief in it. A trade is only ever added to; the belief
        // moves both ways, and it is the leisure of the day that builds it.
        self.return_comic(i);
        let session = self.edit(i).session.take();
        let errand = self.edit(i).errand.take();
        let chore = self.edit(i).chore_run.take();
        self.abandon_stale_task(i);
        let only_observed = self.get(i).tool_lesson.active.is_some()
            && !self
                .active_tool_lesson(i)
                .is_some_and(|session| session.practice);
        let family = if machine || act == Wake || only_observed {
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
                if act == Personal && d >= 30 && self.s.data.hobby(hobby).key == "carving" {
                    self.finish_carving(i, to, start);
                }
                let at_venue = self.pastime_venue(i, hobby, to);
                let body = &self.s.data.bodies[self.s.data.people[i].body];
                let (warm, reach, ideal) = (body.warm, body.reach, body.ideal);
                let wet = self.weather().precip
                    && self.s.data.rooms[to].outdoor
                    && !self.construction_shelters(to);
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
        if refueling && let Some(slot) = parked {
            self.fill_road_ride(slot, i);
        }
        self.log(
            i,
            "activity",
            "complete",
            None,
            parked.map_or_else(
                || format!("{act:?}"),
                |slot| {
                    let ride = self.road_rides()[slot];
                    let custody = if ride.owner == Some(i) {
                        "their"
                    } else {
                        "the shared"
                    };
                    format!(
                        "parked {custody} {} at {}",
                        ride.kind.name(),
                        self.s.data.rooms[to].name
                    )
                },
            ),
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
        if act == Personal
            && self.get(i).activity_reason.as_ref().is_some_and(|active| {
                active.start == self.get(i).start
                    && active.reason.provider == ecology::hunting::HUNT
            })
        {
            self.finish_hunt(i);
        }
        if act == Travel {
            self.deliver_hunt(i);
        }
        if matches!(act, Rest | Personal) {
            self.finish_at_wash_house(i, act, to);
            self.finish_wash_water(i, act, to);
        }
        self.pick_up_bulletin(i, to, act == Travel && old != to);
        if act == Travel && old != to {
            self.receive_parcel_at_home(i, old);
        }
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
        if act == MendBoat {
            self.finish_harbor_repair(i);
        }
        if act == Wait {
            self.finish_workshop_step(i);
            self.finish_construction_shift(i);
        }
        self.pause_refit(i);
        self.lapse_repair(i);
        // The end of a consignment stack shelves the bags. It is not a shift:
        // nothing is produced or paid for it.
        let stacked = self.finish_store_stack(i, act, to);
        let shift = act == Work && !stacked;
        if shift && self.second_shift_host(i) == Some(to) {
            // A second-trade shift makes the host's batch and is paid. It
            // teaches no specialty and borrows none of the host's tools.
            self.log_duty(i, d as u64);
            self.work_second_shift(i, to);
            self.pay_shift(i, to, d as u64);
        } else if shift {
            self.apprentice(i, to, d as u64);
            if self.finish_tool_lesson(i) {
                self.pay_shift(i, to, d as u64);
            } else {
                self.log_duty(i, d as u64);
                self.post_kittiwake_outlook(i, to);
                self.complete_work(i, to);
                self.continue_tool_training(i, to);
                self.pay_shift(i, to, d as u64);
                // Ordinary work can take its tool from the room's cabinet.
                self.borrow_tool(i, to);
                self.begin_workshop_repair(i, to);
            }
        }
        if let Some(slot) = ride_slot {
            self.notice_rider_accident(i, slot);
        }
        self.lost_found_here(i);
        self.inquiry_here(i);
        if self.s.data.primary(to) && act == Travel {
            self.observe(i)
        }
    }
    pub(super) fn walking_party_minutes(&self, i: Id, duration: Minute) -> Minute {
        let own = self.paced_minutes(i, duration);
        self.get(i)
            .plan
            .as_ref()
            .filter(|plan| plan.errand.is_some())
            .and_then(|plan| plan.peer)
            .map_or(own, |peer| own.max(self.paced_minutes(peer, duration)))
    }

    pub(super) fn paced_minutes(&self, i: Id, duration: Minute) -> Minute {
        (duration * 100 / self.s.data.bodies[self.s.data.people[i].body].pace.max(25) as u64).max(1)
    }

    /// Paced minutes for the walk as it would be taken if set out on now:
    /// the same steps, open ground included, that departure chooses.
    pub(super) fn travel_minutes(&self, i: Id, mut from: Id, to: Id) -> Minute {
        let act = self
            .agents
            .get(i)
            .and_then(|a| a.plan.as_ref())
            .map(|p| p.act);
        let load = self.load_reason(i, act);
        let mut total = 0;
        for hop in self.hops(i, from, to, load).unwrap_or_default() {
            total += self.paced_minutes(i, self.hop_minutes(i, from, hop));
            from = hop.to;
        }
        total
    }

    /// The kernel's own estimate of a resident's walk between two rooms, at
    /// their pace and in the weather of the moment, or `None` when the rules
    /// of entry leave them no route. Read-only: the doctor buckets homes by it.
    pub fn walk_estimate(&self, i: Id, from: Id, to: Id) -> Option<Minute> {
        self.resident_route(i, from, to, None).ok()?;
        Some(self.travel_minutes(i, from, to))
    }

    /// What fog adds to a crossing this ferry starts now, and what it would
    /// add with Storm Cape Light dark: `(applied, unlit)` minutes, both zero
    /// in clear weather. Under a lit lighthouse the skipper finds the quay in
    /// half the time the fog would otherwise cost. The crossing itself and the
    /// preview's ferry status both read this one rule.
    pub fn ferry_fog_minutes(&self, ferry: Id) -> (Minute, Minute) {
        if !self.weather().fog {
            return (0, 0);
        }
        let delay = self.s.data.ferry_fog_delay(ferry);
        let applied = if self.lighthouse_lit() {
            delay / 2
        } else {
            delay
        };
        (applied, delay)
    }

    /// Unscaled duration of a permitted leg, before applying a resident's pace.
    pub(super) fn leg_minutes(&self, here: Id, next: Id) -> Minute {
        if !self.s.data.adjacent(here, next)
            && let Some(c) = self.s.data.crossing_between(here, next)
        {
            return self.crossing_minutes(c, here);
        }
        if let Some(leg) = self.s.data.ferry_bypass_leg(here, next) {
            return self.weather_drag(regional_minutes(leg.length(), leg.ascent()));
        }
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
                self.s.data.ferry_minutes(ferry) + self.ferry_fog_minutes(ferry).0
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
        if plan.visit.is_some() {
            self.run_visit(i, plan);
        } else {
            self.run_activity_plan(i, plan);
        }
    }

    pub(super) fn free_hall_chair(&self, i: Id, room: Id) -> Option<usize> {
        let mut occupied = [false; HALL_CHAIRS.len()];
        for &j in &self.present[room] {
            if j != i
                && let Some(slot) = self.get(j).hall_chair()
                && let Some(place) = occupied.get_mut(slot)
            {
                *place = true;
            }
        }
        occupied.iter().position(|&taken| !taken)
    }

    pub(super) fn run_activity_plan(&mut self, i: Id, mut plan: Plan) {
        if plan.act == Sleep {
            self.prepare_sleep(i, &mut plan);
        } else if self
            .get(i)
            .storm_lodging
            .is_some_and(|bed| bed.room != self.get(i).room)
        {
            self.edit(i).storm_lodging = None;
        }
        self.turn_back_capped_outing(i, &mut plan);
        let hygiene = plan
            .why
            .as_ref()
            .is_some_and(|why| why.provider == home_rooms::HYGIENE);
        if hygiene && self.defer_hygiene(i, plan.to) {
            self.edit(i).plan = None;
            self.start(i, Wait, self.get(i).room, 1);
            return;
        }
        self.reroute_at_home_door(i, &mut plan);
        if !hygiene
            && plan.act == Rest
            && self.s.data.room_use(plan.to) == RoomUse::Bathroom
            && self.defer_hygiene(i, plan.to)
        {
            self.edit(i).plan = None;
            self.start(i, Wait, self.get(i).room, 1);
            return;
        }
        if !self.wastewater_room_open(plan.to) {
            if plan
                .why
                .as_ref()
                .is_some_and(|why| why.provider == wash_house::BATH)
            {
                return self.wash_turnaway(i);
            }
            return self.fail_access(
                i,
                self.get(i).room,
                plan.to,
                Blocked::WastewaterClosed { room: plan.to },
            );
        }
        self.note_wash_postponement(i, &plan);
        self.note_laundry_shortage(i);
        self.begin_lost_thanks(i, &plan);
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
        let hunt = ecology::hunting::is_hunt(&plan);
        if hunt && !self.check_hunt_leg(i, to) {
            return;
        }
        if plan.act == Work && self.gangway_blocks_shift(i, to) {
            return self.fail(
                i,
                "the ferry shift is suspended while the gangway is broken",
            );
        }
        if Self::field_plan(&plan) && self.take_field_plan(i, &plan) {
            return;
        }
        if plan
            .why
            .as_ref()
            .is_some_and(|why| why.provider == target_range::OFFER)
            && self.take_range_plan(i, &plan)
        {
            return;
        }
        if here != to {
            // One access answer: the permitted route, open ground weighed
            // against it for the first step, and any closure on that step.
            let access = match self.access(i, here, to, Some(plan.act)) {
                Ok(access) => access,
                Err(blocked) => return self.fail_access(i, here, to, blocked),
            };
            let Some((step, open)) = self.crowd_step(i, here, &access) else {
                return self.fail_access(i, here, to, Blocked::NoLink);
            };
            let (next, crossing) = (step.to, step.crossing);
            // A commuter at the stand may wait for the ridge shuttle instead.
            if self.offer_ride(i, &plan, here, next) {
                return;
            }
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
                    if plan.act == Work {
                        self.log(
                            i,
                            "resources",
                            "could not launch",
                            None,
                            format!(
                                "{} stayed at {} because it was too rough to sail to {}.",
                                self.s.data.people[i].name,
                                self.s.data.rooms[here].name,
                                self.s.data.rooms[next].name,
                            ),
                            Payload::Failure,
                            vec![],
                        );
                    }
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
                let availability = self.ferry_leg_availability(here, next, ferry, weather.wind_kmh);
                if access.mode == Mode::Foot
                    && self.s.data.rooms[here].key == "kitt-ferry"
                    && self.kittiwake_outlook_current()
                    && self.check_lookout(i, &plan, here, next, ferry, availability)
                {
                    return;
                }
                if availability == Availability::Unavailable(ServiceReason::HighWind) {
                    let delay = 180 - self.s.clock.now % 180;
                    self.share_hardship(i, weather.wind_kmh);
                    self.fail_after(i, "ferry suspended by wind", delay);
                    if plan.visit.is_some() {
                        self.cancel_visit_journey(i, "high winds suspended the ferry");
                    }
                    if let Some(item) = self.recruit_meal_at_landing(i) {
                        self.run_activity_plan(
                            i,
                            Plan {
                                why: None,
                                act: Eat,
                                to: here,
                                packed: Some(item),
                                peer: None,
                                score: 0,
                                errand: None,
                                chore: None,
                                visit: None,
                            },
                        );
                    }
                    return;
                }
                match availability {
                    Availability::Queueable { retry } => {
                        if self.yield_for_crowd(i, &plan, next, retry, "ferry at capacity") {
                            return;
                        }
                        return self.fail(i, "ferry at capacity");
                    }
                    Availability::Unavailable(ServiceReason::FerryFull) => {
                        return self.fail(i, "ferry at capacity");
                    }
                    Availability::Unavailable(ServiceReason::GangwayBroken) => {
                        return self.fail_access(i, here, to, Blocked::GangwayBroken { ferry });
                    }
                    Availability::Unavailable(ServiceReason::FerryOutOfService) => {
                        return self.fail_access(i, here, to, Blocked::FerryOutOfService { ferry });
                    }
                    _ => {}
                }
            }
            if self.present[next].len() + self.reserved[next] >= capacity {
                if access.mode == Mode::Foot
                    && let Some(retry) = self.room_space_at(next)
                    && self.yield_for_crowd(i, &plan, next, retry, "full room")
                {
                    return;
                }
                if hunt {
                    self.hunt_empty(i, "the next stop on the walk is full");
                }
                return self.fail(i, "full room");
            }
            let companion = plan.peer.filter(|&peer| {
                plan.errand.is_some()
                    && self.get(peer).plan.as_ref().is_some_and(|other| {
                        other.peer == Some(i) && other.errand == plan.errand && other.to == to
                    })
            });
            if access.mode == Mode::Foot
                && crossing.is_none()
                && let Some(retry) = self.passage_clear_at(i, here, next, ferry.is_some(), companion)
            {
                if self.yield_for_crowd(i, &plan, next, retry, "letting others through") {
                    return;
                }
                return self.fail(i, "postponed the trip because the passage stayed crowded");
            }
            let ride = if crossing.is_none() {
                self.choose_road_ride(i, here, next, &plan, &access)
            } else {
                None
            };
            if ride.is_some()
                && let Some((retry, reason)) = self.road_ride_clear_at(here, next)
            {
                if self.yield_for_crowd(i, &plan, next, retry, reason) {
                    return;
                }
                return self.fail(i, "postponed the ride because the road stayed occupied");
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
                None if self.driving_freight(i, here, next) => {
                    (self.s.data.leg(here, next).length() / self.freight_speed(i))
                        .ceil()
                        .max(1.) as u64
                }
                None => self.hop_minutes(i, here, crate::walk::Hop { to: next, crossing }),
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
                self.note_freight_boarding(i);
            }
            if self.s.data.ferry_bypass_leg(here, next).is_some() {
                self.note_ferry_bypass(i, to, self.paced_minutes(i, d));
            }
            let refueling = ride.is_some_and(|(slot, _)| self.wants_road_fuel(slot, next));
            self.pack_laundry(i, &plan);
            self.edit(i).plan = Some(plan);
            self.start_action(
                i,
                Travel,
                next,
                ride.map_or(d, |(_, minutes)| {
                    minutes
                        + if refueling {
                            crate::road_rides::REFUEL_MINUTES
                        } else {
                            0
                        }
                }),
                ride.is_some(),
                false,
            );
            if let Some((slot, _)) = ride {
                let loaded = self.get(i).carried.is_some_and(|c| c.lifted != u64::MAX);
                self.s.road_rides[slot].rider = Some(i);
                self.s.road_rides[slot].loaded = loaded;
                self.s.road_rides[slot].refueling = refueling;
            }
            self.edit(i).crossing = crossing;
            if access.mode == Mode::Foot && boat.is_none() {
                self.count_open_ground(i, here, &access.path, crossing, access.open);
            }
            if let Some(o) = open {
                self.note_open_ground(i, here, o);
            }
            return;
        }
        match plan.why.as_ref().map(|why| why.provider.as_str()) {
            Some(exercise::OFFER) => return self.begin_exercise(i, plan),
            Some(exercise::RECOVERY) => return self.begin_exercise_recovery(i),
            _ => {}
        }
        if plan
            .why
            .as_ref()
            .is_some_and(|why| why.provider == table_game::OFFER)
        {
            return self.take_table_seat(i, plan);
        }
        if plan
            .why
            .as_ref()
            .is_some_and(|why| why.provider == cups::OFFER)
        {
            return self.take_cup_seat(i, plan);
        }
        if hunt {
            return self.begin_hunt(i, plan);
        }
        if plan
            .why
            .as_ref()
            .is_some_and(|why| why.provider == ecology::hunting::RETURN)
        {
            self.deliver_hunt(i);
            self.start(i, Personal, here, 10);
            return;
        }
        if plan.act == Personal
            && plan
                .why
                .as_ref()
                .is_some_and(|why| why.provider == ecology::WILDWATCH)
        {
            return self.observe_wildlife(i, plan);
        }
        if plan.why.as_ref().is_some_and(|why| {
            why.provider == wash_house::BATH || why.provider == wash_house::STOKE
        }) && self.arrive_at_wash_house(i, plan.clone())
        {
            return;
        }
        if self.arrive_for_laundry(i, &plan)
            || self.start_construction_shift(i, &plan)
            || self.arrive_for_wash_water(i, &plan)
            || self.start_cart_step(i, &plan)
            || self.resume_refit(i, &plan)
            || self.arrive_for_checkout(i, &plan)
            || self.start_workshop_step(i, &plan)
        {
            return;
        }
        // The walk to ask for a repair, or to collect one, has arrived.
        if self.pursue_repair(i, &plan) {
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
            if self.get(i).order.is_none() && self.order_offer(i).is_some_and(|run| run.depot == to)
            {
                self.reserve_for_order(i);
            }
            let carried = self.get(i).order;
            if carried.is_some_and(|line| line.from == to) {
                // A depot with nothing to give sends the keeper away empty
                // handed: they stand a moment and go back on the clock.
                if !self.begin_freight_loading(i) && !self.lift_order(i) {
                    self.start(i, Wait, to, FAIL_PAUSE);
                }
            } else if carried.is_some_and(|line| line.to == to) {
                // A ferry consignment for the Island store is set down and
                // stacked over the next minutes, not shelved on arrival.
                if self.begin_store_stack(i, to) {
                    return;
                }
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
            && plan
                .why
                .as_ref()
                .is_some_and(|why| why.provider == swimming::OFFER)
        {
            return self.start_swim(i, here);
        }
        if plan.act == Personal
            && let Some(why) = plan.why.as_ref()
        {
            if why.provider == angling::OFFER {
                return self.start_angling(i, here);
            }
            if why.provider == angling::CREEL {
                return self.land_creel(i, here);
            }
        }
        if self.finish_lost_thanks(i, &plan)
            || self.finish_neighbourly_call(i, &plan)
            || self.finish_welcome(i, &plan)
            || self.finish_trend(i, &plan)
        {
            return;
        }
        if plan.act == Personal
            && plan.errand.is_none()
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
        if plan.act == Work && self.start_road_patch(i, here) {
            return;
        }
        if plan.act == Work && (self.take_parcel_round(i, here) || self.start_cable_haul(i, here)) {
            return;
        }
        let soaking = plan.act == Rest
            && self.s.data.rooms[here].key == crate::thermal::SPRINGS_ROOM
            && plan.why.as_ref().is_some_and(|why| {
                why.room_choice.as_deref() == Some(crate::thermal::SPRINGS_SOAK)
            });
        if soaking
            && (!self.springs_open(i)
                || self.present[here].iter().filter(|&&j| j != i).count() >= 4)
        {
            return self.start(i, Wait, here, FAIL_PAUSE);
        }
        let hall_chair = if plan.act == Rest
            && self.s.data.rooms[here].key == ISLAND_HALL
            && plan.why.as_ref().is_some_and(|why| {
                matches!(why.room_choice.as_deref(), Some(HALL_BREAK | HALL_WARMTH))
            }) {
            let Some(chair) = self.free_hall_chair(i, here) else {
                plan.to = self.s.data.people[i].home;
                plan.why.as_mut().unwrap().room_choice =
                    Some("taking a break at home because the hall chairs are occupied".into());
                return self.run_activity_plan(i, plan);
            };
            // The approach may have changed their temperature before they sat.
            let ideal = self.s.data.bodies[self.s.data.people[i].body].ideal;
            if self.temperature(here) <= self.weather().celsius || self.weather().celsius >= ideal {
                plan.why.as_mut().unwrap().room_choice = Some(HALL_BREAK.into());
            }
            Some(chair)
        } else {
            None
        };
        let p = &self.s.data.people[i];
        let mut carried_portion = None;
        let d = match plan.act {
            Service => {
                assert!(p.machine.is_some() && here == p.home);
                90
            }
            Sleep => {
                let rest = self.s.data.bodies[p.body].sleep;
                // A traveler holding a shuttle seat gets up in time to walk out.
                match self.air_trip_alarm(i, here) {
                    Some(alarm) => rest.min(alarm.saturating_sub(self.s.clock.now).max(1)),
                    None => rest,
                }
            }
            Work => {
                assert!(
                    here == p.job
                        || self.s.data.field_workplace(here, p.job)
                        || self.sea_work_mooring(p.job) == Some(here)
                        || self.second_shift_host(i) == Some(here)
                );
                // The shift is spent on one of the workplace's duties, which
                // sets how long it runs.
                self.prepare_duty(i, here)
            }
            Rest if plan
                .why
                .as_ref()
                .is_some_and(|why| why.provider == tourists::STORY) =>
            {
                return self
                    .listen_to_visitor(i, plan.peer.expect("a visitor story names its speaker"));
            }
            Rest if plan.why.as_ref().is_some_and(|why| {
                matches!(
                    why.provider.as_str(),
                    home_rooms::MORNING_WASH | home_rooms::HYGIENE
                )
            }) && self.s.data.room_use(here) == RoomUse::Bathroom =>
            {
                10
            }
            Rest if soaking => 25,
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
            Personal => self.idle_hour_minutes(i, to),
            Eat => {
                if plan.packed.is_some() || self.s.data.index.counters[here].is_none() {
                    // Legacy v3 plans for home meals have no item ID.
                    let Some(mut item) = plan.packed.or_else(|| self.carried_meal(i)) else {
                        return self.fail(i, "no carried meal");
                    };
                    if self.get(i).inventory[item].count == 0
                        && let Some(k) = self.bag_with(i, item)
                    {
                        self.take_item_from_container(i, item, k);
                    }
                    let my_home = self.s.data.people[i].home;
                    // Someone who walked home for a dish the household ate on
                    // the way takes what the larder holds now.
                    if self.get(i).inventory[item].count == 0
                        && here == my_home
                        && let Some(l) = self.larder(here)
                        && self.fresh_in(l, item) == 0
                        && let Some(other) = self.larder_meal_for(i, here)
                    {
                        item = other;
                    }
                    let larder = self.larder(here).filter(|&l| {
                        here == my_home
                            && self.get(i).inventory[item].count == 0
                            && self.fresh_in(l, item) > 0
                    });
                    if let Some(l) = larder {
                        let older = self.eat_first(l, item);
                        // The portion leaves from the oldest safe lot, so
                        // settle the lots first and read which one that is.
                        self.sync_lots(l, self.s.clock.now);
                        let lot = self.next_lot(l, item);
                        if self.take_item_from_container(i, item, l) {
                            self.edit(i).plate = Some(crate::plate::Plate {
                                item,
                                made: lot.map(|lot| lot.made),
                                batch: lot.and_then(|lot| lot.batch),
                            });
                            if older {
                                self.note_older_portion(i, item, l);
                            }
                        }
                    }
                    if self.s.data.items[item].category != "meal"
                        || self.get(i).inventory[item].count == 0
                    {
                        return self.fail(i, "no carried meal");
                    }
                    // A portion already in the hands keeps the plate it was
                    // taken with; one with no plate is untraced.
                    if self.get(i).plate.is_none_or(|p| p.item != item) {
                        self.edit(i).plate = Some(crate::plate::Plate {
                            item,
                            made: None,
                            batch: None,
                        });
                    }
                    carried_portion = larder.is_none().then_some(item);
                    self.edit(i).packed = Some(item);
                    25
                } else {
                    let k = self.s.data.counter(here);
                    let obj = &self.s.data.objects[k];
                    assert_eq!(obj.room, here);
                    let beer_hall = obj.key == BEER_HALL;
                    if beer_hall && self.s.data.people[i].age < 18 {
                        return self.fail(i, "beer hall service is for adults");
                    }
                    let availability = self.meal_counter_availability(here);
                    if let Availability::Unavailable(reason) = availability
                        && reason != ServiceReason::NoSeats
                    {
                        if self.s.data.primary(here) {
                            let cause = self.counter_closure_detail(reason);
                            self.observe(i);
                            self.defer_counter(i, k);
                            return self.fail(i, &format!("counter closed: {cause}"));
                        }
                        if reason == ServiceReason::NoStock {
                            self.defer_counter(i, k);
                        }
                        return self.fail(i, "no seat or meal");
                    }
                    let (head, count) = self.counter_queue(here);
                    let full = availability == Availability::Unavailable(ServiceReason::NoSeats);
                    if full || head.is_some_and(|(_, first)| first != i) {
                        if obj.slots == 0
                            || (count >= COUNTER_QUEUE_PLACES && self.get(i).counter_wait.is_none())
                        {
                            self.defer_counter(i, k);
                            return self.fail(i, "counter line full");
                        }
                        return self.wait_for_counter(i, plan);
                    }
                    let minutes = obj.minutes;
                    let taken: BTreeSet<_> = self.present[here]
                        .iter()
                        .filter_map(|&j| self.get(j).seat)
                        .collect();
                    let slot = (0..obj.slots).find(|s| !taken.contains(s)).unwrap();
                    self.edit(i).seat = Some(slot);
                    self.take_serving(k);
                    self.seats[k] += 1;
                    if beer_hall
                        && let Some(peer) = self.present[here].iter().copied().find(|&j| {
                            i != j
                                && self.get(j).seat.is_some_and(|s| s / 6 == slot / 6)
                                && self.get(i).bonds.get(&j).is_none_or(|b| b.rift.is_none())
                                && self.get(j).bonds.get(&i).is_none_or(|b| b.rift.is_none())
                        })
                    {
                        let detail = format!(
                            "{} joined {} for supper and beer at the Lantern Beer Hall",
                            self.s.data.people[i].name, self.s.data.people[peer].name
                        );
                        self.log(
                            i,
                            "social",
                            "shared supper",
                            Some(peer),
                            detail,
                            Payload::Exchange {
                                intent: "share supper".into(),
                                aid: None,
                                trust_delta: [0, 0],
                            },
                            vec![],
                        );
                        for (diner, companion) in [(i, peer), (peer, i)] {
                            self.edit(diner)
                                .bonds
                                .entry(companion)
                                .or_default()
                                .familiar += 1;
                        }
                    }
                    self.maybe_set_down(i, here);
                    minutes
                }
            }
            Talk => {
                let peer = plan.peer.unwrap();
                if plan
                    .why
                    .as_ref()
                    .is_some_and(|why| why.provider == crate::romance::PROVIDER)
                {
                    return self.start_romance(i, peer);
                }
                if plan.is_whisper() {
                    return self.keep_whisper(i, peer);
                }
                if plan.is_carry() {
                    return self.keep_carry(i, peer);
                }
                if plan.is_meetup() {
                    return self.keep_meetup(i, peer);
                }
                if plan.is_amends_visit() {
                    if !self.ready(i, peer) {
                        return self.fail(i, "no apology due now");
                    }
                    if self.get(peer).room != here || !self.available(peer) {
                        self.edit(i).last_chat = self.s.clock.now;
                        return self.fail(i, "could not catch them at work to make amends");
                    }
                }
                return self.talk(i, peer);
            }
            MendBoat => return self.start_harbor_repair(i),
            _ => unreachable!(),
        };
        let reading_allowed = plan
            .why
            .as_ref()
            .is_some_and(|why| why.provider == "leisure");
        self.start_action(i, plan.act, to, d, false, reading_allowed);
        if plan.act == Rest && self.s.data.room_use(to) == RoomUse::Bathroom {
            self.note_hygiene(i, to, "wash started", "began washing in");
        }
        self.note_table_break(i, &plan);
        self.note_snow_company(i, &plan);
        if plan.act == Sleep {
            self.note_storm_sleep(i);
            self.note_bed_shortage(i);
            self.note_first_night(i);
        }
        if plan.act == Eat {
            self.note_first_meal(i, carried_portion);
        }
        if plan.act == Work {
            self.note_restored_ferry_use(i, to, to, true);
        }
        let a = self.edit(i);
        a.activity_reason = plan.why.map(|reason| ActivityReason {
            hall_chair,
            act: a.act,
            start: a.start,
            reason,
        });
        if plan.errand.is_some() {
            // A blocked route may have separated the pair along the way.
            let peer = plan.peer.filter(|&j| {
                let b = self.get(j);
                b.room == to
                    && (b.plan.as_ref().is_some_and(|p| {
                        p.peer == Some(i) && p.errand == plan.errand && p.to == to
                    }) || (b.partner == Some(i) && b.errand == plan.errand))
            });
            self.edit(i).partner = peer;
        }
    }
    pub(super) fn counter_queue(&self, room: Id) -> (Option<(Minute, Id)>, usize) {
        let mut head = None;
        let mut count = 0;
        for &i in &self.present[room] {
            if let Some(wait) = &self.get(i).counter_wait {
                let place = (wait.joined, i);
                head = Some(head.map_or(place, |first: (Minute, Id)| first.min(place)));
                count += 1;
            }
        }
        (head, count)
    }

    fn wait_for_counter(&mut self, i: Id, plan: Plan) {
        let now = self.s.clock.now;
        let room = plan.to;
        let prior = self.edit(i).counter_wait.take();
        if prior.is_none() {
            self.log(
                i,
                "activity",
                "queue",
                None,
                "Joined the line for a seat".into(),
                Payload::Activity {
                    act: Wait,
                    object: Some(self.s.data.counter(room)),
                    hobby: None,
                    precip: false,
                },
                vec![],
            );
        }
        let wait = prior.unwrap_or(CounterWait { joined: now, plan });
        self.start(i, Wait, room, 4.min(wait.deadline() - now));
        self.edit(i).counter_wait = Some(wait);
    }

    pub(super) fn continue_counter_wait(&mut self, i: Id) -> bool {
        let Some(wait) = &self.get(i).counter_wait else {
            return false;
        };
        if self.s.clock.now >= wait.deadline() {
            let counter = self.s.data.counter(self.get(i).room);
            self.defer_counter(i, counter);
            self.fail(i, "gave up waiting for a counter seat");
        } else {
            self.run_activity_plan(i, wait.plan.clone());
        }
        true
    }

    fn defer_counter(&mut self, i: Id, k: Id) {
        let now = self.s.clock.now;
        let until = now + 90 + draw(self.s.seed, i, now) % 61;
        self.edit(i).retry_meal.insert(k, until);
    }
    /// Fail a departure the access answer refused, logging the same detail
    /// as ever with the typed reason and destination for observers.
    pub(super) fn fail_access(&mut self, i: Id, from: Id, to: Id, blocked: Blocked) {
        self.cancel_road_patch(i);
        self.cancel_cable_haul(i);
        if let Blocked::FerryOutOfService { .. } = blocked {
            self.note_ferry_turned_back(i, to);
            self.cancel_visit_journey(i, "the ferry was tied up for repair");
        }
        if let Blocked::Flooded { .. } = blocked {
            self.note_flood_turnback(i, to);
        }
        if let Blocked::FordHigh { room } = blocked {
            self.note_ford_turnback(i, from, room, to);
        }
        if let Blocked::GangwayBroken { .. } = blocked {
            let name = &self.s.data.people[i].name;
            self.note_gangway_detour(
                i,
                format!("{name} turns back at the ferry because Lantern Bay’s gangway is broken."),
            );
        }
        self.s.stats.failed += 1;
        self.log(
            i,
            "activity",
            "failed",
            None,
            blocked.detail().into(),
            Payload::Access { from, to, blocked },
            vec![],
        );
        self.start(i, Wait, self.get(i).room, FAIL_PAUSE)
    }

    fn check_lookout(
        &mut self,
        i: Id,
        plan: &Plan,
        here: Id,
        next: Id,
        ferry: Id,
        availability: Availability,
    ) -> bool {
        let now = self.s.clock.now;
        let (retry, queues) = match availability {
            Availability::Available => (now + 2, false),
            Availability::Queueable { retry } => (retry, true),
            Availability::Unavailable(ServiceReason::HighWind) => (now, false),
            _ => return false,
        };
        let wind_warning = queues && self.wind_outlook(retry) > self.s.data.ferry_max_wind(ferry);
        if availability == Availability::Unavailable(ServiceReason::HighWind) || wind_warning {
            let Some(landing) = self
                .s
                .data
                .rooms
                .iter()
                .position(|r| r.key == "kitt-landing")
            else {
                return false;
            };
            if !self.s.data.adjacent(here, landing) {
                return false;
            }
            let reason = if wind_warning {
                "the posted outlook warns of high winds before there is room aboard"
            } else {
                self.share_hardship(i, self.weather().wind_kmh);
                "the crossing is suspended in high winds"
            };
            self.log(
                i,
                "ferry",
                "turned back",
                None,
                format!("{} left the ferry lookout because {reason}.", self.name(i)),
                Payload::Failure,
                vec![],
            );
            if plan.visit.is_some() {
                self.cancel_visit_journey(i, reason);
            }
            self.run_activity_plan(
                i,
                Plan {
                    why: None,
                    act: Rest,
                    to: landing,
                    packed: None,
                    peer: None,
                    score: 0,
                    errand: None,
                    chore: None,
                    visit: None,
                },
            );
            return true;
        }
        if !queues && self.get(i).crowd_wait.is_some_and(|wait| wait.next == next) {
            return false;
        }
        let detail = format!("{} is waiting at the ferry lookout.", self.name(i));
        self.yield_for_crowd(i, plan, next, retry, &detail)
    }

    pub(super) fn fail(&mut self, i: Id, reason: &str) {
        self.fail_after(i, reason, FAIL_PAUSE)
    }
    fn fail_after(&mut self, i: Id, reason: &str, delay: u64) {
        self.cancel_road_patch(i);
        self.cancel_cable_haul(i);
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


/// How a resident usually handles the midday meal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LunchHabit {
    Packs,
    Buys,
    Snacks,
}
