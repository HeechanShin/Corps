//! 좌우 편향 측정: 같은 작전끼리 여러 판(시드별) 붙여 왼쪽 승률·평균 생존 차이와 통계적 유의성을 본다 (스레드 병렬)
//! 사용: cargo run --release --example bias [판 수] [작전 id 1~5] [스레드 수]
use corps_core::tactics::Plan;
use corps_core::world::World;
use std::sync::{Arc, Mutex};

fn play(seed: u32, plan: Plan, swap: bool) -> (u32, u32) {
    let mut w = World::new(seed);
    w.setup_duel_ex(2500.0, swap);
    w.set_plan(0, plan); w.set_plan(1, plan);
    for _ in 0..(400 * 30) { w.update(1.0 / 30.0); if w.corps_alive(0) == 0 || w.corps_alive(1) == 0 { break; } }
    // 항상 (왼쪽 군단 생존, 오른쪽 군단 생존) 으로 돌려준다 (swap 이면 군단 번호와 좌우가 반대)
    if swap { (w.corps_alive(1), w.corps_alive(0)) } else { (w.corps_alive(0), w.corps_alive(1)) }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: u32 = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(64);
    let plan = Plan::from_id(a.get(2).and_then(|v| v.parse().ok()).unwrap_or(1));
    let threads: u32 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(4);
    let swap = a.get(4).map_or(false, |v| v == "swap");
    let next = Arc::new(Mutex::new(1u32));
    let out = Arc::new(Mutex::new(Vec::<(u32, u32)>::new()));
    let hs: Vec<_> = (0..threads).map(|_| { let (next, out) = (next.clone(), out.clone()); std::thread::spawn(move || loop {
        let seed = { let mut g = next.lock().unwrap(); let s = *g; *g += 1; s };
        if seed > n { break; }
        let r = play(seed, plan, swap);
        out.lock().unwrap().push(r);
    }) }).collect();
    for h in hs { h.join().unwrap(); }
    let res = out.lock().unwrap();
    let (mut lw, mut rw, mut ties) = (0u32, 0u32, 0u32);
    let (mut ls, mut rs) = (0f64, 0f64);
    for &(x, y) in res.iter() { if x > y { lw += 1 } else if y > x { rw += 1 } else { ties += 1 } ls += x as f64; rs += y as f64; }
    let games = lw + rw;
    // 이항 검정 (귀무가설: 왼쪽 승률 50%) 정규 근사 z 값
    let z = if games > 0 { (lw as f64 - games as f64 / 2.0) / (games as f64 / 4.0).sqrt() } else { 0.0 };
    println!("{}{} 끼리 {}판: 왼쪽 승 {lw} / 오른쪽 승 {rw} (무 {ties}), 왼쪽 승률 {:.1}%, z={z:+.2} (|z|>2 이면 편향), 평균 생존 왼쪽 {:.0} / 오른쪽 {:.0}",
        if swap { "[좌우 맞바꿈] " } else { "" }, plan.name(), res.len(), lw as f64 / games.max(1) as f64 * 100.0, ls / res.len() as f64, rs / res.len() as f64);
}
