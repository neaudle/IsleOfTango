use bevy::prelude::*;

mod output;

use crate::{View, bridge::Feed, free_camera::Flight, scene::center};

#[derive(Default)]
pub(super) struct Ambience {
    output: Option<output::Output>,
    next_sample: f64,
}

pub(super) fn update(
    mut view: ResMut<View>,
    feed: Res<Feed>,
    flight: Res<Flight>,
    time: Res<Time<Real>>,
    mut ambience: NonSendMut<Ambience>,
) {
    if !view.ambience {
        ambience.output = None;
        return;
    }
    if ambience.output.is_none() {
        match output::Output::open() {
            Ok(output) => ambience.output = Some(output),
            Err(status) => {
                eprintln!("Island ambience could not start (AudioQueue status {status})");
                view.ambience = false;
                return;
            }
        }
        ambience.next_sample = 0.;
    }
    let output = ambience.output.as_ref().unwrap();
    if feed.view.speed > 10 {
        output.set([0.; 3], false);
        ambience.next_sample = 0.;
        return;
    }
    let now = time.elapsed_secs_f64();
    if now < ambience.next_sample {
        return;
    }
    ambience.next_sample = now + 0.25;

    let listener = flight.fly().map_or(view.focus, |fly| fly.eye);
    let room = if flight.active() || view.ferry.is_some() {
        None
    } else if view.follow {
        feed.view
            .poses
            .get(view.selected)
            .filter(|pose| pose.voyage.is_none() && pose.swim.is_none())
            .filter(|_| feed.fleet.passenger(view.selected).is_none())
            .map(|pose| pose.room)
    } else {
        view.room
    };
    let indoors = room
        .and_then(|room| feed.data.rooms.get(room))
        .is_some_and(|room| !room.outdoor);
    let x = f64::from(listener.x);
    let z = f64::from(listener.z);
    let sea = f64::from(crate::water::LEVEL);
    // Sample in two rings so a sandy beach and a steep cliff both pick
    // up surf while an inland view stays quiet.
    let mut coast: f32 = 0.;
    for (radius, strength) in [(24., 1.), (80., 0.45)] {
        for direction in 0..8 {
            let angle = f64::from(direction) * std::f64::consts::TAU / 8.;
            if crate::terrain::surface(
                &feed.ground,
                x + radius * angle.cos(),
                z + radius * angle.sin(),
            ) <= sea
            {
                coast = coast.max(strength);
            }
        }
    }
    let harbor = feed
        .data
        .settlements
        .iter()
        .filter_map(|town| {
            let key = town.harbor.as_ref()?;
            feed.data.rooms.iter().find(|room| &room.key == key)
        })
        .map(|room| {
            let delta = listener - center(room);
            1. - (delta.x.hypot(delta.z) / 115.).min(1.)
        })
        .fold(0., f32::max);

    output.set(
        gains(feed.view.weather.wind_kmh, coast, harbor, indoors),
        indoors,
    );
}

fn gains(wind: u64, coast: f32, harbor: f32, indoors: bool) -> [f32; 3] {
    let breeze = (wind as f32 / 65.).min(1.);
    let shelter = if indoors { 0.22 } else { 1. };
    [
        shelter * (0.018 + 0.065 * breeze),
        shelter * coast * (0.09 + 0.065 * breeze),
        shelter * harbor * 0.058,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coast_weather_and_room_change_the_mix() {
        let inland = gains(8, 0., 0., false);
        let harbor = gains(8, 1., 1., false);
        let room = gains(8, 1., 1., true);
        let gale = gains(65, 1., 1., false);
        assert_eq!(inland[1..], [0., 0.]);
        assert!(harbor[1] > 0. && harbor[2] > 0.);
        for (inside, outside) in room.into_iter().zip(harbor) {
            assert!(inside > 0. && inside < outside * 0.25);
        }
        assert!(gale[0] > harbor[0] && gale[1] > harbor[1]);
        assert!(gale.iter().sum::<f32>() < 0.3);
    }
}
