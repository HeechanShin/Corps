//! 초반 편향 측정: 접촉 후 일정 시간 동안의 좌우 사망자 차이를 시드 여러 개로 모아 본다 (승패보다 표본이 훨씬 많아 민감하다).
//! 사용: early [시드 수] [종료 시각 초] [옵션: noavoid nocoh nosolcol noapproach nopush]
use corps_core::tactics::Plan;
use corps_core::world::World;
use std::sync::{Arc, Mutex};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: u32 = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(40);
    let tend: f32 = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(30.0);
    let opts: Vec<String> = a.iter().skip(3).cloned().collect();
    let next = Arc::new(Mutex::new(1u32));
    let out = Arc::new(Mutex::new(Vec::<f64>::new()));
    let hs: Vec<_> = (0..4).map(|_| { let (next, out, opts) = (next.clone(), out.clone(), opts.clone()); std::thread::spawn(move || loop {
        let seed = { let mut g = next.lock().unwrap(); let s = *g; *g += 1; s };
        if seed > n { break; }
        let mut w = World::new(seed);
        w.setup_duel(2500.0);
        for o in &opts { match o.as_str() {
            "noavoid" => w.local_avoid = false, "nocoh" => w.cohesion = false, "nosolcol" => w.soldier_collision = false,
            "noapproach" => w.soldier_approach = false, "noflow" => w.use_flow = false, _ => {} } }
        w.set_plan(0, Plan::Charge); w.set_plan(1, Plan::Charge);
        let mut t = 0.0; while t < tend { w.update(1.0 / 30.0); t += 1.0 / 30.0; }
        out.lock().unwrap().push((10000.0 - w.corps_alive(0) as f64) - (10000.0 - w.corps_alive(1) as f64));   // 왼쪽 사망 − 오른쪽 사망
    }) }).collect();
    for h in hs { h.join().unwrap(); }
    let v = out.lock().unwrap();
    let m = v.iter().sum::<f64>() / v.len() as f64;
    let sd = (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / v.len() as f64).sqrt();
    println!("옵션 {:?}: {}판, 왼쪽 사망 − 오른쪽 사망 평균 {:.1} (표준편차 {:.1}, z={:+.2})  [양수 = 왼쪽이 더 많이 죽음]", opts, v.len(), m, sd, m / (sd / (v.len() as f64).sqrt()));
}
