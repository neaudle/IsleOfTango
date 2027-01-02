// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Rovers written down at a workshop to come back to.
use crate::save::{body, reopen, sealed};
use tango_core::arm::Socket;
use tango_core::cargo::ItemKind::{self, *};
use tango_core::game::save::snapshot;
use tango_core::rover::{Ride, build::Build, parts::Slot};

#[test]
fn a_build_is_called_after_the_oddest_thing_about_it() {
    use Slot::*;
    let stock = crate::new_game().current_build();
    assert_eq!(stock.nickname(), "Runabout");
    let with = |changes: &[(Slot, ItemKind)]| {
        let mut build = stock.clone();
        build.parts.retain(|(slot, _)| !changes.iter().any(|(s, _)| s == slot));
        build.parts.extend(changes);
        build.nickname()
    };
    let rear = |kind| [(Wheel(2), kind), (Wheel(3), kind)];
    let floats = [(Left, Float), (Right, Float)];
    assert_eq!(with(&[(Motor, Clockwork)]), "Wind-up toy");
    assert_eq!(with(&rear(SwivelWheel)), "Crab");
    assert_eq!(with(&floats), "Raft");
    assert_eq!(with(&[&floats[..], &rear(PaddleWheel)].concat()), "Paddle boat");
    assert_eq!(with(&[&floats[..], &[(Tail, PulseJet)]].concat()), "Speedboat");
    assert_eq!(with(&[(Left, SpringLeg), (Right, SpringLeg)]), "Springer");
    assert_eq!(with(&[(Frame, LadderFrame)]), "Wobbler", "the new hubs are bare");
    assert_eq!(with(&[(Frame, LadderFrame), (Wheel(4), RoadWheel), (Wheel(5), RoadWheel)]), "Long hauler");
}

#[test]
fn changing_a_build_by_hand_keeps_it_one_that_holds_together() {
    use Slot::*;
    let stock = crate::new_game().current_build();
    let mut b = stock.clone();
    assert!(b.mounts(LadderFrame).eq([Frame]) && b.mounts(RoadWheel).eq([Twin(2), Twin(3)]));
    assert!(!b.mounts(PulseJet).any(|s| s.on_extension()), "nothing to hold it up there yet");
    // An outer tyre and a float want the same room.
    b.put(Left, Float);
    b.put(Twin(2), RoadWheel);
    assert_eq!((b.at(Left), b.at(Twin(2))), (None, Some(RoadWheel)));
    b.put(Left, Float);
    assert_eq!((b.at(Left), b.at(Twin(2))), (Some(Float), None));
    b.put(Twin(3), RoadWheel);
    b.put(Wheel(3), BushWheel);
    assert_eq!(b.at(Twin(3)), None, "it does not match what it is bolted to");
    // Two that can trade places do, and one with nowhere to go comes off.
    b.put(Tail, PulseJet);
    b.shift(Left, Tail);
    assert_eq!((b.at(Left), b.at(Tail)), (Some(PulseJet), Some(Float)));
    b.put(Frame, LadderFrame);
    b.put(HighLeft, PulseJet);
    b.shift(HighLeft, Tail);
    assert_eq!((b.at(HighLeft), b.at(Tail)), (None, Some(PulseJet)));
    b.put(Wheel(4), RoadWheel);
    b.put(HighRight, PulseJet);
    assert_eq!(b.take(Frame), Some(LadderFrame));
    assert!(b.parts.iter().all(|(s, _)| !s.on_extension()), "nothing is left in the air");
    for slot in [Wheel(3), Left, Right, HighLeft, Twin(2)] {
        assert_eq!(slot.across().unwrap().across(), Some(slot));
    }
}

