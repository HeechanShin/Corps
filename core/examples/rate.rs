//! 병사당 공격 횟수(초당)를 진형별로 시간대마다 비교: 교전 효율(접촉해서 실제로 칠 수 있는 비율)을 본다. 이론 최대 = 1/0.6 = 1.67회/초
use corps_core::world::World;
fn main() {
    let names = ["횡대", "종대", "방진", "쐐기", "원진", "산개"];
    let seeds = 24u32;
    for (fa, fb) in [(0usize, 2usize), (0, 0), (2, 2), (4, 4)] {
        println!("== {} (왼) vs {} (오) ==", names[fa], names[fb]);
        let mut acc = vec![[0f64; 4]; 8];   // 초별 [왼 공격수, 왼 생존초, 오 공격수, 오 생존초]
        for seed in 1..=seeds {
            let mut w = World::new(seed);
            w.spawn(2); w.roam = false;
            w.set_faction(0, 0); w.set_faction(1, 1);
            let (a, b) = (w.units[0].dx, w.units[1].dx);
            w.shift_units(0, 1, -a - 200.0, 0.0, true); let (ay, by) = (w.units[0].dy, w.units[1].dy);
            w.shift_units(1, 2, -b + 200.0, ay - by, true);
            w.apply_formation(0, fa, 0.0); w.apply_formation(1, fb, std::f32::consts::PI);
            w.attack_move(0, 300.0, ay); w.attack_move(1, -300.0, ay);
            for s in 0..8 {
                let before = w.atk_done.clone();
                let alive0 = (0..100).filter(|&i| w.alive(i)).count() as f64;
                let alive1 = (100..200).filter(|&i| w.alive(i)).count() as f64;
                for _ in 0..30 { w.update(1.0 / 30.0); }
                let att = |r: std::ops::Range<usize>| r.map(|i| (w.atk_done[i] - before[i]) as f64).sum::<f64>();
                acc[s][0] += att(0..100); acc[s][1] += (alive0 + (0..100).filter(|&i| w.alive(i)).count() as f64) / 2.0;
                acc[s][2] += att(100..200); acc[s][3] += (alive1 + (100..200).filter(|&i| w.alive(i)).count() as f64) / 2.0;
            }
        }
        for s in 2..8 { let a = acc[s]; println!("  t={}~{}s 병사당 초당 공격: 왼 {:.2}  오 {:.2}  (합계 공격수 왼 {:.0} 오 {:.0})", s, s + 1, a[0] / a[1].max(1.0), a[2] / a[3].max(1.0), a[0] / seeds as f64, a[2] / seeds as f64); }
    }
}
