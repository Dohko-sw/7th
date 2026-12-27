//! Builds the launcher's round icon from the logo pack's round PNG:
//! `make_icon <round.png> <out.ico> <out-256.png>`. The source is a square
//! picture with the disc on black corners; the corners become transparent
//! (feathered over one pixel), then the disc is scaled to 256, 128, 64, 48,
//! 32 and 16 px and the sizes packed as PNG entries of one `.ico`.
use std::io::Cursor;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, src, ico, png] = args.as_slice() else {
        eprintln!("usage: make_icon <round.png> <out.ico> <out-256.png>");
        std::process::exit(2);
    };
    let img = image::open(src).expect("read the source").to_rgba8();
    let (w, h) = img.dimensions();
    assert_eq!(w, h, "the source is square");
    // The disc's radius: from the centre row, the first pixel that is not
    // the black corner.
    let cy = h / 2;
    let edge = (0..w)
        .find(|&x| {
            let p = img.get_pixel(x, cy).0;
            p[0] as u16 + p[1] as u16 + p[2] as u16 > 60
        })
        .expect("a disc on the centre row");
    let radius = (w as f32 / 2.0) - edge as f32 - 0.5;
    let centre = w as f32 / 2.0;
    let mut round = img.clone();
    for (x, y, px) in round.enumerate_pixels_mut() {
        let dx = x as f32 + 0.5 - centre;
        let dy = y as f32 + 0.5 - centre;
        let d = (dx * dx + dy * dy).sqrt();
        let cover = (radius + 0.5 - d).clamp(0.0, 1.0);
        px.0[3] = (255.0 * cover).round() as u8;
        if cover == 0.0 {
            px.0 = [0, 0, 0, 0];
        }
    }
    let sizes = [256u32, 128, 64, 48, 32, 16];
    let mut entries: Vec<(u32, Vec<u8>)> = Vec::new();
    for &s in &sizes {
        let small = image::imageops::resize(&round, s, s, image::imageops::FilterType::Lanczos3);
        let mut bytes = Vec::new();
        small
            .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
            .expect("encode png");
        if s == 256 {
            std::fs::write(png, &bytes).expect("write the 256 png");
        }
        entries.push((s, bytes));
    }
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * entries.len() as u32;
    for (s, bytes) in &entries {
        let dim = if *s >= 256 { 0u8 } else { *s as u8 };
        out.push(dim);
        out.push(dim);
        out.push(0);
        out.push(0);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += bytes.len() as u32;
    }
    for (_, bytes) in &entries {
        out.extend_from_slice(bytes);
    }
    std::fs::write(ico, &out).expect("write the ico");
    println!(
        "radius {radius:.1} px of {w}; {} sizes; {} bytes",
        entries.len(),
        out.len()
    );
}
