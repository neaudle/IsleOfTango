use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::world::World;

fn main() {
    let w = World::new(42);
    let lane = w.roads.iter().find(|r| r.name == "Hagg Lane").unwrap();
    for end in [lane.pts[0].xz(), lane.pts[lane.pts.len() - 1].xz()] {
        for r in w.roads.iter().filter(|r| r.name != "Hagg Lane") {
            let near = r.pts.iter().map(|p| p.xz()).min_by(|a, b| a.distance(end).total_cmp(&b.distance(end))).unwrap();
            if near.distance(end) < 30.0 {
                println!("{end} to {} {near} is {:.1}, half {}", r.name, near.distance(end), r.half_width);
            }
        }
    }
    println!("{:?}", w.plots.trodden(Vec2::new(2829.0, 3672.0)));
}
