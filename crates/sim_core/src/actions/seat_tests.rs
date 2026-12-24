use super::*;

/// Seats a resident at a meal counter the way the counter itself does, then
/// calls them away mid-meal. Seed 42 broke its seat invariant on day 12 when
/// a diner was sent to the Infirmary this way and kept the seat.
#[test]
fn a_meal_cut_short_gives_its_seat_back() {
    let mut sim = Sim::new(42, VILLAGE);
    let d = &sim.s.data;
    let (room, k) = (0..d.rooms.len())
        .find_map(|r| d.index.counters[r].map(|k| (r, k)))
        .expect("a room with a meal counter");
    let away = (0..d.rooms.len())
        .find(|&r| r != room && d.index.counters[r].is_none())
        .unwrap();
    let i = 0;
    let old = sim.get(i).room;
    sim.present[old].remove(&i);
    sim.present[room].insert(i);
    {
        let a = sim.edit(i);
        a.room = room;
        a.target = room;
        a.plan = None;
    }
    let seat_violations = |sim: &Sim| {
        sim.audit()
            .iter()
            .map(ToString::to_string)
            .filter(|v| v.contains("seat"))
            .collect::<Vec<_>>()
    };

    sim.edit(i).seat = Some(0);
    sim.seats[k] += 1;
    sim.start(i, Eat, room, 30);
    assert_eq!(sim.get(i).seat, Some(0), "starting the meal keeps the seat");
    assert!(seat_violations(&sim).is_empty(), "{:?}", seat_violations(&sim));

    sim.reserved[away] += 1;
    sim.start(i, Travel, away, 5);
    assert_eq!(sim.get(i).seat, None);
    assert_eq!(sim.seats[k], 0);
    assert!(seat_violations(&sim).is_empty(), "{:?}", seat_violations(&sim));
}
