//! 작전 대결: 군단 0(왼쪽) 작전 × 군단 1(오른쪽) 작전을 모두 맞붙여 결과표를 만든다.
//! 사용: cargo run --release --example tournament [separation] [max_seconds] [retreat_ratio]
use corps_core::tactics::Plan;
use corps_core::world::World;

fn battle(pa: Plan, pb: Plan, sep: f32, max_s: f32, retreat: f32, seed: u32) -> (u32, u32, f32) {
    let mut w = World::new(seed);
    w.setup_duel(sep);
    w.set_retreat_ratio(0, retreat); w.set_retreat_ratio(1, retreat);
    w.set_plan(0, pa); w.set_plan(1, pb);
    let dt = 1.0 / 30.0;
    let mut t = 0.0;
    while t < max_s {
        w.update(dt); t += dt;
        if w.corps_alive(0) == 0 || w.corps_alive(1) == 0 { break; }
    }
    (w.corps_alive(0), w.corps_alive(1), t)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let sep: f32 = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(2500.0);
    let max_s: f32 = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(500.0);
    let retreat: f32 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(0.0);
    if a.get(4).map_or(false, |v| v == "one") {
        let s = std::time::Instant::now();
        let (x, y, t) = battle(Plan::Charge, Plan::Charge, sep, max_s, retreat, 1);
        println!("돌진 vs 돌진: {x} vs {y}, 시뮬 {t:.0}s, 실제 {:?}", s.elapsed());
        return;
    }
    let seeds: u32 = a.get(4).and_then(|v| v.parse().ok()).unwrap_or(3);
    let n = Plan::ALL.len();
    // res[i][j] = (왼쪽 평균 생존, 오른쪽 평균 생존, 왼쪽 승수, 오른쪽 승수)  (왼쪽 = 행 작전, 오른쪽 = 열 작전)
    let mut res = vec![vec![(0f32, 0f32, 0u32, 0u32); n]; n];
    for i in 0..n { for j in 0..n {
        let s = std::time::Instant::now();
        let (mut sa, mut sb, mut wa, mut wb) = (0f32, 0f32, 0u32, 0u32);
        for seed in 1..=seeds {
            let (x, y, _) = battle(Plan::ALL[i], Plan::ALL[j], sep, max_s, retreat, seed);
            sa += x as f32; sb += y as f32;
            if x > y { wa += 1 } else if y > x { wb += 1 }
        }
        res[i][j] = (sa / seeds as f32, sb / seeds as f32, wa, wb);
        eprintln!("{} vs {}: 평균 {:.0} vs {:.0} (승 {wa}:{wb}) {:?}", Plan::ALL[i].name(), Plan::ALL[j].name(), res[i][j].0, res[i][j].1, s.elapsed());
    } }
    println!("\n행 = 왼쪽 군단 작전, 열 = 오른쪽 군단 작전. 칸 = 왼쪽 평균 생존 / 오른쪽 평균 생존 ({seeds}판 평균, 각 10,000명 / 승-패)");
    print!("| 왼쪽＼오른쪽 |"); for p in Plan::ALL { print!(" {} |", p.name()); } println!(" 종합 승률 |");
    print!("|---|"); for _ in 0..=n { print!("---|"); } println!();
    for i in 0..n {
        print!("| {} |", Plan::ALL[i].name());
        let (mut wins, mut games) = (0u32, 0u32);
        for j in 0..n {
            let (x, y, wa, wb) = res[i][j];
            print!(" {:.0} / {:.0} ({}-{}) |", x, y, wa, wb);
            wins += wa; games += seeds;                                  // 왼쪽으로 싸운 경기
            wins += res[j][i].3;                                         // 오른쪽으로 싸운 경기
            games += seeds;
        }
        println!(" {:.0}% |", wins as f32 / games as f32 * 100.0);
    }
}
