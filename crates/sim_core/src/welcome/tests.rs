use super::*;

fn via_save(sim: &Sim) -> Sim {
    let (state, agents) = sim.snapshot();
    Sim::restore(state, agents).expect("a saved supper restores")
}

/// The first natural host on the island with a café near home, a neighbour
/// in another household of the same settlement, and a second neighbour as
/// the control. The host knows only the guest; the guest has no friends.
fn host_guest_control(sim: &mut Sim) -> (Id, Id, Id) {
    let hosts: Vec<Id> = sim
        .active_residents()
        .map(|p| p.id)
        .filter(|&i| sim.natural_host(i) && sim.welcome_venue(i).is_some())
        .collect();
    for host in hosts {
        let d = &sim.s.data;
        let home = d.people[host].home;
        let local = d.district(home);
        let near: Vec<Id> = d
            .people
            .iter()
            .filter(|q| {
                q.is_active()
                    && q.machine.is_none()
                    && !q.tourist
                    && q.age >= 18
                    && q.home != home
                    && d.district(q.home) == local
                    && d.index.larders[q.home].is_some()
            })
            .map(|q| q.id)
            .collect();
        let reachable = |j: Id| {
            let door = d.rooms[d.people[j].home].parent;
            sim.walk_estimate(host, home, door).is_some_and(|w| w <= 25)
        };
        let Some(&guest) = near.iter().find(|&&j| reachable(j)) else {
            continue;
        };
        let Some(&control) = near
            .iter()
            .find(|&&j| j != guest && d.people[j].home != d.people[guest].home)
        else {
            continue;
        };
        sim.edit(host).bonds.clear();
        let b = sim.edit(host).bonds.entry(guest).or_default();
        b.familiar = 3;
        b.trust = 5;
        for x in [guest, control] {
            sim.edit(x).bonds.clear();
        }
        return (host, guest, control);
    }
    panic!("no older, warm resident with a café near home");
}

fn last(sim: &Sim, kind: &str) -> Event {
    sim.s
        .events
        .iter()
        .rev()
        .find(|e| e.system == "welcome" && e.kind == kind)
        .cloned()
        .unwrap_or_else(|| panic!("no welcome {kind} event"))
}

/// Move the clock without running the days between. Anyone whose activity
/// would already have ended stands a minute where they are, so the world
/// still saves and restores as a real one at that time would.
fn jump_to(sim: &mut Sim, t: Minute) {
    sim.s.clock.now = t;
    let stale: Vec<Id> = (0..sim.s.data.people.len())
        .filter(|&i| sim.s.data.people[i].is_active() && sim.get(i).end <= t)
        .collect();
    for i in stale {
        let room = sim.get(i).room;
        sim.start(i, Wait, room, 1);
    }
}

/// A time on a later day when the resident is off shift, in the guest's
/// free hours.
fn free_hour(sim: &mut Sim, i: Id, day: Minute) -> u64 {
    for hour in 10..20 {
        jump_to(sim, day * 1440 + hour * 60);
        if !sim.on_shift(i) {
            return hour;
        }
    }
    panic!("{} works every free hour", sim.s.data.people[i].name);
}

