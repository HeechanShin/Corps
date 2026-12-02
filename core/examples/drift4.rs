//! 표류가 회피 때문인지 확인: 시드 여러 개를 회피 켬/끔으로 돌려 t=150, 200 초의 본대 이탈 거리(원점에서)와 전투 종료 시각을 비교
use corps_core::tactics::Plan;
use corps_core::world::World;
use std::sync::{Arc, Mutex};
fn main() {
    let n: u32 = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(8);
    let only_on = std::env::args().nth(2).as_deref() == Some("on");
    for avoid in if only_on { vec![true] } else { vec![true, false] } {
        let out = Arc::new(Mutex::new(Vec::<(f32, f32, f32, f32)>::new()));
        let next = Arc::new(Mutex::new(1u32));
        let hs: Vec<_> = (0..4).map(|_| { let (out, next) = (out.clone(), next.clone()); std::thread::spawn(move || loop {
            let seed = { let mut g = next.lock().unwrap(); let s = *g; *g += 1; s };
            if seed > n { break; }
            let mut w = World::new(seed);
            w.setup_duel(2500.0);
            w.local_avoid = avoid;
            w.set_plan(0, Plan::Pincer); w.set_plan(1, Plan::Charge);
            w.set_roe_preset(0, 5);
            let (mut d150, mut d200, mut end) = (f32::NAN, f32::NAN, 300.0f32);
            for step in 0..(300 * 30) {
                w.update(1.0 / 30.0);
                let t = step as f32 / 30.0;
                let dist = || { let mut worst = 0f32; for m in 0..2 { if let Some((c, _)) = w.main_body(m) { if w.corps_active(m) > 0 { worst = worst.max(c.0.hypot(c.1)); } } } worst };
                if step == 150 * 30 { d150 = dist(); }
                if step == 200 * 30 { d200 = dist(); }
                if w.corps_active(0) == 0 || w.corps_active(1) == 0 { end = t; break; }
            }
            let eng_late = (0..200).filter(|&u| w.targets.unit.get(u).map_or(false, |t| *t >= 0)).count() as f32;
            out.lock().unwrap().push((d150, d200, end, eng_late));
        }) }).collect();
        for h in hs { h.join().unwrap(); }
        let v = out.lock().unwrap();
        let mean = |f: &dyn Fn(&(f32, f32, f32, f32)) -> f32| { let xs: Vec<f32> = v.iter().map(f).filter(|x| !x.is_nan()).collect(); xs.iter().sum::<f32>() / xs.len().max(1) as f32 };
        let mut d200: Vec<i32> = v.iter().map(|x| x.1).filter(|x| !x.is_nan()).map(|x| x as i32).collect(); d200.sort();
        println!("회피 {}: {}판, t=150 본대 이탈 평균 {:.0}px, t=200 평균 {:.0}px (판별 {:?}), 종료 시각 평균 {:.0}s (300s 까지 안 끝난 판 {})", if avoid { "켬" } else { "끔" }, v.len(), mean(&|x| x.0), mean(&|x| x.1), d200, mean(&|x| x.2), v.iter().filter(|x| x.2 >= 299.0).count());
    }
}
