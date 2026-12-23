use sim_core::{Event, Owner, Payload, Place, Sim, SledgeRefit, VILLAGE};

/// The refitted hand sledge goes back to work: a Reach hand signs it out of
/// the workshop tool cabinet, cuts basalt with it at the Cut, and hangs it
/// back up, and the run records its wear and the basalt it brought in.
#[test]
fn refitted_sledge_cuts_basalt_and_comes_back_to_the_cabinet() {
    let (mut state, agents) = Sim::new(42, VILLAGE).snapshot();
    // Keep the crew on hand loads for this check of the cutter's return.
    // A working cart would pool the cut for a separate trip to the store.
    let cart = state.data.item_id("hand-cart").unwrap();
    state.things.retain(|thing| thing.item != Some(cart));
    state
        .data
        .recipes
        .retain(|recipe| recipe.output_item != cart);
    let mut sim = Sim::restore(state, agents).unwrap();
    let piece = sim
        .snapshot()
        .0
        .things
        .into_iter()
        .find(|r| r.refit == Some(SledgeRefit::Loose))
        .unwrap();
    let serial = piece.serial;
    let Place::Stored(cabinet) = piece.place else {
        panic!("the sledge starts in the cabinet");
    };
    let basalt = sim
        .state()
        .data
        .resources
        .iter()
        .position(|r| r.key == "basalt")
        .unwrap();
    let field = sim.state().data.resources[basalt].field.unwrap();

    let mut seen = 0;
    let mut trace = Vec::<Event>::new();
    let returned = loop {
        sim.advance(sim.state().clock.now + 10);
        for e in sim.state().events.iter().skip_while(|e| e.id <= seen) {
            let ours = match &e.payload {
                Payload::SledgeRefit { thing, .. } => *thing == serial,
                Payload::Harvest {
                    resource: Some(r), ..
                }
                | Payload::Haul { resource: r, .. }
                | Payload::ToolCheckout { resource: r, .. } => *r == basalt,
                _ => false,
            };
            if ours {
                trace.push(e.clone());
            }
        }
        seen = sim.state().stats.events;
        if let Some(e) = trace.iter().find(|e| {
            e.kind == "return"
                && matches!(e.payload, Payload::ToolCheckout { thing, cut, .. }
                    if thing == serial && cut > 0)
        }) {
            break e.clone();
        }
        assert!(
            sim.state().clock.now < 45 * 1440,
            "no sledge trip to the cut. Sledge: {:?}. Sledge milestones: {:?}. Recent basalt work: {:?}",
            sim.thing(serial),
            trace
                .iter()
                .filter(|e| match e.payload {
                    Payload::SledgeRefit { thing, .. } | Payload::ToolCheckout { thing, .. } => {
                        thing == serial
                    }
                    _ => false,
                })
                .take(12)
                .map(|e| (e.time, e.detail.as_str()))
                .collect::<Vec<_>>(),
            recent_work(trace.iter(), u64::MAX)
        );
    };
    if let Some(path) = std::env::var_os("SLEDGE_CUT_TRACE") {
        let lines: Vec<_> = trace
            .iter()
            .map(|e| serde_json::to_string(e).unwrap())
            .collect();
        std::fs::write(path, lines.join("\n")).unwrap();
    }

    // The refit was delivered first, then the same sledge was signed out.
    let delivered = trace
        .iter()
        .position(|e| {
            e.kind == "deliver"
                && matches!(e.payload, Payload::SledgeRefit { thing, .. } if thing == serial)
        })
        .unwrap();
    let out = trace
        .iter()
        .rposition(|e| {
            e.kind == "checkout"
                && e.id < returned.id
                && matches!(e.payload, Payload::ToolCheckout { thing, .. } if thing == serial)
        })
        .expect("signed out of the cabinet");
    assert!(delivered < out);
    let checkout = &trace[out];
    let worker = checkout.actor;
    assert_eq!(returned.actor, worker);
    let Payload::ToolCheckout {
        uses_left: uses_out,
        field: to,
        ..
    } = checkout.payload
    else {
        unreachable!()
    };
    assert_eq!(to, field);

    // At the cut, by the same hand, with the sledge in hand.
    let cuts: Vec<_> = trace[out..]
        .iter()
        .filter(|e| e.kind == "harvest" && e.actor == worker && e.time <= returned.time)
        .collect();
    assert!(!cuts.is_empty());
    let with_sledge: Vec<_> = cuts
        .iter()
        .filter_map(|e| match e.payload {
            Payload::Harvest {
                kg,
                tool: Some(tool),
                tool_container: None,
                ..
            } if tool == piece.item.unwrap() => Some((e.room, kg)),
            _ => None,
        })
        .collect();
    assert!(!with_sledge.is_empty(), "the sledge did the cutting");
    assert!(with_sledge.iter().all(|&(room, _)| room == field));

    // Back in the cabinet, worn by the shifts it cut, with the basalt recorded.
    let Payload::ToolCheckout {
        uses_left,
        cut,
        carried,
        ..
    } = returned.payload
    else {
        unreachable!()
    };
    assert!(uses_out - uses_left >= with_sledge.len() as i32);
    assert_eq!(
        cut as usize,
        with_sledge.iter().map(|&(_, kg)| kg).sum::<usize>()
    );
    let stock = &sim.state().resources[basalt];
    assert!(
        carried > 0 && carried <= cut as usize,
        "{} Cut {cut} kg and carried {carried} kg. At the next sample the field has {} kg gathered and the store holds {} kg (capacity {:?}). Recent basalt work before return: {:?}",
        returned.detail,
        stock.gathered,
        stock.stored,
        sim.state().data.resources[basalt].storage_capacity,
        recent_work(trace.iter(), returned.id)
    );
    assert_eq!(returned.room, sim.state().data.people[worker].job);
    assert!(
        returned
            .detail
            .contains("back in the Workshop tool cabinet")
    );
    let Payload::ToolCheckout { thing, .. } = returned.payload else {
        unreachable!()
    };
    assert_eq!(thing, serial);
    let home = sim.thing(serial).unwrap();
    assert_eq!(home.owner, piece.owner);
    let later = sim.state().events.iter().any(|e| {
        e.time > returned.time
            && matches!(e.payload, Payload::Object { thing, .. }
                | Payload::ToolCheckout { thing, .. } if thing == serial)
    });
    assert!(
        later || matches!(home.place, Place::Stored(c) if c == cabinet),
        "the sledge is back in the cabinet: {:?}",
        home.place
    );
    if !later {
        assert_eq!(home.loan, None);
    }
}

