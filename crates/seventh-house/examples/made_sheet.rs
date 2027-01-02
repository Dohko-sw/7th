//! Writes the pictures of all furniture of ours next to each other, as a PPM:
//! `cargo run -p seventh-house --example made_sheet -- out.ppm [first word of the models]`.

use seventh_house::{catalogue, made};

fn main() {
    let mut args = std::env::args().skip(1);
    let (out, which) = (args.next().expect("where to write"), args.next().unwrap_or_default());
    let all: Vec<_> = catalogue::all().iter().filter(|o| made::is_ours(o.key) && o.model.contains(&which)).collect();
    const SIDE: usize = 300;
    let across = all.len().min(5);
    let rows = all.len().div_ceil(across);
    let mut sheet = vec![0; across * SIDE * rows * SIDE * 3];
    for (i, o) in all.iter().enumerate() {
        let m = made::mesh(o.key).expect("it is ours");
        println!("{i}: {} {} faces, {:?} for {:?}", o.model, m.faces.len(), m.bounds().map(|p| p.map(f64::round)), o.size);
        let p = made::draw::picture(m, SIDE);
        for y in 0..SIDE {
            let to = ((i / across * SIDE + y) * across * SIDE + i % across * SIDE) * 3;
            sheet[to..to + SIDE * 3].copy_from_slice(&p[y * SIDE * 3..(y + 1) * SIDE * 3]);
        }
    }
    let mut file = format!("P6\n{} {}\n255\n", across * SIDE, rows * SIDE).into_bytes();
    file.extend(sheet);
    std::fs::write(out, file).expect("written");
}
