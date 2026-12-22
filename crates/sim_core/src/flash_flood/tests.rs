use super::*;

/// Seed 108 is an ordinary seed whose first two heavy-rain gales come early:
/// day 5 (23 mm) and day 15 (20 mm). Nothing here forces either one.
const SEED: u64 = 108;

fn first_gale(seed: u64, heavy: bool) -> Spell {
    (0..40)
        .filter_map(|w| storms::spell_in(seed, w))
        .find(|s| {
            s.kind == SpellKind::Gale
                && (geography::rain_mm(seed, s.starts / 1440) >= HEAVY_MM) == heavy
        })
        .expect("the seed has such a gale in its first months")
}

#[test]
fn streams_cross_walked_sections_on_the_shipped_island() {
    let sim = Sim::new(SEED, VILLAGE);
    let sites = sim.flood_sites();
    assert!(
        !sites.is_empty(),
        "no drawn stream crosses a walked section"
    );
    for site in sites {
        assert!(site.cells >= STREAM_CELLS);
        assert!(site.section < sim.s.data.streets().len());
    }
    // A gale with ordinary rain is no flood trigger.
    let dry = first_gale(SEED, false);
    assert!(sim.flooding_gales(dry.starts).all(|s| s != dry));
}

#[test]
fn a_heavy_rain_gale_cuts_one_crossing_until_it_drains_and_is_patched() {
    let spell = first_gale(SEED, true);
    assert_eq!(spell.starts / 1440, 5);
    let mut sim = Sim::new(SEED, VILLAGE);
    sim.advance(spell.starts);
    assert!(sim.flash_floods().is_empty(), "no flood before the gale");
    let (state, agents) = sim.snapshot();
    let mut control = Sim::restore(state, agents).unwrap();
    control.suppress_flash_floods();
    // The flood's own steps and the road crew's patches are told long after
    // the rolling event ring has moved past them, so keep them as they land.
    sim.event_capture = Some(crate::events::EventCapture {
        filter: |e| e.system == "flood" || (e.system == "roads" && e.kind == "repair"),
        captured: Vec::new(),
        last: sim.s.stats.events,
    });

    let rising = spell.starts + RUNOFF_LAG;
    for s in [&mut sim, &mut control] {
        s.advance(rising + 1);
        s.check();
    }
    let flood = sim
        .open_flash_flood()
        .expect("the gale floods a crossing")
        .clone();
    assert_eq!((flood.spell, flood.stage()), (spell, FloodStage::Flooded));
    assert!(control.flash_floods().is_empty());
    let site = sim
        .flood_sites()
        .iter()
        .find(|s| s.section == flood.section)
        .expect("the flood is at a surveyed crossing");
    assert!(site.cells >= STREAM_CELLS);
    // Somebody standing at the hub is refused that one leg, by name, while
    // the matched control lets the same walker go.
    let d = &sim.s.data;
    let leg = (0..d.rooms.len()).find(|&r| {
        let hub = d.rooms[r].parent;
        hub != r && d.approach(r, hub).contains(&flood.section)
    });
    let (r, hub) = leg.map(|r| (r, d.rooms[r].parent)).unwrap();
    let walker = d
        .active_residents()
        .map(|p| p.id)
        .find(|&p| sim.access(p, hub, r, None).err() == Some(Blocked::Flooded { room: r }))
        .expect("someone at the hub is turned back by the water");
    assert!(control.access(walker, hub, r, None).is_ok());

    // A save and reload mid-flood carries the same incident, once.
    let encoded = serde_json::to_vec(&sim.snapshot()).unwrap();
    let (state, agents) = serde_json::from_slice(&encoded).unwrap();
    let mut reloaded = Sim::restore(state, agents).unwrap();
    let after = flood.recedes + 1;
    for s in [&mut sim, &mut reloaded] {
        s.advance(after);
        s.check();
    }
    assert_eq!(sim.flash_floods(), reloaded.flash_floods());
    let captured = &sim.event_capture.as_ref().unwrap().captured;
    let flooded: Vec<u64> = captured
        .iter()
        .filter(|e| e.kind == "flooded")
        .map(|e| e.id)
        .collect();
    assert_eq!(flooded, vec![flood.id]);
    let flood = sim.flash_floods().last().unwrap().clone();
    assert!(flood.receded > 0);
    if sim.s.data.streets()[flood.section].road {
        // The scour is the road crew's ordinary work, reported by the receding.
        let surface = sim.s.surfaces[flood.section];
        assert!(surface.wear >= ROAD_WORN || flood.reopened > 0);
        // Walkers may cross again once the water is down.
        assert_ne!(
            sim.access(walker, hub, r, None).err(),
            Some(Blocked::Flooded { room: r })
        );
    }

    // Within a few days the crossing is open to everyone, and the reopening
    // names the patch (or says honestly that nobody laid one).
    sim.advance(after + UNPATCHED_LIMIT + 1440);
    sim.check();
    let flood = sim.flash_floods()[0].clone();
    assert_eq!(flood.stage(), FloodStage::Reopened);
    if let Some(patcher) = flood.repaired_by {
        let repair = sim
            .event_capture
            .as_ref()
            .unwrap()
            .captured
            .iter()
            .find(|e| e.id == flood.repair)
            .expect("the patch that reopened the crossing was logged");
        assert_eq!(repair.actor, patcher);
        assert!(repair.parents.contains(&flood.receded));
    }

    // The second heavy-rain gale of the seed floods again, as its own incident.
    sim.advance(16 * 1440);
    sim.check();
    let floods = sim.flash_floods();
    assert_eq!(floods.len(), 2, "{floods:?}");
    assert_ne!(floods[0].spell, floods[1].spell);
    assert_eq!(floods[1].spell.starts / 1440, 15);
}
