//! 타겟 설정 비용: cargo run --release --example target_bench
use corps_core::target::LEVEL_NAMES;
use corps_core::world::World;
use std::time::Instant;

fn report(label: &str, w: &mut World) {
    let reps = 5;
    let t = Instant::now();
    for _ in 0..reps { w.update_targets(); }
    let ms = t.elapsed().as_secs_f64() * 1000.0 / reps as f64;
    let cnt = |v: &Vec<i32>| v.iter().filter(|t| **t >= 0).count();
    let t = &w.targets;
    println!("{label}\n  타겟 설정 {:.2} ms/프레임 | 병사 비교 {} 회 | 타겟 있는 개체: {} {}/{}, {} {}/{}, {} {}/{}, {} {}/{}",
        ms, t.soldier_checks, LEVEL_NAMES[0], cnt(&t.soldier), t.soldier.len(), LEVEL_NAMES[1], cnt(&t.unit), t.unit.len(),
        LEVEL_NAMES[2], cnt(&t.g1), t.g1.len(), LEVEL_NAMES[3], cnt(&t.g2), t.g2.len());
}

fn main() {
    println!("기본 범위 병사 10 / 백부장 40 / 천부장 150 / 만부장 500 (외곽 원 간격 기준), 병사 30만 명");
    let mut w = World::new(1); w.spawn(3000);
    for _ in 0..600 { w.update(1.0 / 60.0); }
    report("[평상시] 자유 이동 10초 후", &mut w);
    let mut w = World::new(1); w.spawn(3000); w.roam = false;
    for i in 0..3000 { w.set_faction(i, (i / 1500) as u8); }
    let cen = |w: &World, r: std::ops::Range<usize>| { let (mut x, mut y) = (0.0, 0.0); for i in r.clone() { x += w.units[i].dx; y += w.units[i].dy; } (x / r.len() as f32, y / r.len() as f32) };
    let (c0, c1) = (cen(&w, 0..1500), cen(&w, 1500..3000));
    for i in 0..3000 { let s = if i < 1500 { 1.0 } else { -1.0 }; let (x, y) = (w.units[i].dx + s * (c1.0 - c0.0), w.units[i].dy + s * (c1.1 - c0.1)); w.order_move(i, x, y); }
    for _ in 0..1500 { w.update(1.0 / 60.0); }
    report("[전면전 B] 15만 vs 15만 정면 돌격 25초 후", &mut w);
    let mut w = World::new(1); w.spawn(3000); w.roam = false;
    for i in 0..3000 { w.set_faction(i, ((i / 10) % 2) as u8); }
    let mut r: u32 = 12345;
    let mut rnd = move || { r ^= r << 13; r ^= r >> 17; r ^= r << 5; (r >> 8) as f32 / 16777216.0 };
    for i in 0..3000 { w.order_move(i, 2000.0 + rnd() * 1500.0, 1500.0 + rnd() * 1500.0); }
    for _ in 0..1500 { w.update(1.0 / 60.0); }
    report("[혼전 C] 편이 섞인 30만 명 집결 25초 후", &mut w);
    // 병사 범위를 크게 (병사 30)
    w.set_default_range(0, 30.0);
    report("[혼전 C, 병사 범위 30으로 확대]", &mut w);
}
