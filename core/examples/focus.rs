//! 화력 집중도 측정: 받은 피해 중 실제 사망으로 이어진 비율(집중 효율)과 부상자 분포를 진형 조합별로 시간대마다 본다.
//! 집중 효율 = 사망자 × 10 ÷ 받은 총 피해. 높을수록 피해가 소수에게 몰려 빨리 죽는다 (낮으면 부상자만 늘다가 한꺼번에 무너진다).
use corps_core::world::World;
fn main() {
    let names = ["횡대", "종대", "방진", "쐐기", "원진", "산개"];
    let seeds = 24u32;
    for (fa, fb) in [(0usize, 2usize), (0, 0), (2, 2)] {
        println!("== {} (왼쪽) vs {} (오른쪽): {seeds}판 평균 ==", names[fa], names[fb]);
        let times = [4usize, 6, 8, 10];
        let mut acc = vec![[[0f64; 5]; 2]; times.len()]; // [시각][진영] = (받은 피해, 사망, 부상 생존, 부상자 평균 체력, 생존)
        for seed in 1..=seeds {
            let mut w = World::new(seed);
            w.spawn(2); w.roam = false;
            w.set_faction(0, 0); w.set_faction(1, 1);
            let (a, b) = (w.units[0].dx, w.units[1].dx);
            w.shift_units(0, 1, -a - 200.0, 0.0, true); let (ay, by) = (w.units[0].dy, w.units[1].dy);
            w.shift_units(1, 2, -b + 200.0, ay - by, true);
            w.apply_formation(0, fa, 0.0); w.apply_formation(1, fb, std::f32::consts::PI);
            w.attack_move(0, 300.0, ay); w.attack_move(1, -300.0, ay);
            let mut ti = 0; let mut t = 0usize;
            while ti < times.len() {
                for _ in 0..30 { w.update(1.0 / 30.0); } t += 1;
                if t == times[ti] {
                    for side in 0..2 {
                        let r = side * 100..side * 100 + 100;
                        let dmg: f32 = r.clone().map(|i| w.hp_max[i] - w.hp[i]).sum();
                        let dead = r.clone().filter(|&i| !w.alive(i)).count() as f64;
                        let wounded: Vec<f32> = r.clone().filter(|&i| w.alive(i) && w.hp[i] < w.hp_max[i]).map(|i| w.hp[i]).collect();
                        let s = &mut acc[ti][side];
                        s[0] += dmg as f64; s[1] += dead; s[2] += wounded.len() as f64;
                        s[3] += wounded.iter().sum::<f32>() as f64 / wounded.len().max(1) as f64; s[4] += r.filter(|&i| w.alive(i)).count() as f64;
                    }
                    ti += 1;
                }
            }
        }
        for (ti, &t) in times.iter().enumerate() {
            let f = |side: usize| { let s = acc[ti][side]; let n = seeds as f64; format!("받은 피해 {:.0}, 사망 {:.1}, 집중 효율 {:.0}%, 부상 생존 {:.1} (평균 체력 {:.1}), 생존 {:.1}", s[0] / n, s[1] / n, s[1] * 10.0 / s[0].max(1.0) * 100.0, s[2] / n, s[3] / n, s[4] / n) };
            println!("  t={t}s 왼쪽[{}]\n        오른쪽[{}]", f(0), f(1));
        }
    }
}
