//! 병사 단위 충돌 (적군끼리만). 병사 = 반지름 SOLDIER_R 의 원.
//! 구조: 지휘 계층(부대 → 천부장 → 만부장)을 그대로 쓰는 암묵적 BVH.
//!   1) 매 프레임 부대/천부장/만부장 외곽 원을 실제 병사 위치로 아래→위로 재계산(refit)
//!   2) 위에서부터 노드 쌍을 순회: 같은 편이 통째로 모인 노드는 건너뛰고, 원이 안 겹치면 하위 전체를 건너뜀
//!   3) 겹친 부대 쌍에서는 상대 원 안에 든 병사만 추려(렌즈 필터) 그 병사끼리만 거리² 비교
//!   4) 겹친 쌍은 서로 절반씩 밀어냄 (위치 기반). 병사는 슬롯으로 돌아가려 하므로 전열이 '비집고 들어가는' 모양이 된다.
//! 아군끼리·같은 부대 안은 검사하지 않는다 (지휘관 단위 충돌과 대형 슬롯 간격이 담당).
use crate::formation::UNIT_SIZE;
use crate::world::World;

pub const SOLDIER_R: f32 = 0.9;

pub type H = (f32, f32, f32); // 원 (x, y, r)

pub struct SoldierCollider {
    /// 겹침 해소 강도 (1 = 한 프레임에 전부 해소). 낮을수록 부드럽게 밀리지만 돌격 시 서로 통과하기 쉬움
    pub stiffness: f32,
    /// 실제 병사 위치로 계산한 외곽 원: [0]=부대(백부장) [1]=천부장 그룹 [2]=만부장 그룹. 모든 병사는 자기 조상 원 안에 있다
    pub h: [Vec<H>; 3],
    /// 노드 안이 전부 같은 진영이면 Some(진영), 섞여 있으면 None
    pub fac: [Vec<Option<u8>>; 3],
    stack: Vec<(u8, u8, u32, u32)>, // (종류 0=쌍 1=자기자신, 레벨, a, b)
    pairs: Vec<(u32, u32)>,
    /// 직전 프레임 통계
    pub contacts: u64,       // 겹친 적군 병사 쌍
    pub unit_pairs: u64,     // 병사 검사까지 내려간 부대 쌍
    pub pairs_checked: u64,  // 병사 단위로 비교한 횟수(렌즈 필터 포함)
    // 밀어내기 변위 누적 버퍼: 모든 접촉을 프레임 시작 위치로 계산해 모은 뒤 한꺼번에 적용 (처리 순서에 따른 유불리 없음)
    pdx: Vec<f32>,
    pdy: Vec<f32>,
}

impl Default for SoldierCollider {
    fn default() -> Self {
        SoldierCollider { stiffness: 0.8, h: Default::default(), fac: Default::default(), stack: Vec::new(), pairs: Vec::new(), contacts: 0, unit_pairs: 0, pairs_checked: 0, pdx: Vec::new(), pdy: Vec::new() }
    }
}

fn enclose(ch: &[H]) -> H {
    let live: Vec<&H> = ch.iter().filter(|c| c.2 >= 0.0).collect();   // 전멸한 하위 원(r<0)은 무시
    if live.is_empty() { return (0.0, 0.0, -1.0); }
    let (mut x, mut y) = (0.0, 0.0);
    for c in &live { x += c.0; y += c.1; }
    x /= live.len() as f32; y /= live.len() as f32;
    (x, y, live.iter().map(|c| (c.0 - x).hypot(c.1 - y) + c.2).fold(0.0, f32::max))
}

impl SoldierCollider {
    fn kids(&self, lv: usize, k: usize) -> std::ops::Range<usize> { k * 10..((k + 1) * 10).min(self.h[lv - 1].len()) }

    /// 부대/천부장/만부장 외곽 원과 진영 정보를 실제 병사 위치로 아래→위로 다시 계산한다 (병사 한 번 훑기)
    pub fn refit(&mut self, w: &World) {
        let nu = w.units.len();
        for lv in 0..3 { self.h[lv].clear(); self.fac[lv].clear(); }
        if nu == 0 { return; }
        for u in 0..nu {
            if w.unit_alive[u] == 0 { self.h[0].push((0.0, 0.0, -1.0)); continue; }   // 전멸한 부대
            let r = u * UNIT_SIZE..(u + 1) * UNIT_SIZE;
            let (mut mx, mut my, mut cnt) = (0.0, 0.0, 0.0f32);
            for i in r.clone() { if w.alive(i) { mx += w.sx[i]; my += w.sy[i]; cnt += 1.0; } }
            mx /= cnt; my /= cnt;
            let rad = r.filter(|&i| w.alive(i)).map(|i| (w.sx[i] - mx).hypot(w.sy[i] - my)).fold(0.0, f32::max);
            self.h[0].push((mx, my, rad + SOLDIER_R));
        }
        self.h[1] = self.h[0].chunks(10).map(enclose).collect();
        self.h[2] = self.h[1].chunks(10).map(enclose).collect();
        self.fac[0] = w.units.iter().map(|u| Some(u.faction)).collect();
        for lv in 1..3 {
            self.fac[lv] = self.fac[lv - 1].chunks(10).map(|c| if c.iter().all(|f| *f == c[0]) { c[0] } else { None }).collect();
        }
    }

