//! 수칙 효과 측정: 같은 작전(돌진 또는 지정)끼리, 한쪽에만 수칙 세트를 걸고 N판 (좌우를 번갈아 배치해 편향을 상쇄). 수칙 쪽 승률과 평균 생존을 낸다.
//! 사용: roe_match [판 수] [작전 id] [수칙 id ...]   (수칙 id: 1 교대 2 후퇴 3 지원 4 접촉시 방진 5 전부)
use corps_core::tactics::Plan;
use corps_core::world::World;
use std::sync::{Arc, Mutex};

fn play(seed: u32, plan: Plan, roe: u8, roe_left: bool) -> (u32, u32, [u32; 4]) {
    let mut w = World::new(seed);
    w.setup_duel(2500.0);
    w.set_plan(0, plan); w.set_plan(1, plan);
    w.set_roe_preset(if roe_left { 0 } else { 1 }, roe);
    for _ in 0..(400 * 30) { w.update(1.0 / 30.0); if w.corps_alive(0) == 0 || w.corps_alive(1) == 0 { break; } }
    let (x, y) = (w.corps_alive(0), w.corps_alive(1));
    if roe_left { (x, y, w.roe_stats) } else { (y, x, w.roe_stats) }   // 항상 (수칙 쪽 생존, 상대 생존)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: u32 = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(40);
    let plan = Plan::from_id(a.get(2).and_then(|v| v.parse().ok()).unwrap_or(1));
    let roes: Vec<u8> = a.iter().skip(3).filter_map(|v| v.parse().ok()).collect();
    let names = ["없음", "부대 교대", "후퇴", "그룹 지원", "접촉 시 방진", "전부"];
    for &roe in &roes {
        let next = Arc::new(Mutex::new(1u32));
        let out = Arc::new(Mutex::new(Vec::<(u32, u32, [u32; 4])>::new()));
        let hs: Vec<_> = (0..4).map(|_| { let (next, out) = (next.clone(), out.clone()); std::thread::spawn(move || loop {
            let seed = { let mut g = next.lock().unwrap(); let s = *g; *g += 1; s };
            if seed > n { break; }
            let r = play(seed, plan, roe, seed % 2 == 0);   // 짝수 시드는 왼쪽, 홀수는 오른쪽에 수칙
            out.lock().unwrap().push(r);
        }) }).collect();
        for h in hs { h.join().unwrap(); }
        let res = out.lock().unwrap();
        let (mut w, mut l) = (0u32, 0u32);
        let (mut sa, mut sb) = (0f64, 0f64);
        let mut st = [0f64; 4];
        for &(x, y, s) in res.iter() { if x > y { w += 1 } else if y > x { l += 1 } sa += x as f64; sb += y as f64; for i in 0..4 { st[i] += s[i] as f64; } }
        let g = (w + l).max(1) as f64;
        let z = (w as f64 - g / 2.0) / (g / 4.0).sqrt();
        println!("{} 작전 · 수칙 [{}] vs 수칙 없음 {}판: 수칙 쪽 승 {w} / 패 {l} (승률 {:.0}%, z={z:+.2}), 평균 생존 {:.0} vs {:.0}, 판당 발동 [부대후퇴 {:.1}, 그룹후퇴 {:.1}, 교대 {:.1}, 지원 {:.1}]",
            plan.name(), names[roe as usize], res.len(), w as f64 / g * 100.0, sa / res.len() as f64, sb / res.len() as f64, st[0] / res.len() as f64, st[1] / res.len() as f64, st[2] / res.len() as f64, st[3] / res.len() as f64);
    }
}