/// An older resident asks a neighbour who lives on their own round, shares a
/// real plate from their larder at the café, and days later that neighbour
/// walks back to look in on them. A neighbour who was never fed has no
/// reason to make the trip. Nothing is told twice across a save.
#[test]
fn a_neighbour_fed_by_an_elder_comes_back_and_one_never_fed_does_not() {
    let mut sim = Sim::new(42, VILLAGE);
    let (host, guest, control) = host_guest_control(&mut sim);
    let d = &sim.s.data;
    let (home, guest_home) = (d.people[host].home, d.people[guest].home);
    let door = d.rooms[guest_home].parent;
    let venue = sim.welcome_venue(host).unwrap();
    assert!(sim.on_their_own(guest), "the guest has no friend");
    assert_eq!(sim.welcome_guest(host), Some((guest, door)));

    // At the door: the guest is in, and this seed has them say yes.
    crate::tests::relocate(&mut sim, guest, guest_home);
    crate::tests::relocate(&mut sim, host, door);
    let now = sim.s.clock.now;
    let social = sim.s.data.people[guest].social;
    sim.s.seed = (0..1000)
        .find(|&s| (draw(s, guest, now + 11) % 100) < (40 + social / 2).clamp(10, 90) as u64)
        .unwrap();
    sim.knock_with_invitation(host, Some(guest));
    let invite = last(&sim, "invited");
    assert_eq!(invite.peer, Some(guest));
    assert_eq!(sim.welcomes()[0].stage, WelcomeStage::Asked);
    assert_eq!(sim.welcome_guest(host), None, "one invitation at a time");

    // Home for the portions: they leave the host's own larder.
    let stew = sim.s.data.item_id("shellfish-stew").unwrap();
    sim.stow_stores(home, stew, 2);
    let before = sim.meals_ready(home);
    crate::tests::relocate(&mut sim, host, home);
    sim.fetch_supper(host);
    let fetched = sim.welcomes()[0].fetched as usize;
    assert!(fetched >= 1);
    assert_eq!(sim.meals_ready(home) + fetched, before);

    // At the café, both there: the guest eats a plate the host carried.
    crate::tests::relocate(&mut sim, guest, venue);
    crate::tests::relocate(&mut sim, host, venue);
    sim.sit_down_to_supper(host);
    let supper = last(&sim, "supper");
    assert_eq!((supper.actor, supper.peer), (host, Some(guest)));
    assert!(supper.parents.contains(&invite.id));
    assert!(supper.detail.contains("shared supper"), "{}", supper.detail);
    assert_eq!(sim.get(guest).act, Eat);
    assert!(sim.get(guest).packed.is_some(), "a real plate in hand");
    let owed = &sim.get(guest).bonds[&host];
    assert_eq!((owed.owed, owed.favor_event), (1, Some(supper.id)));
    assert!(sim.get(control).bonds.get(&host).is_none());
    assert_eq!(
        sim.welcome_guest(host),
        None,
        "the host rests after a supper"
    );
    assert_eq!(sim.welcome_circle(host).len(), 1);

    // A save in between tells nothing twice.
    let mut sim = via_save(&sim);
    assert_eq!(sim.welcomes().len(), 1);
    sim.sit_down_to_supper(host);
    let suppers = sim
        .s
        .events
        .iter()
        .filter(|e| e.kind == "supper" && e.system == "welcome");
    assert_eq!(suppers.count(), 1);

    // Two days on, on a free hour at home: the fed neighbour has a reason
    // to walk over; the control has none.
    let day = sim.s.clock.now / 1440 + 2;
    let hour = free_hour(&mut sim, guest, day);
    for x in [guest, control] {
        let x_home = sim.s.data.people[x].home;
        crate::tests::relocate(&mut sim, x, x_home);
        let a = sim.edit(x);
        a.hunger = 0;
        a.fatigue = 0;
    }
    let host_door = sim.s.data.rooms[home].parent;
    let back = sim
        .welcome_option(guest, CHECK_IN, hour, false)
        .expect("the guest has a reason to look in");
    assert_eq!((back.to, back.peer), (host_door, host));
    assert_eq!(sim.welcome_option(control, CHECK_IN, hour, false), None);

    // At the host's door with the host at home.
    crate::tests::relocate(&mut sim, host, home);
    crate::tests::relocate(&mut sim, guest, host_door);
    sim.look_in(guest, Some(host));
    let visit = last(&sim, "checked in");
    assert_eq!((visit.actor, visit.peer), (guest, Some(host)));
    assert!(visit.parents.contains(&supper.id));
    assert_eq!(
        sim.get(guest).bonds[&host].owed,
        0,
        "the kindness is returned"
    );
    assert!(matches!(
        sim.welcomes()[0].stage,
        WelcomeStage::CheckedIn { supper: s, event } if s == supper.id && event == visit.id
    ));
    let mut sim = via_save(&sim);
    sim.look_in(guest, Some(host));
    let visits = sim
        .s
        .events
        .iter()
        .filter(|e| e.system == "welcome" && e.kind == "checked in");
    assert_eq!(visits.count(), 1, "one visit back per supper");
    assert_eq!(sim.welcome_option(guest, CHECK_IN, hour, false), None);
}

/// The ordinary island, unforced: over eight days older residents ask
/// neighbours round, and some suppers are followed by a visit back. Long;
/// Validation runs it on the pushed commit and reads the printed lines.
#[test]
fn elders_feed_neighbours_in_an_ordinary_run() {
    let mut sim = Sim::new(42, VILLAGE);
    sim.event_capture = Some(crate::events::EventCapture {
        filter: |e| e.system == "welcome",
        captured: Vec::new(),
        last: sim.s.stats.events,
    });
    sim.advance(8 * 1440);
    let events = &sim.event_capture.as_ref().unwrap().captured;
    for e in events {
        eprintln!(
            "day {} {:02}:{:02} {}: {}",
            e.time / 1440 + 1,
            e.time % 1440 / 60,
            e.time % 60,
            e.kind,
            e.detail
        );
    }
    let count = |kind: &str| events.iter().filter(|e| e.kind == kind).count();
    eprintln!(
        "{} knocks, {} suppers, {} missed, {} visits back",
        events
            .iter()
            .filter(|e| matches!(e.kind.as_str(), "invited" | "declined" | "no answer"))
            .count(),
        count("supper"),
        count("missed"),
        count("checked in")
    );
    assert!(
        events.iter().all(|e| sim.natural_host(match e.payload {
            Payload::Welcome { host, .. } => host,
            _ => usize::MAX,
        })),
        "only older, warm residents host"
    );
    assert!(count("supper") >= 1, "no supper was shared in eight days");
    // No host fed more than one guest a day, and nobody was asked twice
    // inside four days by the same host.
    for w in sim.welcomes() {
        let same = sim
            .welcomes()
            .iter()
            .filter(|x| x.host == w.host && x.at.abs_diff(w.at) < CALL_GAP)
            .count();
        assert_eq!(same, 1, "one call a day per host");
    }
}