    /// 서로 적인 부대 쌍 중 외곽 원 간격이 margin 이하인 것을 모은다 (a < b). refit 이 먼저 불려 있어야 한다.
    /// 위에서부터 노드 쌍을 순회: 같은 편만 모인 노드는 건너뛰고, 원이 margin 안에서 안 닿으면 하위 전체를 건너뛴다.
    pub fn enemy_pairs(&mut self, margin: f32, out: &mut Vec<(u32, u32)>) {
        let top = self.h[2].len();
        self.stack.clear();
        for a in (0..top).rev() {
            self.stack.push((1, 2, a as u32, 0));
            for b in (a + 1..top).rev() { self.stack.push((0, 2, a as u32, b as u32)); }
        }
        while let Some((kind, lv, a, b)) = self.stack.pop() {
            let (lv, a, b) = (lv as usize, a as usize, b as usize);
            if kind == 1 {
                if lv == 0 || self.fac[lv][a].is_some() { continue; } // 전부 같은 편이면 내부는 검사 불필요
                let kids: Vec<usize> = self.kids(lv, a).collect();
                for x in (0..kids.len()).rev() {
                    self.stack.push((1, (lv - 1) as u8, kids[x] as u32, 0));
                    for y in (x + 1..kids.len()).rev() { self.stack.push((0, (lv - 1) as u8, kids[x] as u32, kids[y] as u32)); }
                }
                continue;
            }
            if let (Some(fa), Some(fb)) = (self.fac[lv][a], self.fac[lv][b]) { if fa == fb { continue; } }
            let (ha, hb) = (self.h[lv][a], self.h[lv][b]);
            if ha.2 < 0.0 || hb.2 < 0.0 { continue; }   // 전멸한 쪽은 검사 대상이 아님
            if (ha.0 - hb.0).hypot(ha.1 - hb.1) >= ha.2 + hb.2 + margin { continue; }
            if lv == 0 { out.push((a as u32, b as u32)); continue; }
            for ca in self.kids(lv, a) { for cb in self.kids(lv, b) { self.stack.push((0, (lv - 1) as u8, ca as u32, cb as u32)); } }
        }
    }

    /// apply=true 면 겹친 쌍을 밀어내고, false 면 세기만 한다. 반환 = 겹친 적군 병사 쌍 수
    pub fn run(&mut self, w: &mut World, apply: bool) -> u64 {
        self.contacts = 0; self.unit_pairs = 0; self.pairs_checked = 0;
        if w.units.is_empty() { return 0; }
        self.refit(w);
        let mut pairs = std::mem::take(&mut self.pairs);
        pairs.clear();
        self.enemy_pairs(0.0, &mut pairs);
        let n = w.sx.len();
        if apply { self.pdx.clear(); self.pdx.resize(n, 0.0); self.pdy.clear(); self.pdy.resize(n, 0.0); }
        for &(a, b) in &pairs { self.leaf(w, a as usize, b as usize, apply); }
        self.pairs = pairs;
        if apply {   // 모인 변위를 한꺼번에 적용 (한 병사에게 여러 접촉이 몰려도 한 번에 밀리는 거리는 제한)
            let cap = 2.0 * SOLDIER_R;
            for i in 0..n {
                let (dx, dy) = (self.pdx[i], self.pdy[i]);
                if dx == 0.0 && dy == 0.0 { continue; }
                let m = dx.hypot(dy);
                let k = if m > cap { cap / m } else { 1.0 };
                w.sx[i] += dx * k; w.sy[i] += dy * k;
            }
        }
        self.contacts
    }

