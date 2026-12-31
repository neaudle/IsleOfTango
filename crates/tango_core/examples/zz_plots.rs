use tango_core::glam::Vec3Swizzles;
use tango_core::world::{Look, World};

fn main() {
    let w = World::new(42);
    for p in w.plots.all.iter().filter(|p| p.centre.y > 3420.0) {
        println!("{} {} half {} yaw {:.2} floor {:.1} rise {:.2} gate {}", p.name, p.centre, p.half, p.yaw, p.floor, p.rise(), p.gate());
        for (x, z) in [(-1.0, -0.2), (1.0, -0.2), (1.0, 0.4), (-1.0, 0.4)] {
            let s = p.out(tango_core::glam::Vec2::new(x * (p.half.x + 0.42), z * p.half.y));
            println!("   {s} slope {:.2} off {}", w.slope_at(s.x, s.y), w.off_road(s.x, s.y, 1.8));
        }
    }
    for o in w.obstacles.iter().filter(|o| o.centre.z > 3580.0 && o.centre.z < 3720.0 && o.centre.x > 2780.0 && o.centre.x < 3020.0) {
        if !matches!(o.look, Look::Rock | Look::Porch) {
            println!("{:?} {}", o.look, o.centre.xz());
        }
    }
}
