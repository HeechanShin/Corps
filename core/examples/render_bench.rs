//! 래스터라이저 벤치: cargo run --release --example render_bench
use corps_core::{raster::Raster, world::World};
use std::time::Instant;
fn main() {
    let mut w = World::new(1);
    w.spawn(3000);
    for _ in 0..60 { w.update(1.0 / 60.0); }
    let b = w.bounds();
    for (name, (pw, ph), scale) in [("1080p dpr1", (1920, 1080), 1.0f32), ("1080p 축소 0.4", (1920, 1080), 0.4), ("4K(dpr2) 확대", (3840, 2160), 2.0)] {
        let mut r = Raster::new(); r.resize(pw, ph);
        let (cx, cy) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
        let (camx, camy) = (cx - pw as f32 / 2.0 / scale, cy - ph as f32 / 2.0 / scale);
        r.render(&w, camx, camy, scale, -1, true);
        let t = Instant::now();
        for _ in 0..20 { r.render(&w, camx, camy, scale, -1, true); }
        println!("{name:16} 병사 {} : 프레임당 {:.1} ms", w.soldier_count(), t.elapsed().as_secs_f64() * 1000.0 / 20.0);
    }
}
