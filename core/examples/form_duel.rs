//! 진형 대결: 부대 하나(100명) 대 부대 하나, 진형별로 모든 조합을 여러 시드로 붙인다. 칸 = 왼쪽 부대 승률 (평균 남은 병사: 왼 / 오)
use corps_core::world::World;
fn fight(fa: usize, fb: usize, seed: u32, leash: f32, range: f32) -> (u32, u32) {
    let mut w = World::new(seed);
    w.cmd_leash = leash; w.cmd_range = range;
    w.spawn(2); w.roam = false;
    w.set_faction(0, 0); w.set_faction(1, 1);
    // 두 부대를 400px 떨어뜨려 서로 마주 보게 한 뒤 서로에게 공격 이동
    let (a, b) = (w.units[0].dx, w.units[1].dx);
    w.shift_units(0, 1, -a - 200.0, 0.0, true); let (ay, by) = (w.units[0].dy, w.units[1].dy);
    w.shift_units(1, 2, -b + 200.0, ay - by, true);
    w.apply_formation(0, fa, 0.0); w.apply_formation(1, fb, std::f32::consts::PI);
    w.attack_move(0, 300.0, ay); w.attack_move(1, -300.0, ay);
    for _ in 0..(120 * 30) { w.update(1.0 / 30.0); if w.unit_alive[0] == 0 || w.unit_alive[1] == 0 { break; } }
    (w.unit_alive[0], w.unit_alive[1])
}
fn variants() {
    for (leash, range) in [(60.0f32, 60.0f32), (120.0, 120.0), (30.0, 30.0), (200.0, 200.0)] {
        let seeds = 24u32;
        let mut out = Vec::new();
        for (a, b) in [(0usize, 2usize), (0, 4), (2, 4)] {
            let (mut w, mut sa, mut sb) = (0, 0u32, 0u32);
            for s in 1..=seeds { let (x, y) = fight(a, b, s, leash, range); if x > y { w += 1 } sa += x; sb += y; }
            out.push(format!("{}vs{}: {:.0}% ({:.0}/{:.0})", a, b, w as f32 / seeds as f32 * 100.0, sa as f32 / seeds as f32, sb as f32 / seeds as f32));
        }
        println!("leash={leash} range={range}: {}", out.join(" | "));
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("variants") { variants(); return; }
    let names = ["횡대", "종대", "방진", "쐐기", "원진", "산개"];
    let seeds = 24u32;
    print!("| 왼쪽＼오른쪽 |"); for n in names { print!(" {n} |"); } println!();
    print!("|---|"); for _ in 0..7 { print!("---|"); } println!();
    for i in 0..6 {
        print!("| {} |", names[i]);
        for j in 0..6 {
            let (mut w, mut sa, mut sb) = (0, 0u32, 0u32);
            for s in 1..=seeds { let (x, y) = fight(i, j, s, 60.0, 60.0); if x > y { w += 1 } sa += x; sb += y; }
            print!(" {:.0}% ({:.0}/{:.0}) |", w as f32 / seeds as f32 * 100.0, sa as f32 / seeds as f32, sb as f32 / seeds as f32);
        }
        println!();
    }
}
