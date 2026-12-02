use corps_core::tactics::Plan;
use corps_core::world::World;
fn main() {
    let mut w = World::new(1);
    w.setup_duel(2500.0);
    w.set_plan(0, Plan::Pincer); w.set_plan(1, Plan::Charge);
    w.set_roe_preset(0, 5);
    for _ in 0..(200 * 30) { w.update(1.0 / 30.0); }
    let snap = |w: &World| -> Vec<Option<(f32, f32)>> { (0..20).map(|k| { let (a, b) = w.node_range(1, k); w.group_center(a, b) }).collect() };
    let s0 = snap(&w);
    for _ in 0..(5 * 30) { w.update(1.0 / 30.0); }
    let s1 = snap(&w);
    let mb = |m: usize| w.main_body(m).unwrap().0;
    println!("A본대 {:?}  B본대 {:?}", mb(0), mb(1));
    for k in 0..20 {
        let (Some(a), Some(b)) = (s0[k], s1[k]) else { println!("그룹 {k}: 전멸"); continue };
        let (vx, vy) = ((b.0 - a.0) / 5.0, (b.1 - a.1) / 5.0);
        let o = w.orders[1][k];
        let (a_, b_) = w.node_range(1, k);
        let alive: u32 = (a_..b_).map(|u| w.unit_alive[u]).sum();
        let to_goal = (o.gx - b.0, o.gy - b.1);
        let dg = to_goal.0.hypot(to_goal.1);
        let cos = if dg > 1.0 && vx.hypot(vy) > 1.0 { (vx * to_goal.0 + vy * to_goal.1) / (vx.hypot(vy) * dg) } else { f32::NAN };
        // 이 그룹의 부대들이 잡은 타겟(적 부대)까지 평균 방향
        let tu: Vec<usize> = (a_..b_).filter_map(|u| { let t = *w.targets.unit.get(u)?; if t >= 0 { Some(t as usize) } else { None } }).collect();
        let tg = w.targets.g1.get(k).copied().unwrap_or(-1);
        let (tcos, tdist) = if tg >= 0 { let h = w.collider.h[1][tg as usize]; let (tx, ty) = (h.0 - b.0, h.1 - b.1); let d = tx.hypot(ty); (if d > 1.0 && vx.hypot(vy) > 1.0 { (vx * tx + vy * ty) / (vx.hypot(vy) * d) } else { f32::NAN }, d) } else { (f32::NAN, f32::NAN) };
        let ut: Vec<(f32, f32)> = (a_..b_).filter_map(|u| { let t = *w.targets.unit.get(u)?; if t < 0 { return None; } let h = w.collider.h[0][t as usize]; Some((h.0 - w.units[u].dx, h.1 - w.units[u].dy)) }).collect();
        let ucos = if ut.is_empty() { f32::NAN } else { let (mx, my) = (ut.iter().map(|x| x.0).sum::<f32>() / ut.len() as f32, ut.iter().map(|x| x.1).sum::<f32>() / ut.len() as f32); if vx.hypot(vy) > 1.0 && mx.hypot(my) > 1.0 { (vx * mx + vy * my) / (vx.hypot(vy) * mx.hypot(my)) } else { f32::NAN } };
        println!("      └ 그룹 타겟 {tg} (거리 {tdist:.0}, 속도와 cos {tcos:.2}) · 교전 부대 타겟 방향과 cos {ucos:.2}");
        println!("그룹 {k:2} 중심 ({:6.0},{:6.0}) 속도 ({vx:5.1},{vy:5.1}) 생존 {alive:4} 후퇴 {} 명령 {} 목표까지 {dg:5.0}px 속도·목표방향 cos {cos:5.2} 교전부대 {}", b.0, b.1, w.retired_g1[k], if o.active { if o.attack { "공격" } else { "이동" } } else { "없음" }, tu.len());
    }
}
