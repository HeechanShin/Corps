//! 네이티브 벤치: cargo run --release --example bench [부대수=3000] [프레임=300]
use corps_core::world::World;
use std::time::Instant;
fn main() {
    let a: Vec<usize> = std::env::args().skip(1).filter_map(|s| s.parse().ok()).collect();
    let (units, frames) = (a.first().copied().unwrap_or(3000), a.get(1).copied().unwrap_or(300));
    let mut w = World::new(1);
    w.spawn(units);
    w.time_scale = 1.0;
    let t = Instant::now();
    for _ in 0..frames { w.update(1.0 / 60.0); }
    let ms = t.elapsed().as_secs_f64() * 1000.0 / frames as f64;
    println!("병사 {} / 부대 {} : 프레임당 {:.2} ms (≈ {:.0} FPS 상한, 렌더링 제외)", w.soldier_count(), units, ms, 1000.0 / ms);
}
