use tango_core::game::save;
use tango_core::rover::Controls;

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let old = std::fs::read_to_string(&path).unwrap();
    let mut g = save::resume(&old).unwrap();
    println!("items {} people {} drays {} greens {} piles {:?}", g.items.len(), g.people.len(), g.drays.len(), g.kickabouts.all.len(), g.woodpiles.piles.iter().map(|p| p.wood).collect::<Vec<_>>());
    println!("{:?}", g.people.iter().rev().take(10).map(|p| (p.name, p.house)).collect::<Vec<_>>());
    for _ in 0..3000 {
        g.tick(&Controls::default(), 1.0 / 30.0);
    }
    let s = save::snapshot(&g).unwrap();
    let again = save::resume(&s).unwrap();
    println!("round trip {}", save::snapshot(&again).unwrap() == s);
}
