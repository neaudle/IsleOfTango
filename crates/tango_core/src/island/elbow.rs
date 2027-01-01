// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A remnant of the eastern cliffs curled round the drowned end of the
//! Stitch. The track takes the outside of the bend, past the stacks.
//! A strip of turf runs straight up the inside between two blades of rock.

use crate::world::{Flow, Layout, Place, RoadPlan, Surface};
use glam::Vec2;

pub(super) const ELBOW: &str = "The Elbow";
const POINT: (f32, f32) = (3840.0, 4112.0);
pub(super) const SEAT: (Vec2, Vec2) = (Vec2::new(3858.0, 4132.0), Vec2::new(3912.0, 4192.0));

// Keep a wheel line through the scree at the foot of the climb.
pub(super) fn threads(p: Vec2) -> bool {
    (4024.0..4224.0).contains(&p.y) && (p.x - 3656.0).abs() < 4.5
}

pub(super) fn connect(layout: &mut Layout) {
    let ledge = |line, side, ragged, heaps, bare| Flow { line, side, ragged, heaps, bare };
    layout.flows.extend([
        // Lower beds exposed on the inside, stepping down to the water.
        ledge(vec![
            (3416.0, 3896.0, 37.0, 43.0), (3440.0, 3976.0, 29.0, 23.0),
            (3496.0, 4016.0, 14.0, 9.0), (3536.0, 4048.0, 9.0, 4.0),
        ], 34.0, 14.0, 1.6, 0.28),
        ledge(vec![
            (3608.0, 4120.0, 11.0, 28.0), (3584.0, 4192.0, 28.0, 49.0),
            (3520.0, 4256.0, 34.0, 68.0),
        ], 38.0, 18.0, 2.6, 0.36),
        // A narrow neck off Bill Saddle opens into a broad grassy fan.
        ledge(vec![
            (3384.0, 3848.0, 28.0, 55.0), (3440.0, 3896.0, 16.0, 60.0),
            (3504.0, 3920.0, 23.0, 67.0), (3544.0, 3984.0, 37.0, 76.0),
            (3648.0, 4024.0, 32.0, 82.0), (3752.0, 4016.0, 23.0, 91.0),
        ], 42.0, 12.0, 1.1, 0.09),
        // The wave-cut face and two outliers beyond the turn.
        ledge(vec![
            (3744.0, 4016.0, 23.0, 91.0), (3824.0, 4056.0, 28.0, 102.0),
            (3840.0, 4112.0, 41.0, 108.0), (3800.0, 4192.0, 22.0, 119.0),
            (3744.0, 4232.0, 32.0, 128.0), (3656.0, 4224.0, 25.0, 143.0),
        ], 36.0, 17.0, 1.4, 0.16),
        ledge(vec![(3872.0, 4104.0, 11.0, 108.0), (3912.0, 4088.0, 8.0, 99.0)], 23.0, 6.0, 0.9, 0.24),
        ledge(vec![(3952.0, 4064.0, 8.0, 81.0), (3976.0, 4040.0, 5.0, 54.0)], 16.0, 8.0, 2.3, 0.97),
        ledge(vec![(3912.0, 4192.0, 12.0, 48.0), (3896.0, 4224.0, 7.0, 26.0)], 18.0, 10.0, 2.0, 0.83),
        // Back onto the high moor.
        ledge(vec![
            (3656.0, 4224.0, 25.0, 143.0), (3592.0, 4272.0, 23.0, 151.0),
            (3576.0, 4344.0, 31.0, 159.0), (3504.0, 4400.0, 38.0, 166.0),
            (3480.0, 4472.0, 24.0, 175.0), (3432.0, 4512.0, 23.0, 180.0),
        ], 54.0, 16.0, 1.8, 0.1),
        // The broken spine. Leave a sheltered bowl behind the tall tooth.
        ledge(vec![
            (3728.0, 4072.0, 19.0, 101.0), (3736.0, 4104.0, 38.0, 113.0),
            (3720.0, 4176.0, 32.0, 128.0),
        ], 32.0, 10.0, 2.1, 0.23),
        ledge(vec![
            (3704.0, 4064.0, 6.0, 123.0), (3696.0, 4112.0, 13.0, 192.0),
            (3696.0, 4144.0, 9.0, 218.0), (3720.0, 4184.0, 6.0, 155.0),
        ], 32.0, 8.0, 4.0, 0.98),
        ledge(vec![(3624.0, 4096.0, 5.0, 132.0), (3616.0, 4144.0, 9.0, 176.0),
            (3600.0, 4192.0, 8.0, 154.0)], 30.0, 7.0, 3.0, 0.94),
        ledge(vec![
            (3656.0, 4024.0, 24.0, 83.0), (3656.0, 4080.0, 18.0, 96.0),
            (3656.0, 4160.0, 15.0, 132.0), (3656.0, 4224.0, 22.0, 143.0),
        ], 28.0, 5.0, 0.45, 0.16),
    ]);

    layout.roads.push(RoadPlan {
        name: "Elbow Track",
        kind: Surface::Dirt,
        half_width: 1.55,
        max_grade: 0.17,
        through: vec![
            (3376.0, 3832.0), (3400.0, 3868.0), (3440.0, 3896.0), (3504.0, 3920.0),
            (3544.0, 3984.0), (3600.0, 4016.0), (3656.0, 4024.0), (3752.0, 4016.0),
            (3824.0, 4056.0), POINT, (3800.0, 4192.0), (3744.0, 4232.0),
            (3656.0, 4224.0), (3592.0, 4272.0), (3576.0, 4344.0), (3504.0, 4400.0),
            (3480.0, 4472.0), (3420.0, 4520.0),
        ],
    });
    layout.places.push(Place { name: ELBOW, pos: Vec2::from(POINT), radius: 23.0 });
}
