use corps_core::tactics::Plan;
use corps_core::world::World;
fn main() {
    let mut w = World::new(1);
    w.setup_duel(2500.0);
    w.set_plan(0, Plan::Pincer); w.set_plan(1, Plan::Charge);
    w.set_roe_preset(0, 5);
    if std::env::var("NOAV").is_ok() { w.local_avoid = false; }
    if std::env::var("NOCOH").is_ok() { w.cohesion = false; }
    for step in 0..(260 * 30) {
        w.update(1.0 / 30.0);
        if step % 300 == 0 {
            let f = |m: usize| w.main_body(m).map_or("-".to_string(), |(c, r)| format!("({:.0},{:.0}) r={:.0}", c.0, c.1, r));
            // 교전 중인 부대들의 평균 위치 (싸움이 실제로 벌어지는 곳)
            let eng: Vec<usize> = (0..200).filter(|&u| w.targets.unit.get(u).map_or(false, |t| *t >= 0)).collect();
            let (ex, ey) = if eng.is_empty() { (0.0, 0.0) } else { (eng.iter().map(|&u| w.units[u].dx).sum::<f32>() / eng.len() as f32, eng.iter().map(|&u| w.units[u].dy).sum::<f32>() / eng.len() as f32) };
            println!("t={:3} A본대 {} (활동 {} / 후퇴 {}) B본대 {} (활동 {}) 교전부대 {} 평균 ({ex:.0},{ey:.0})", step / 30, f(0), w.corps_active(0), w.corps_retired(0), f(1), w.corps_active(1), eng.len());
        }
    }
}