fn recent_work<'a>(
    events: impl DoubleEndedIterator<Item = &'a Event>,
    before: u64,
) -> Vec<(u64, &'a str)> {
    let mut recent: Vec<_> = events
        .rev()
        .filter(|event| event.id < before)
        .take(12)
        .map(|event| (event.time, event.detail.as_str()))
        .collect();
    recent.reverse();
    recent
}

#[test]
fn workshop_tools_return_to_the_cabinet_over_ten_days() {
    let mut sim = Sim::new(42, VILLAGE);
    let (cabinet, storage) = sim
        .state()
        .data
        .containers
        .iter()
        .enumerate()
        .find(|(_, storage)| storage.key == "reach-tool-cabinet")
        .unwrap();
    let workshop = storage.room.unwrap();
    let mut seen = 0;
    let mut returns = 0;
    while sim.state().clock.now < 10 * 1440 {
        sim.advance(sim.state().clock.now + 10);
        for event in sim
            .state()
            .events
            .iter()
            .skip_while(|event| event.id <= seen)
        {
            match event.payload {
                Payload::Object {
                    item: Some(item),
                    from: Place::Carried(_),
                    to,
                    owner: Owner::Workplace(room),
                    ..
                } if room == workshop
                    && sim.state().data.items[item].work_room == Some(workshop) =>
                {
                    assert_ne!(to, Place::Room(workshop), "{}", event.detail);
                    returns += usize::from(to == Place::Stored(cabinet));
                }
                Payload::ToolCheckout { .. }
                    if event.kind == "return" && event.room == workshop =>
                {
                    assert!(
                        event.detail.contains("back in the Workshop tool cabinet"),
                        "{}",
                        event.detail
                    );
                    returns += 1;
                }
                _ => {}
            }
        }
        seen = sim.state().stats.events;
    }
    assert!(
        returns > 0,
        "the ordinary run must exercise workshop tool returns"
    );
}
