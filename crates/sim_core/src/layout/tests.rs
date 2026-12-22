use super::*;
#[test]
fn reject_bad_references() {
    let data = Sim::new(42, VILLAGE).s.data;
    for change in [
        (|d: &mut Content| d.rooms[1].key = d.rooms[0].key.clone()) as fn(&mut Content),
        |d| d.settlements[1].key = d.settlements[0].key.clone(),
        |d| d.objects[0].key = d.objects[1].key.clone(),
        |d| d.objects[0].location = "missing".into(),
        |d| d.rooms[1].town.clear(),
        |d| d.settlements[1].primary = d.settlements[0].primary.clone(),
        |d| d.settlements[1].backup = "missing".into(),
        |d| d.settlements[0].visit.clear(),
        |d| d.rooms[2].parent = d.rooms.len(),
        |d| d.people[0].home = d.rooms.len(),
        |d| d.objects[0].tables.clear(),
        |d| d.objects[0].tables[1] = [99., 0.],
        |d| d.objects[0].tables[0] = d.objects[0].tables[1],
        |d| d.items[0].key = d.items[1].key.clone(),
        |d| {
            d.items
                .iter_mut()
                .find(|item| item.key == "groundfish-net")
                .unwrap()
                .workplace = Some("missing".into())
        },
        |d| {
            d.items
                .iter_mut()
                .find(|item| item.key == "groundfish-net")
                .unwrap()
                .workplace = Some("reach-cafe".into())
        },
        |d| {
            d.items
                .iter_mut()
                .find(|item| item.key == "groundfish-net")
                .unwrap()
                .uses = 0
        },
        |d| {
            let net = d
                .items
                .iter_mut()
                .find(|item| item.key == "groundfish-net")
                .unwrap();
            net.harvest_bonus = 0;
            net.components.clear();
        },
        |d| d.items[0].harvest_bonus = 1,
        |d| d.resources[0].work = d.rooms.len(),
        |d| {
            let work = d.resources[0].work;
            d.resources[1].work = work;
        },
        |d| d.resources[0].daily_use = 1,
        |d| d.resources[0].destination = Some("missing".into()),
        |d| d.resources[0].destination = Some("reach-cooperative".into()),
        |d| {
            d.rooms
                .iter_mut()
                .find(|r| r.key == "bay-ferry")
                .unwrap()
                .ferry
                .as_mut()
                .unwrap()
                .capacity = 0
        },
        |d| {
            d.rooms[0].ferry = Some(FerryService {
                capacity: 1,
                max_wind_kmh: 48,
                fog_delay_minutes: 12,
                minutes: 36,
            })
        },
    ] {
        let mut invalid = data.clone();
        change(&mut invalid);
        assert!(invalid.resolve().is_err());
    }
}

#[test]
fn recipes_require_local_materials_and_workplace_storage() {
    let data = Sim::new(42, VILLAGE).s.data;
    assert!(data.recipes.len() >= 11);
    assert!(
        data.recipes
            .iter()
            .all(|recipe| recipe.for_shelf(&data.items) || recipe.inputs.len() >= 2)
    );
    for change in [
        (|d: &mut Content| d.recipes[0].inputs[0].resource = "missing".into()) as fn(&mut Content),
        |d| {
            d.recipes[0].inputs.pop();
        },
        |d| d.recipes[0].inputs[0].kg = 0,
        |d| d.recipes[0].inputs[0].resource = "reclaimed-steel".into(),
        |d| d.recipes[0].container = "bay-forge-cabinet".into(),
        |d| d.recipes[0].inputs[1].resource = d.recipes[0].inputs[0].resource.clone(),
        |d| d.recipes[0].output = "pantry-bread".into(),
        |d| {
            d.recipes[0].workplace = "reach-relay-yard".into();
            d.recipes[0].container = "reach-relay-cabinet".into();
        },
    ] {
        let mut invalid = data.clone();
        change(&mut invalid);
        assert!(invalid.resolve().is_err());
    }
}