    /// 부대 i, j (서로 적) 의 병사 검사. 상대 원 안에 든 병사만 추려 비교한다.
    fn leaf(&mut self, w: &mut World, i: usize, j: usize, apply: bool) {
        self.unit_pairs += 1;
        let (hi, hj) = (self.h[0][i], self.h[0][j]);
        let (mut la, mut lb) = ([0u32; UNIT_SIZE], [0u32; UNIT_SIZE]);
        let (mut na, mut nb) = (0, 0);
        for s in 0..UNIT_SIZE {
            let (a, b) = (i * UNIT_SIZE + s, j * UNIT_SIZE + s);
            if w.alive(a) && (w.sx[a] - hj.0).hypot(w.sy[a] - hj.1) < hj.2 + SOLDIER_R { la[na] = a as u32; na += 1; }
            if w.alive(b) && (w.sx[b] - hi.0).hypot(w.sy[b] - hi.1) < hi.2 + SOLDIER_R { lb[nb] = b as u32; nb += 1; }
        }
        self.pairs_checked += 2 * UNIT_SIZE as u64;
        let (dmax, d2max) = (2.0 * SOLDIER_R, 4.0 * SOLDIER_R * SOLDIER_R);
        for p in 0..na {
            let a = la[p] as usize;
            for q in 0..nb {
                let b = lb[q] as usize;
                self.pairs_checked += 1;
                let (dx, dy) = (w.sx[b] - w.sx[a], w.sy[b] - w.sy[a]);
                let d2 = dx * dx + dy * dy;
                if d2 >= d2max { continue; }
                self.contacts += 1;
                if !apply { continue; }
                let d = d2.sqrt();
                let (ux, uy) = if d > 1e-4 { (dx / d, dy / d) } else { (1.0, 0.0) };
                let push = (dmax - d) * 0.5 * self.stiffness;
                self.pdx[a] -= ux * push; self.pdy[a] -= uy * push;
                self.pdx[b] += ux * push; self.pdy[b] += uy * push;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlaps_bruteforce(w: &World) -> u64 {
        let n = w.soldier_count();
        let d2max = 4.0 * SOLDIER_R * SOLDIER_R;
        let mut c = 0;
        for a in 0..n { for b in a + 1..n {
            let (ua, ub) = (a / UNIT_SIZE, b / UNIT_SIZE);
            if ua == ub || w.units[ua].faction == w.units[ub].faction { continue; }
            let (dx, dy) = (w.sx[b] - w.sx[a], w.sy[b] - w.sy[a]);
            if dx * dx + dy * dy < d2max { c += 1; }
        } }
        c
    }

    /// 겹친 적군 병사 쌍의 침투 깊이 합 (겹침 '개수'는 약간 겹쳐도 같아서 깊이로 비교)
    fn penetration(w: &World) -> f32 {
        let n = w.soldier_count();
        let mut sum = 0.0;
        for a in 0..n { for b in a + 1..n {
            let (ua, ub) = (a / UNIT_SIZE, b / UNIT_SIZE);
            if ua == ub || w.units[ua].faction == w.units[ub].faction { continue; }
            let d = (w.sx[b] - w.sx[a]).hypot(w.sy[b] - w.sy[a]);
            if d < 2.0 * SOLDIER_R { sum += 2.0 * SOLDIER_R - d; }
        } }
        sum
    }

    fn two_armies(n_units: usize) -> World {
        let mut w = World::new(1);
        w.spawn(n_units);
        w.roam = false;
        w.soldier_approach = false;   // 충돌 테스트는 접근 없이 슬롯 위치에서 본다
        w.attack = false;             // 공격으로 병사가 죽지 않게 (충돌 물리만 본다)
        for i in 0..n_units { w.set_faction(i, (i % 2) as u8); }
        w
    }

    #[test]
    fn detects_exactly_the_enemy_overlaps_found_by_brute_force() {
        let mut w = two_armies(4);
        // 서로 다른 편 부대를 겹치게 이동 (0↔1, 2↔3). 같은 편(0,2)끼리도 겹치게 해 두면 무시되는지 본다.
        for (a, b) in [(1usize, 0usize), (3, 2)] {
            let (ox, oy) = (w.sx[b * UNIT_SIZE] - w.sx[a * UNIT_SIZE] + 4.0, w.sy[b * UNIT_SIZE] - w.sy[a * UNIT_SIZE] + 2.0);
            for s in 0..UNIT_SIZE { w.sx[a * UNIT_SIZE + s] += ox; w.sy[a * UNIT_SIZE + s] += oy; }
        }
        for s in 0..UNIT_SIZE { w.sx[2 * UNIT_SIZE + s] = w.sx[s] + 0.5; w.sy[2 * UNIT_SIZE + s] = w.sy[s]; } // 아군 0↔2 겹침
        let truth = overlaps_bruteforce(&w);
        assert!(truth > 100, "테스트 전제: 적군 겹침이 충분해야 함 ({truth})");
        let mut c = SoldierCollider::default();
        assert_eq!(c.run(&mut w, false), truth);
    }

    /// 두 부대(0, 1)의 전열 가장자리가 겹치도록 부대 1을 이동 (실제 접전처럼 가장자리 접촉). 슬롯(목표)도 같이 옮길지 선택
    fn edge_contact(w: &mut World, move_targets: bool) {
        let dx = -(w.sx[UNIT_SIZE] - w.sx[0]) + 20.8;   // 방진 폭 19.8 → 부대 1 맨 앞 줄이 부대 0 맨 앞 줄보다 1.0 앞(통과 전)에서 맞닿음 → 전열 2줄 겹침
        for s in 0..UNIT_SIZE {
            w.sx[UNIT_SIZE + s] += dx;
            if move_targets { w.tx[UNIT_SIZE + s] += dx; }
        }
    }

    /// 낙오 병사 시나리오: 한 병사가 자기 군단(만부장 그룹 0)에서 천 단위로 멀리 떨어져 적 군단(그룹 1) 한가운데로 들어가 있다.
    /// 상위(천부장·만부장) 원이 이 병사까지 감싸므로 건너뛰기에 걸리지 않고, 전수 검사와 똑같이 잡혀야 한다.
    #[test]
    fn a_far_straggler_inside_enemy_lines_is_never_skipped() {
        let mut w = World::new(1);
        w.spawn(200);          // 만부장 그룹 2개 (부대 0~99 / 100~199), 서로 1000px 떨어져 있음
        w.roam = false;
        for i in 0..200 { w.set_faction(i, (i / 100) as u8); }
        let gap = w.sx[150 * UNIT_SIZE] - w.sx[0];
        assert!(gap > 500.0, "전제: 두 군단이 멀리 떨어져 있어야 함 ({gap})");
        // 부대 5의 병사 하나를 부대 150(적 군단) 병사 바로 옆으로 보냄: 자기 부대에서 1000px 넘게 떨어진 낙오
        let (a, b) = (5 * UNIT_SIZE + 7, 150 * UNIT_SIZE + 42);
        w.sx[a] = w.sx[b] + 0.3; w.sy[a] = w.sy[b] + 0.3;   // 이웃 병사(간격 2.2)와는 닿지 않게 대각선으로 살짝
        let truth = overlaps_bruteforce(&w);
        assert_eq!(truth, 1, "전제: 적군 겹침은 이 한 쌍뿐");
        let mut c = SoldierCollider::default();
        assert_eq!(c.run(&mut w, false), 1, "낙오 병사의 접촉을 놓침");
        // 밀어내기까지 적용하면 실제로 떨어져야 함
        for _ in 0..20 { c.run(&mut w, true); }
        assert!((w.sx[b] - w.sx[a]).hypot(w.sy[b] - w.sy[a]) >= 2.0 * SOLDIER_R * 0.99);
    }

    #[test]
    fn enemies_get_pushed_apart_but_allies_are_left_alone() {
        // 적군: 전열이 맞닿은 상태에서 반복 적용 → 겹침이 사라진다
        let mut w = two_armies(2);
        edge_contact(&mut w, true);
        let before = overlaps_bruteforce(&w);
        let mut c = SoldierCollider::default();
        for _ in 0..200 { c.run(&mut w, true); }
        let after = overlaps_bruteforce(&w);
        assert!(before >= 10 && after * 20 <= before, "적군 겹침 {before} → {after}");
        // 아군: 같은 편이면 아무것도 밀리지 않는다
        let mut w = two_armies(2);
        w.set_faction(1, 0);
        edge_contact(&mut w, true);
        let snapshot = (w.sx.clone(), w.sy.clone());
        for _ in 0..50 { c.run(&mut w, true); }
        assert_eq!((w.sx.clone(), w.sy.clone()), snapshot, "아군은 병사 충돌 대상이 아님");
        assert_eq!(c.contacts, 0);
    }

    #[test]
    fn world_update_applies_soldier_collision_and_can_be_switched_off() {
        // 슬롯(목표) 자체가 겹친 상태: 충돌을 끄면 침투가 그대로고, 켜면 매 프레임 밀려 침투가 크게 줄어든다
        let run = |on: bool| {
            let mut w = two_armies(2);
            w.soldier_collision = on;
            edge_contact(&mut w, true);
            let before = penetration(&w);
            for _ in 0..600 { w.update(1.0 / 60.0); }
            (before, penetration(&w))
        };
        let (b_on, a_on) = run(true);
        let (b_off, a_off) = run(false);
        assert!((b_on - b_off).abs() < 1e-4 && b_on > 5.0);
        assert!((a_off - b_off).abs() < 1e-3, "충돌 끔: 병사는 슬롯에 그대로 머물러 침투 유지 {b_off} → {a_off}");
        assert!(a_on * 3.0 <= b_on, "충돌 켬: 침투 깊이가 1/3 이하로 {b_on} → {a_on}");
    }
}
