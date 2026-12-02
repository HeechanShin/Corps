//! 전면전 벤치: cargo run --release --example battle_bench
//! 병사 충돌(적군만) 단계의 비용을 병사 이동/지휘관 단계와 분리해서 잰다 (네이티브, 단일 스레드).
use corps_core::world::World;
use std::time::Instant;

struct Acc { upd: f64, col: f64, contacts: u64, upairs: u64, checks: u64, n: u32 }

fn run(label: &str, w: &mut World, seconds: u32, interval: u32) {
    println!("\n{label}  (병사 {} / 부대 {})", w.soldier_count(), w.units.len());
    println!("  {:>5} | {:>9} | {:>12} | {:>10} | {:>10} | {:>11}", "경과", "이동·지휘", "병사 충돌", "겹친 쌍", "부대 쌍", "병사 비교");
    w.soldier_collision = false;                       // update 에선 끄고, 아래에서 따로 재서 비용을 분리
    let mut collider = std::mem::take(&mut w.collider);
    let mut a = Acc { upd: 0.0, col: 0.0, contacts: 0, upairs: 0, checks: 0, n: 0 };
    let (mut peak_col, mut sum_col, mut frames) = (0.0f64, 0.0f64, 0u32);
    for f in 1..=seconds * 60 {
        let t = Instant::now(); w.update(1.0 / 60.0); a.upd += t.elapsed().as_secs_f64() * 1000.0;
        let t = Instant::now(); collider.run(w, true); let c = t.elapsed().as_secs_f64() * 1000.0;
        a.col += c; peak_col = peak_col.max(c); sum_col += c; frames += 1;
        a.contacts += collider.contacts; a.upairs += collider.unit_pairs; a.checks += collider.pairs_checked; a.n += 1;
        if f % interval == 0 {
            let n = a.n as f64;
            println!("  {:>4}s | {:>7.2}ms | {:>10.2}ms | {:>10} | {:>10} | {:>11}", f / 60, a.upd / n, a.col / n, a.contacts / a.n as u64, a.upairs / a.n as u64, a.checks / a.n as u64);
            a = Acc { upd: 0.0, col: 0.0, contacts: 0, upairs: 0, checks: 0, n: 0 };
        }
    }
    println!("  → 병사 충돌 평균 {:.2} ms / 최대 {:.2} ms (프레임당)", sum_col / frames as f64, peak_col);
    w.collider = collider;
}

fn centroid(w: &World, r: std::ops::Range<usize>) -> (f32, f32) {
    let (mut x, mut y) = (0.0, 0.0);
    for i in r.clone() { x += w.units[i].dx; y += w.units[i].dy; }
    (x / r.len() as f32, y / r.len() as f32)
}

/// 적군 병사 쌍의 침투 상태 (전수 검사, 2만 명 규모에서만): (겹친 쌍 수, 평균 침투 깊이 / 지름)
fn penetration(w: &World) -> (u64, f32) {
    let (n, d2max) = (w.soldier_count(), 4.0 * corps_core::collide::SOLDIER_R * corps_core::collide::SOLDIER_R);
    let (mut c, mut sum) = (0u64, 0.0f32);
    for a in 0..n { for b in a + 1..n {
        let (ua, ub) = (a / 100, b / 100);
        if ua == ub || w.units[ua].faction == w.units[ub].faction { continue; }
        let d2 = (w.sx[b] - w.sx[a]).powi(2) + (w.sy[b] - w.sy[a]).powi(2);
        if d2 < d2max { c += 1; sum += 2.0 * corps_core::collide::SOLDIER_R - d2.sqrt(); }
    } }
    (c, if c > 0 { sum / c as f32 / (2.0 * corps_core::collide::SOLDIER_R) } else { 0.0 })
}

fn main() {
    // 밀어내기 강도(stiffness)별 접전 품질: 1만 vs 1만 정면 돌격 30초 후
    println!("[A'] 밀어내기 강도별 접전 품질 (1만 vs 1만, 30초 후)");
    for k in [0.3f32, 0.5, 0.8, 1.0] {
        let mut w = World::new(1); w.spawn(200); w.roam = false; w.soldier_collision = false;
        for i in 0..200 { w.set_faction(i, (i / 100) as u8); }
        let (c0, c1) = (centroid(&w, 0..100), centroid(&w, 100..200));
        for i in 0..200 { let s = if i < 100 { 1.0 } else { -1.0 }; let (x, y) = (w.units[i].dx + s * (c1.0 - c0.0), w.units[i].dy + s * (c1.1 - c0.1)); w.order_move(i, x, y); }
        let mut col = std::mem::take(&mut w.collider); col.stiffness = k;
        let mut mx_pairs = 0u64; let mut tot = 0.0f64;
        for _ in 0..1800 { w.update(1.0 / 60.0); let t = Instant::now(); col.run(&mut w, true); tot += t.elapsed().as_secs_f64() * 1000.0; mx_pairs = mx_pairs.max(col.contacts); }
        let (pairs, depth) = penetration(&w);
        println!("  stiffness {k:.1}: 겹친 쌍 {pairs:>5} (최대 {mx_pairs}), 평균 침투 깊이 = 지름의 {:.0}%, 충돌 {:.2} ms/프레임", depth * 100.0, tot / 1800.0);
    }
    // A) 1만 vs 1만: 만부장 두 군단이 서로의 위치로 정면 돌격
    let mut w = World::new(1); w.spawn(200); w.roam = false;
    for i in 0..200 { w.set_faction(i, (i / 100) as u8); }
    let (c0, c1) = (centroid(&w, 0..100), centroid(&w, 100..200));
    for i in 0..200 {
        let s = if i < 100 { 1.0 } else { -1.0 };
        let (x, y) = (w.units[i].dx + s * (c1.0 - c0.0), w.units[i].dy + s * (c1.1 - c0.1));
        w.order_move(i, x, y);
    }
    run("[A] 1만 vs 1만 정면 돌격", &mut w, 40, 300);

    // B) 15만 vs 15만: 병사 30만 전원이 두 군대로 나뉘어 서로를 향해 돌격
    let mut w = World::new(1); w.spawn(3000); w.roam = false;
    for i in 0..3000 { w.set_faction(i, (i / 1500) as u8); }
    let (c0, c1) = (centroid(&w, 0..1500), centroid(&w, 1500..3000));
    for i in 0..3000 {
        let s = if i < 1500 { 1.0 } else { -1.0 };
        let (x, y) = (w.units[i].dx + s * (c1.0 - c0.0), w.units[i].dy + s * (c1.1 - c0.1));
        w.order_move(i, x, y);
    }
    run("[B] 15만 vs 15만 정면 돌격 (병사 30만)", &mut w, 60, 600);

    // C) 혼전(최악): 편이 천부장 단위로 섞인 30만 명이 한 곳(1500×1500)으로 전원 집결
    let mut w = World::new(1); w.spawn(3000); w.roam = false;
    for i in 0..3000 { w.set_faction(i, ((i / 10) % 2) as u8); }
    let mut r: u32 = 12345;
    let mut rnd = move || { r ^= r << 13; r ^= r >> 17; r ^= r << 5; (r >> 8) as f32 / 16777216.0 };
    for i in 0..3000 { w.order_move(i, 2000.0 + rnd() * 1500.0, 1500.0 + rnd() * 1500.0); }
    run("[C] 혼전: 편이 섞인 30만 명 전원이 한 곳으로 집결", &mut w, 60, 600);
}