#[test]
fn dish_ingredients_must_be_edible_harvests_and_menus_keep_pantry_fare() {
    let data = Sim::new(42, VILLAGE).s.data;
    assert!(data.items.iter().any(|i| i.resolved_ingredients.len() == 2));
    for change in [
        (|d: &mut Content| {
            let dish = d.items.iter_mut().find(|i| i.category == "meal").unwrap();
            dish.ingredients = vec!["missing".into()];
        }) as fn(&mut Content),
        |d| {
            let dish = d.items.iter_mut().find(|i| i.category == "meal").unwrap();
            dish.ingredients = vec!["basalt".into()];
        },
        |d| {
            let dish = d.items.iter_mut().find(|i| i.category == "tool").unwrap();
            dish.ingredients = vec!["groundfish".into()];
        },
        |d| {
            let bread = d
                .items
                .iter()
                .position(|i| i.ingredients.is_empty() && i.category == "meal")
                .unwrap();
            let _ = bread;
            for i in d.items.iter_mut().filter(|i| i.category == "meal") {
                i.ingredients = vec!["groundfish".into()];
            }
        },
    ] {
        let mut invalid = data.clone();
        change(&mut invalid);
        assert!(invalid.resolve().is_err());
    }
}

#[test]
fn legacy_resource_keys_are_derived_from_names() {
    let mut data = Sim::new(42, VILLAGE).s.data;
    data.recipes.clear();
    for item in &mut data.items {
        item.ingredients.clear();
    }
    for resource in &mut data.resources {
        resource.key.clear();
    }
    data.resolve().unwrap();
    assert!(
        data.resources
            .iter()
            .any(|resource| resource.key == "spring-water")
    );
    assert!(
        data.resources
            .iter()
            .any(|resource| resource.key == "reclaimed-steel")
    );
}

#[test]
fn legacy_ferry_without_service_data_keeps_room_capacity() {
    let mut data = Sim::new(42, VILLAGE).s.data;
    let ferry = data
        .rooms
        .iter()
        .position(|r| r.key == "bay-ferry")
        .unwrap();
    data.rooms[ferry].ferry = None;
    data.resolve().unwrap();
    assert_eq!(data.ferry_capacity(ferry), data.rooms[ferry].capacity);
    assert_eq!(data.ferry_max_wind(ferry), data.climate.wind_max);
    assert_eq!(data.ferry_fog_delay(ferry), 0);
}

#[test]
fn legacy_resources_keep_default_local_destinations() {
    let mut data = Sim::new(42, VILLAGE).s.data;
    data.recipes.clear();
    data.recipes.clear();
    for resource in &mut data.resources {
        resource.destination = None;
        resource.storage_capacity = None;
    }
    data.resolve().unwrap();
    for resource in &data.resources {
        let destination = resource.destination_room.unwrap();
        if resource.edible {
            assert_eq!(
                Some(resource.service.unwrap()),
                data.index.counters[destination]
            );
            let primary = data.index.towns[data.district(resource.work)].primary;
            assert_eq!(destination, data.objects[primary].room);
        } else {
            assert_eq!(
                destination,
                data.index.towns[data.district(resource.work)].center
            );
            assert!(resource.service.is_none());
        }
    }
}

