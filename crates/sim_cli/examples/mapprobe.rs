use sim_core::geography::relief;
fn main() {
    let a: Vec<f64> = std::env::args()
        .skip(1)
        .map(|v| v.parse().unwrap())
        .collect();
    let (x0, x1, y0, y1, st) = (a[0], a[1], a[2], a[3], a[4]);
    let mut y = y0;
    while y <= y1 {
        let mut s = String::new();
        let mut x = x0;
        while x <= x1 {
            let z = relief(42, x, y);
            s.push(if z > 150. {
                '#'
            } else if z > 40. {
                '+'
            } else if z > 0. {
                '.'
            } else if z > -40. {
                '~'
            } else {
                ' '
            });
            x += st;
        }
        println!("{:6} {}", y as i64, s);
        y += st;
    }
}
