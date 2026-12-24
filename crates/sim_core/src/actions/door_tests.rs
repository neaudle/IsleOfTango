use super::*;

/// Eight residents meet at the café door in the same minute, four going in
/// and four coming out. Each side sends one a minute and nobody waits for the
/// whole walk of someone coming the other way, so within seven minutes all
/// eight are through or on their way. Under the old rule opposing walkers
/// held the door for their entire leg, and at a busy counter residents stood
/// an hour at the door and gave up hungry.
#[test]
fn a_busy_door_lets_both_sides_through() {
    let mut sim = Sim::movement_crowd_scene(false, false);
    let travelers: Vec<Id> = sim.s.assigned.keys().copied().collect();
    assert_eq!(travelers.len(), 8);
    let goals: Vec<Id> = travelers.iter().map(|i| sim.s.assigned[i].to).collect();
    let start = sim.s.clock.now;
    sim.advance(start + 7);
    for (&i, &to) in travelers.iter().zip(&goals) {
        let a = sim.get(i);
        assert!(
            a.room == to || (a.act == Travel && a.target == to),
            "resident {i} is still held at the door: {:?} in {} for {}",
            a.act,
            sim.s.data.rooms[a.room].name,
            sim.s.data.rooms[to].name
        );
    }
    assert!(
        !sim.s
            .events
            .iter()
            .any(|e| e.detail.contains("passage stayed crowded"))
    );
}
