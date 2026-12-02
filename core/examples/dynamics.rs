//! 전투의 역동성 측정: 승패가 아니라 "전투가 얼마나 다채롭게 흘러가는가"를 지표로 잰다.
//! 같은 작전·수칙을 양쪽이 쓰고(스타일 자체의 동적 성질), 장애물 전장과 평지를 비교한다.
//! 사용: dynamics [시드 수] [terrain|flat|both]
use corps_core::tactics::Plan;
use corps_core::world::World;
use std::sync::{Arc, Mutex};

const CENTER: (f32, f32) = (4000.0, 4000.0);

#[derive(Default, Clone, Debug)]
struct M {
    contact_at: f32,      // 첫 교전 시각
    duration: f32,        // 교전 시작부터 끝까지
    move_px_s: f32,       // 교전 중 부대당 이동 속도 평균 (px/s)
    fronts_mean: f32,     // 동시에 열린 전선 수 평균 (교전 부대 군집)
    fronts_max: f32,
    front_path: f32,      // 전선 중심이 이동한 총 거리
    spread: f32,          // 교전 지점들의 퍼짐 (중심까지 평균 거리)
    events_min: f32,      // 분당 수칙 발동 + 대형 전환
    lead_changes: f32,    // 우세가 뒤바뀐 횟수
    stall: f32,           // 정체 비율: 10초 동안 사망이 거의 없던 창의 비율
    wide: f32, narrow: f32, around: f32,   // 능선을 통과한 부대 수 (넓은 틈 / 좁은 틈 / 끝을 돌아서)
    ended: f32,
}

