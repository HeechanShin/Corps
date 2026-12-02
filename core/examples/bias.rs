//! 좌우 편향 확인: 같은 작전끼리 여러 판 붙여 왼쪽 승률과 평균 생존 차이를 본다
use corps_core::tactics::Plan;
use corps_core::world::World;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: u32 = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(16);
    let plan = Plan::from_id(a.get(2).and_then(|v| v.parse().ok()).unwrap_or(1));
    let (mut lw, mut rw, mut ls, mut rs) = (0, 0, 0f32, 0f32);
    for seed in 1..=n {
        let mut w = World::new(seed);
        w.setup_duel(2500.0);
        w.set_plan(0, plan); w.set_plan(1, plan);
        for _ in 0..(400 * 30) { w.update(1.0 / 30.0); if w.corps_alive(0) == 0 || w.corps_alive(1) == 0 { break; } }
        let (x, y) = (w.corps_alive(0), w.corps_alive(1));
        if x > y { lw += 1 } else if y > x { rw += 1 }
        ls += x as f32; rs += y as f32;
    }
    println!("{} 끼리 {n}판: 왼쪽 승 {lw} / 오른쪽 승 {rw}, 평균 생존 왼쪽 {:.0} / 오른쪽 {:.0}", plan.name(), ls / n as f32, rs / n as f32);
}