#[test]
fn builds_from_when_there_was_room_for_four_all_come_along() {
    let mut game = crate::new_game();
    let stock = game.current_build();
    let sporty = Build { socket: Socket::Left, ride: Ride::High, ..stock.clone() };
    game.builds = vec![stock.clone(), sporty.clone()];
    let saved = snapshot(&game).unwrap();
    let (same, exact) = reopen(&saved).unwrap();
    assert!(exact && same.builds == game.builds);

    let (before, rest) = body(&saved).split_once("builds:[").unwrap();
    let (_, after) = rest.split_once("],tracks:").unwrap();
    let parts = ron::to_string(&stock.parts).unwrap();
    // Wings went on the lower mounts then.
    let winged = parts.replacen('[', "[(Left,GullWing),", 1);
    let old = format!("{before}builds:(Some({parts}),None,Some({winged}),None),build_sockets:(Centre,Centre,Left,Centre),build_rides:(Stock,Stock,High,Stock),tracks:{after}");
    let (moved, exact) = reopen(&sealed(&old)).unwrap();
    assert!(!exact);
    assert_eq!(moved.builds, [stock, sporty.clone()]);

    // One that calls for something nobody makes any more costs only itself.
    let odd = body(&saved).replacen("StockMotor)", "SteamMotor)", 1);
    assert!(odd.find("SteamMotor") > odd.find("builds:["));
    assert_eq!(reopen(&sealed(&odd)).unwrap().0.builds, [sporty]);
}

#[test]
fn saved_mounts_rebuild_the_same_chassis_and_poses() {
    use Slot::*;
    let mut build = Build { parts: tango_core::rover::STOCK.to_vec(), ride: Ride::High, ..Build::default() };
    assert!(build.layout().hubs().eq(0..4));
    assert!(!build.layout().contains(HighRight));
    assert!(!build.put(HighRight, PulseJet));
    build.install(Frame, LadderFrame, false, |kind| if kind == BushWheel { 2 } else { 0 });
    assert!(build.put(HighRight, PulseJet));
    assert!(build.put(Twin(2), RoadWheel));
    assert!(build.put(Right, Float));
    assert!(build.validate().is_ok());
    let layout = build.layout();
    assert!(layout.hubs().eq(0..6));
    assert!(layout.behind(Wheel(2)).eq([Wheel(4), Wheel(5)]));
    assert!(layout.is_middle(Wheel(3)));
    assert!(!layout.is_middle(Wheel(5)));
    assert!(build.mounts(SwivelWheel).eq([Wheel(4), Wheel(5), Wheel(2), Wheel(3)]));
    let spec = build.spec();
    assert!(spec.wheels[2].twin && !spec.wheels[3].twin);
    assert_eq!(build.at(Wheel(5)), Some(BushWheel));

    let saved = ron::to_string(&build).unwrap();
    let mut restored: Build = ron::from_str(&saved).unwrap();
    assert_eq!(restored, build);
    let rebuilt = restored.spec();
    assert_eq!((rebuilt.mass, rebuilt.balance), (spec.mass, spec.balance));
    assert_eq!(rebuilt.wheels.len(), spec.wheels.len());
    for (a, b) in rebuilt.wheels.iter().zip(&spec.wheels) {
        assert_eq!((a.attach, a.tyre), (b.attach, b.tyre));
    }
    for &(slot, kind) in &build.parts {
        assert_eq!(rebuilt.place(slot, kind), spec.place(slot, kind));
    }
    restored.parts.reverse();
    restored.validate().unwrap();
    restored.take(Frame);
    assert_eq!(restored.at(HighRight), None);
    assert_eq!(restored.at(Wheel(4)), None);
    assert_eq!(restored.at(Twin(2)), Some(RoadWheel));
    assert!(restored.validate().is_ok());
}

#[test]
fn available_hubs_agree_with_workshop_targets_and_saved_slots() {
    use Slot::*;
    let mut build = Build::default();
    for extended in [false, true] {
        if extended { assert!(build.put(Frame, LadderFrame)); }
        let layout = build.layout();
        assert!(build.mounts(RoadWheel).eq(layout.hubs().map(Wheel)));
        for slot in [Wheel(4), Wheel(5), Wheel(6), Wheel(u8::MAX), HighLeft, HighRight] {
            let kind = if matches!(slot, Wheel(_)) { RoadWheel } else { PulseJet };
            let available = layout.contains(slot);
            assert_eq!(available, build.mounts(kind).any(|s| s == slot));
            let mut saved = build.clone();
            saved.parts.insert(0, (slot, kind));
            assert_eq!(saved.validate().is_ok(), available);
        }
    }
}