fn run(seed: u32, plan: Plan, roe: u8, terrain: bool) -> M {
    let mut w = World::new(seed);
    w.setup_duel_at(2500.0, false, CENTER);
    if terrain { w.build_obstacle_field(CENTER); }
    w.set_plan(0, plan); w.set_plan(1, plan);
    w.set_roe_preset(0, roe); w.set_roe_preset(1, roe);
    let n = 200usize;
    let mut m = M::default();
    let (mut prev_pos, mut prev_form): (Vec<(f32, f32)>, Vec<usize>) = ((0..n).map(|u| (w.units[u].dx, w.units[u].dy)).collect(), (0..n).map(|u| w.units[u].form).collect());
    let mut prev_side: Vec<f32> = (0..n).map(|u| w.units[u].dx - CENTER.0).collect();
    let (mut contact, mut samples) = (None::<f32>, 0f32);
    let (mut move_sum, mut fronts_sum, mut spread_sum, mut form_changes) = (0f64, 0f64, 0f64, 0f64);
    let mut centroid_prev: Option<(f32, f32)> = None;
    let mut lead = 0i32; let mut deaths_hist: Vec<u64> = Vec::new();
    let mut end = 400.0f32;
    for sec in 1..=400 {
        for _ in 0..30 { w.update(1.0 / 30.0); }
        let t = sec as f32;
        deaths_hist.push(w.stat_deaths);
        // 이동량, 대형 전환, 능선 통과
        let mut mv = 0f64; let mut alive_units = 0f64;
        for u in 0..n {
            let (x, y) = (w.units[u].dx, w.units[u].dy);
            if w.unit_alive[u] > 0 { mv += ((x - prev_pos[u].0).hypot(y - prev_pos[u].1)) as f64; alive_units += 1.0; }
            if w.units[u].form != prev_form[u] { form_changes += 1.0; prev_form[u] = w.units[u].form; }
            let side = x - CENTER.0;
            if prev_side[u].signum() != side.signum() && w.unit_alive[u] > 0 {
                let dy = y - CENTER.1;
                if (-700.0..-250.0).contains(&dy) { m.wide += 1.0 } else if (500.0..640.0).contains(&dy) { m.narrow += 1.0 } else if dy.abs() >= 1700.0 { m.around += 1.0 }
            }
            prev_side[u] = side; prev_pos[u] = (x, y);
        }
        // 교전 부대 군집(전선)
        let eng: Vec<usize> = (0..n).filter(|&u| w.unit_alive[u] > 0 && w.targets.unit.get(u).map_or(false, |t| *t >= 0)).collect();
        if contact.is_none() && !eng.is_empty() { contact = Some(t); m.contact_at = t; }
        if contact.is_some() {
            samples += 1.0;
            move_sum += mv / alive_units.max(1.0);
            // 단일 연결 군집 (300px)
            let mut parent: Vec<usize> = (0..eng.len()).collect();
            fn find(p: &mut Vec<usize>, a: usize) -> usize { let mut a = a; while p[a] != a { p[a] = p[p[a]]; a = p[a]; } a }
            for i in 0..eng.len() { for j in i + 1..eng.len() {
                let (a, b) = (&w.units[eng[i]], &w.units[eng[j]]);
                if (a.dx - b.dx).hypot(a.dy - b.dy) < 300.0 { let (ri, rj) = (find(&mut parent, i), find(&mut parent, j)); parent[ri] = rj; }
            } }
            let mut size = std::collections::HashMap::new();
            for i in 0..eng.len() { let r = find(&mut parent, i); *size.entry(r).or_insert(0usize) += 1; }
            let fronts = size.values().filter(|&&s| s >= 3).count() as f32;
            fronts_sum += fronts as f64; m.fronts_max = m.fronts_max.max(fronts);
            if !eng.is_empty() {
                let (cx, cy) = (eng.iter().map(|&u| w.units[u].dx).sum::<f32>() / eng.len() as f32, eng.iter().map(|&u| w.units[u].dy).sum::<f32>() / eng.len() as f32);
                if let Some(p) = centroid_prev { m.front_path += (cx - p.0).hypot(cy - p.1); }
                centroid_prev = Some((cx, cy));
                spread_sum += (eng.iter().map(|&u| (w.units[u].dx - cx).hypot(w.units[u].dy - cy)).sum::<f32>() / eng.len() as f32) as f64;
            }
            // 우세 교체 (활동 병사 수 차이, 5% 여유)
            let (a0, a1) = (w.corps_active(0) as i32, w.corps_active(1) as i32);
            let margin = (a0.max(a1) as f32 * 0.05) as i32;
            let cur = if a0 - a1 > margin { 1 } else if a1 - a0 > margin { -1 } else { 0 };
            if cur != 0 { if lead != 0 && cur != lead { m.lead_changes += 1.0; } lead = cur; }
        }
        if w.corps_active(0) == 0 || w.corps_active(1) == 0 { end = t; m.ended = 1.0; break; }
    }
    let c = contact.unwrap_or(end);
    m.duration = end - c;
    if samples > 0.0 { m.move_px_s = (move_sum / samples as f64) as f32; m.fronts_mean = (fronts_sum / samples as f64) as f32; m.spread = (spread_sum / samples as f64) as f32; }
    let roe_events: u32 = w.roe_stats.iter().sum();
    m.events_min = ((roe_events as f64 + form_changes) / (m.duration.max(1.0) as f64 / 60.0)) as f32;
    // 정체: 교전 시작 이후 10초 창에서 사망 5명 미만인 창의 비율
    let start = c as usize;
    let mut windows = 0; let mut stalled = 0;
    let mut s = start; while s + 10 < deaths_hist.len().min(end as usize) { windows += 1; if deaths_hist[s + 10] - deaths_hist[s] < 5 { stalled += 1; } s += 10; }
    m.stall = if windows > 0 { stalled as f32 / windows as f32 } else { 0.0 };
    m
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let seeds: u32 = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(6);
    let mode = a.get(2).map(|s| s.as_str()).unwrap_or("both");
    let plans = Plan::ALL;
    let roes = [0u8, 5u8];
    let terrains: Vec<bool> = match mode { "terrain" => vec![true], "flat" => vec![false], _ => vec![true, false] };
    let mut jobs = Vec::new();
    for &t in &terrains { for &p in &plans { for &r in &roes { for s in 1..=seeds { jobs.push((t, p, r, s)); } } } }
    let total = jobs.len();
    let jobs = Arc::new(Mutex::new(jobs));
    let out = Arc::new(Mutex::new(Vec::<((bool, Plan, u8), M)>::new()));
    let hs: Vec<_> = (0..4).map(|_| { let (jobs, out) = (jobs.clone(), out.clone()); std::thread::spawn(move || loop {
        let job = { jobs.lock().unwrap().pop() };
        let Some((t, p, r, s)) = job else { break };
        let m = run(s, p, r, t);
        let mut o = out.lock().unwrap(); o.push(((t, p, r), m)); eprintln!("완료 {} / {}", o.len(), total);
    }) }).collect();
    for h in hs { h.join().unwrap(); }
    let res = out.lock().unwrap();
    println!("| 전장 | 작전 | 수칙 | 교전 지속(초) | 부대 이동(px/s) | 전선 수 평균/최대 | 전선 이동거리 | 교전 퍼짐(px) | 사건/분 | 우세 교체 | 정체 비율 | 능선 통과 넓은틈/좁은틈/돌아서 | 종결 |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for &t in &terrains { for &p in &plans { for &r in &roes {
        let v: Vec<&M> = res.iter().filter(|(k, _)| *k == (t, p, r)).map(|(_, m)| m).collect();
        let n = v.len() as f32;
        let mean = |f: &dyn Fn(&M) -> f32| v.iter().map(|m| f(m)).sum::<f32>() / n;
        println!("| {} | {} | {} | {:.0} | {:.1} | {:.1} / {:.1} | {:.0} | {:.0} | {:.1} | {:.1} | {:.0}% | {:.0} / {:.0} / {:.0} | {:.0}% |",
            if t { "장애물" } else { "평지" }, p.name(), if r == 0 { "없음" } else { "전부" },
            mean(&|m| m.duration), mean(&|m| m.move_px_s), mean(&|m| m.fronts_mean), mean(&|m| m.fronts_max), mean(&|m| m.front_path), mean(&|m| m.spread),
            mean(&|m| m.events_min), mean(&|m| m.lead_changes), mean(&|m| m.stall) * 100.0, mean(&|m| m.wide), mean(&|m| m.narrow), mean(&|m| m.around), mean(&|m| m.ended) * 100.0);
    } } }
}