/// A table on the centre line blocks the aisle from the door. The error names
/// every service that needs moving, as the 7e1d1b7 settlements did.
#[test]
fn a_table_on_the_aisle_names_each_service_to_move() {
    let mut value: toml::Value = toml::from_str(village_toml()).unwrap();
    let mut moved = Vec::new();
    // One-table counters keep their seat count valid with a single moved table.
    let single = value["objects"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .filter(|service| {
            service
                .get("tables")
                .and_then(toml::Value::as_array)
                .is_some_and(|tables| tables.len() == 1)
        });
    for service in single.take(2) {
        let service = service.as_table_mut().unwrap();
        moved.push(service["key"].as_str().unwrap().to_owned());
        service.insert(
            "tables".into(),
            toml::Value::try_from([[-3.0, -3.0]]).unwrap(),
        );
    }
    let mut data: Content = value.try_into().unwrap();
    let error = data.resolve().unwrap_err();
    for key in &moved {
        assert!(
            error.contains(&format!("seat 0 of service {key}: table [-3, -3]")),
            "{error}"
        );
    }
}

#[test]
fn legacy_resources_default_to_natural_origin() {
    let mut value: toml::Value = toml::from_str(village_toml()).unwrap();
    for resource in value["resources"].as_array_mut().unwrap() {
        resource.as_table_mut().unwrap().remove("origin");
    }
    let mut data: Content = value.try_into().unwrap();
    data.resolve().unwrap();
    assert!(
        data.resources
            .iter()
            .all(|resource| resource.origin == ResourceOrigin::Natural)
    );
}

#[test]
fn resource_catalog_exceeds_legacy_limit() {
    let mut data = Sim::new(42, VILLAGE).s.data;
    assert!(data.resources.len() > 4);
    let first = data.resources[0].clone();
    let occupied: BTreeSet<_> = data
        .resources
        .iter()
        .map(|resource| resource.work)
        .collect();
    let work = data
        .rooms
        .iter()
        .enumerate()
        .find(|(room, _)| {
            data.district(*room) == data.district(first.work) && !occupied.contains(room)
        })
        .map(|(room, _)| room)
        .unwrap();
    let mut additional = first;
    additional.key = "additional-test-harvest".into();
    additional.key = "additional-test-harvest".into();
    additional.name = "additional test harvest".into();
    additional.work = work;
    additional.destination = None;
    additional.destination_room = None;
    additional.service = None;
    data.resources.push(additional);
    data.resolve().unwrap();
    assert!(data.resources.len() > 5);
}

/// The corners of a room's floor (width across, depth front to back), turned
/// the way its door faces.
fn footprint(d: &Content, j: Id) -> [[f64; 2]; 4] {
    let r = &d.rooms[j];
    let (s, c) = d.yaw(j).sin_cos();
    let (w, h) = (r.width / 2., r.depth / 2.);
    [[-w, -h], [w, -h], [w, h], [-w, h]].map(|[x, y]| [r.x + x * c + y * s, r.y - x * s + y * c])
}

/// Two turned rectangles overlap when no edge direction of either one
/// separates them (rectangles that only touch do not overlap).
fn footprints_overlap(a: [[f64; 2]; 4], b: [[f64; 2]; 4]) -> bool {
    let span = |poly: &[[f64; 2]; 4], axis: [f64; 2]| {
        poly.iter()
            .map(|p| p[0] * axis[0] + p[1] * axis[1])
            .fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
    };
    [a, b].iter().all(|poly| {
        (0..2).all(|e| {
            let axis = [poly[e][1] - poly[e + 1][1], poly[e + 1][0] - poly[e][0]];
            let (a0, a1) = span(&a, axis);
            let (b0, b1) = span(&b, axis);
            a0 + 1e-6 < b1 && b0 + 1e-6 < a1
        })
    })
}

/// Kettle Reach and Lantern Bay are built as villages, not a scatter on the
/// moor: every home stands beside a road, no two buildings or yards share
/// ground, and nobody lives far from the town centre.
#[test]
fn homes_line_streets() {
    let mut sim = Sim::new(42, VILLAGE);
    let d = &sim.s.data;
    let towns: Vec<Id> = ["reach", "bay"]
        .iter()
        .map(|key| d.settlements.iter().position(|t| t.key == *key).unwrap())
        .collect();
    let to_segment = |p: [f64; 2], a: Waypoint, b: Waypoint| {
        let v = [b[0] - a[0], b[1] - a[1]];
        let l = (v[0] * v[0] + v[1] * v[1]).max(1e-9);
        let t = (((p[0] - a[0]) * v[0] + (p[1] - a[1]) * v[1]) / l).clamp(0., 1.);
        (p[0] - a[0] - v[0] * t).hypot(p[1] - a[1] - v[1] * t)
    };
    let mut homes = 0;
    for (j, r) in d.rooms.iter().enumerate() {
        let town = d.district(j);
        if !towns.contains(&town) || r.rule() != Entry::Household {
            continue;
        }
        homes += 1;
        let road = d
            .streets()
            .iter()
            .filter(|s| s.road && s.town == town)
            .map(|s| to_segment([r.x, r.y], s.a, s.b))
            .fold(f64::INFINITY, f64::min);
        assert!(road <= 25., "{} stands {road:.1} m from a road", r.key);
        let centre = &d.rooms[d.center(town)];
        let far = (r.x - centre.x).hypot(r.y - centre.y);
        assert!(far <= 400., "{} stands {far:.0} m from the centre", r.key);
    }
    assert!(homes >= 30, "only {homes} homes checked");
    // Everything standing on the ground: buildings, yards and squares, but
    // not a room inside another building, an upper floor or a far place.
    let ground: Vec<Id> = (0..d.rooms.len())
        .filter(|&j| {
            let r = &d.rooms[j];
            towns.contains(&d.district(j))
                && r.z == 0.
                && !matches!(r.portal, Portal::Trail | Portal::Sea)
                && (r.parent == j || d.rooms[r.parent].outdoor)
        })
        .collect();
    for (k, &a) in ground.iter().enumerate() {
        for &b in &ground[k + 1..] {
            assert!(
                !footprints_overlap(footprint(d, a), footprint(d, b)),
                "{} overlaps {}",
                d.rooms[a].key,
                d.rooms[b].key
            );
        }
    }

    let home = d.rooms.iter().position(|r| r.key == "reach-tern").unwrap();
    let lane = d.rooms[home].parent;
    assert_eq!(d.rooms[lane].key, "reach-tern-lane");
    let harbor = d.rooms[lane].parent;
    assert_eq!(d.rooms[harbor].key, "reach-harbor");
    assert!(
        d.approach(lane, harbor)
            .iter()
            .any(|&i| d.streets()[i].road)
    );

    let residents: Vec<_> = d
        .people
        .iter()
        .enumerate()
        .filter_map(|(i, person)| (person.home == home).then_some(i))
        .collect();
    let mut left_home = vec![false; residents.len()];
    for minute in 1..=3 * 1440 {
        sim.advance(minute);
        for (away, &resident) in left_home.iter_mut().zip(&residents) {
            if sim.get(resident).room != home {
                *away = true;
            } else if *away {
                return;
            }
        }
    }
    panic!("no Tern resident left and returned home in three days");
}

#[test]
fn third_town_with_interleaved_rooms_and_shuffled_counters() {
    let (mut state, mut agents) = Sim::new(42, VILLAGE).snapshot();
    let d = &mut state.data;
    let pier = d.rooms.len();
    for (i, key) in ["pier", "annex", "diner", "shop"].iter().enumerate() {
        let mut room = d.rooms[0].clone();
        room.key = key.to_string();
        if i != 1 {
            room.town = "islet".into();
        }
        room.parent = if i < 2 { 0 } else { pier };
        d.rooms.push(room);
    }
    d.settlements.push(Settlement {
        key: "islet".into(),
        name: "Islet".into(),
        origin_x: 30000.,
        center: "pier".into(),
        gather: "pier".into(),
        visit: "reach".into(),
        primary: "hot".into(),
        backup: "cold".into(),
        full_slots: 4,
        trail: None,
        shore: None,
        harbor: None,
    });
    for (key, location) in [("cold", "shop"), ("hot", "diner")] {
        let mut o = d.objects[0].clone();
        o.key = key.into();
        o.location = location.into();
        d.objects.insert(1, o);
    }
    d.people[0].home = pier;
    d.people[0].job = pier;
    agents[0].room = pier;
    agents[0].target = pier;
    state.stock = d.supplies(VILLAGE);
    let mut sim = Sim::restore(state, agents).unwrap();
    assert_eq!(sim.s.data.district(pier + 1), 0);
    assert_eq!(sim.s.data.counter(pier + 2), 1);
    sim.advance(1440 * 3);
    sim.check();
    assert!(sim.get(0).counts[&Act::Eat] > 0);
    assert_eq!(
        sim.get(0).belief.as_ref().unwrap().district,
        sim.s.data.settlements.len() - 1
    );
    let (state, agents) = sim.snapshot();
    let restored = Sim::restore(state, agents).unwrap();
    assert_eq!(restored.seats, sim.seats);
    assert_eq!(restored.s.stock, sim.s.stock);
}

/// The beer hall is an evening out, not anyone's default supper, so it is the
/// one counter no settlement claims. Every other counter is one settlement's
/// main or reserve, claimed once: content that hands the beer hall to a
/// settlement, or leaves an ordinary counter unclaimed, must not resolve.
#[test]
fn beer_hall_is_the_only_unclaimed_service() {
    let data = Sim::new(42, VILLAGE).s.data;
    let claimed = 2 * data.settlements.len();
    assert_eq!(data.objects.len(), claimed + 1);
    assert_eq!(
        data.objects
            .iter()
            .filter(|object| object.key == BEER_HALL)
            .count(),
        1
    );
    let reach = data
        .settlements
        .iter()
        .position(|town| town.key == "reach")
        .unwrap();
    let mut at_the_hall = data.clone();
    at_the_hall.settlements[reach].backup = BEER_HALL.into();
    assert_eq!(
        at_the_hall.resolve().unwrap_err(),
        "unassigned meal service"
    );
    let mut shipped = data.clone();
    shipped.resolve().unwrap();
}
