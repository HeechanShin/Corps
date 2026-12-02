//! 자동 공격 범위와 타겟 설정 (공격·접근 이동은 아직 없음: 타겟만 정한다).
//!
//! 위계 4단계: 0=병사, 1=백부장(부대), 2=천부장 그룹, 3=만부장 그룹. 각 개체가 자기 범위(`*_range`)를 값으로 갖는다.
//! 규칙: 자기와 **같은 위계**의 적 중, 범위 안에 있는 것 가운데 **가장 가까운 하나**를 타겟으로 삼는다.
//! 거리 = 외곽 원 사이 간격 (중심 거리 − 두 반지름). 병사든 만부장 그룹이든 같은 기준.
//! 동률이면 번호가 작은 쪽. 매 프레임 처음부터 다시 정한다 (타겟 유지·이탈 규칙은 아직 없음).
//! 그룹은 소속이 전부 같은 진영일 때만 진영을 가진다 (섞인 그룹은 타겟도, 타겟이 되는 것도 아님).
use crate::collide::{SoldierCollider, H, SOLDIER_R};
use crate::formation::UNIT_SIZE;
use crate::world::{World, G1, G2, SPEED_G1, SPEED_G2, SPEED_UNIT};

/// 기본 자동공격 범위: 병사, 백부장, 천부장, 만부장
pub const DEFAULT_RANGE: [f32; 4] = [10.0, 40.0, 150.0, 500.0];
/// 병사 접근: 걷는 속도 / 달리는 속도(px/초)와, 슬롯에서 벗어날 수 있는 최대 거리 (월드 단위).
pub const SOLDIER_WALK_SPEED: f32 = 40.0;
pub const SOLDIER_RUN_SPEED: f32 = 120.0;
pub const SOLDIER_LEASH: f32 = 8.0;
pub const LEVEL_NAMES: [&str; 4] = ["병사", "백부장", "천부장", "만부장"];

#[derive(Default)]
pub struct Targets {
    /// 병사별 타겟(병사 번호), 없으면 -1
    pub soldier: Vec<i32>,
    /// 부대(백부장)별 / 천부장 그룹별 / 만부장 그룹별 타겟 (같은 위계의 번호), 없으면 -1
    pub unit: Vec<i32>,
    pub g1: Vec<i32>,
    pub g2: Vec<i32>,
    best: Vec<f32>,
    pairs: Vec<(u32, u32)>,
    stack: Vec<(usize, usize)>,
    /// 직전 프레임의 병사 비교 횟수 (비용 확인용)
    pub soldier_checks: u64,
}

/// 두 원의 간격 (겹치면 음수)
pub fn gap(a: H, b: H) -> f32 { (a.0 - b.0).hypot(a.1 - b.1) - a.2 - b.2 }

/// 같은 위계(lvl: 0=부대, 1=천부장, 2=만부장) 에서 e 의 범위 안 가장 가까운 적 노드.
/// 위에서부터 내려가며, 같은 편뿐이거나 간격이 (범위, 지금까지 최선) 보다 먼 노드는 통째로 건너뛴다
/// (노드 원은 후손 원을 모두 감싸므로 노드 간격은 후손 간격의 하한이다).
fn nearest_node(c: &SoldierCollider, stack: &mut Vec<(usize, usize)>, lvl: usize, e: usize, range: f32) -> Option<(usize, f32)> {
    let f = c.fac[lvl][e]?; // 섞인 그룹은 진영이 없음
    let me = c.h[lvl][e];
    if me.2 < 0.0 { return None; }   // 전멸한 개체는 타겟을 갖지 않음
    let mut best: Option<(f32, usize)> = None;
    stack.clear();
    stack.extend((0..c.h[2].len()).map(|k| (2usize, k)));
    while let Some((lv, k)) = stack.pop() {
        if c.h[lv][k].2 < 0.0 { continue; }   // 전멸한 노드는 후보가 아님
        match c.fac[lv][k] {
            Some(g) if g == f => continue,           // 전부 아군
            None if lv == lvl => continue,           // 대상 위계에서 섞인 그룹은 후보가 아님
            _ => {}
        }
        let g = gap(me, c.h[lv][k]);
        let limit = best.map_or(range, |b| b.0.min(range));
        if g > limit { continue; }
        if lv == lvl {
            if k != e && best.map_or(true, |b| g < b.0 || (g == b.0 && k < b.1)) { best = Some((g, k)); }
            continue;
        }
        for ck in k * 10..((k + 1) * 10).min(c.h[lv - 1].len()) { stack.push((lv - 1, ck)); }
    }
    best.map(|b| (b.1, b.0))
}

/// 타겟 유지 판정: 같은 위계의 적(진영이 하나로 통일된 그룹)이고 외곽 원 간격이 limit 이내인가
fn retain_ok(c: &SoldierCollider, lvl: usize, e: usize, p: usize, limit: f32) -> bool {
    if p >= c.h[lvl].len() || p == e || c.h[lvl][e].2 < 0.0 || c.h[lvl][p].2 < 0.0 { return false; }
    match (c.fac[lvl][e], c.fac[lvl][p]) { (Some(f), Some(g)) if f != g => gap(c.h[lvl][e], c.h[lvl][p]) <= limit, _ => false }
}

impl World {
    /// 위계별 개체의 자동공격 범위를 바꾼다 (level 0=병사, 1=백부장, 2=천부장, 3=만부장)
    pub fn set_range(&mut self, level: usize, idx: usize, r: f32) {
        let v = match level { 0 => &mut self.soldier_range, 1 => &mut self.unit_range, 2 => &mut self.g1_range, _ => &mut self.g2_range };
        if idx >= v.len() { v.resize(idx + 1, self.default_range[level.min(3)]); }
        v[idx] = r;
        if level == 0 { self.soldier_range_max = self.soldier_range_max.max(r); }
    }

    /// 위계 전체의 기본 범위를 바꾼다 (기존 개체 전부 + 앞으로 생길 개체)
    pub fn set_default_range(&mut self, level: usize, r: f32) {
        let level = level.min(3);
        self.default_range[level] = r;
        let v = match level { 0 => &mut self.soldier_range, 1 => &mut self.unit_range, 2 => &mut self.g1_range, _ => &mut self.g2_range };
        v.iter_mut().for_each(|x| *x = r);
        if level == 0 { self.soldier_range_max = r; }
    }

    pub fn range_of(&self, level: usize, idx: usize) -> f32 {
        let v = match level { 0 => &self.soldier_range, 1 => &self.unit_range, 2 => &self.g1_range, _ => &self.g2_range };
        v.get(idx).copied().unwrap_or(self.default_range[level.min(3)])
    }

    /// 타겟 번호 (없으면 None). level 0=병사(병사 번호), 1=백부장(부대 번호), 2=천부장 그룹, 3=만부장 그룹
    pub fn target(&self, level: usize, idx: usize) -> Option<usize> {
        let v = match level { 0 => &self.targets.soldier, 1 => &self.targets.unit, 2 => &self.targets.g1, _ => &self.targets.g2 };
        v.get(idx).and_then(|t| if *t >= 0 { Some(*t as usize) } else { None })
    }

    /// 외곽 원을 새로 계산하고 모든 위계의 타겟을 다시 정한다
    pub fn update_targets(&mut self) { self.update_targets_with(false); }

    /// reuse_hulls=true 면 직전 충돌 단계에서 계산한 외곽 원을 그대로 쓴다
    pub(crate) fn update_targets_with(&mut self, reuse_hulls: bool) {
        if self.units.is_empty() { return; }
        let mut c = std::mem::take(&mut self.collider);
        let mut t = std::mem::take(&mut self.targets);
        if !reuse_hulls || c.h[0].len() != self.units.len() { c.refit(self); }

        let (n, nu) = (self.soldier_count(), self.units.len());
        for (v, len, lvl) in [(&mut self.unit_range, nu, 1usize), (&mut self.g1_range, c.h[1].len(), 2), (&mut self.g2_range, c.h[2].len(), 3)] {
            if v.len() != len { v.resize(len, self.default_range[lvl]); }
        }

        // 그룹 위계 (백부장 / 천부장 / 만부장): 같은 위계의 가장 가까운 적 노드. 이전 타겟은 해제 범위 안이면 유지
        let (rel, margin) = (self.release_factor, self.switch_margin);
        for lvl in 0..3 {
            let (len, ranges) = (c.h[lvl].len(), match lvl { 0 => &self.unit_range, 1 => &self.g1_range, _ => &self.g2_range });
            let out = match lvl { 0 => &mut t.unit, 1 => &mut t.g1, _ => &mut t.g2 };
            let prev = std::mem::take(out);
            for e in 0..len {
                let found = nearest_node(&c, &mut t.stack, lvl, e, ranges[e]);
                let mut chosen = found.map_or(-1, |(k, _)| k as i32);
                if rel > 0.0 {
                    if let Some(&p) = prev.get(e) {
                        if p >= 0 && retain_ok(&c, lvl, e, p as usize, ranges[e] * rel) {
                            let gp = gap(c.h[lvl][e], c.h[lvl][p as usize]);
                            // 새로 찾은 적이 현재 타겟보다 (범위×margin) 넘게 가까울 때만 갈아탐
                            let switch = found.map_or(false, |(k, g)| k as i32 != p && g + margin * ranges[e] < gp);
                            if !switch { chosen = p; }
                        }
                    }
                }
                out.push(chosen);
            }
        }

        // 병사: 서로 적인 부대 쌍(원 간격 ≤ 병사 최대 범위)에서 상대 원 근처 병사만 추려 비교
        let prev_soldier = std::mem::take(&mut t.soldier);
        t.soldier.resize(n, -1);
        t.best.clear(); t.best.resize(n, f32::INFINITY);
        t.soldier_checks = 0;
        let any_cmd = self.units.iter().any(|u| u.attack_cmd);
        let rmax = if any_cmd { self.soldier_range_max.max(self.cmd_range) } else { self.soldier_range_max };
        // 병사의 실제 타겟 범위: 공격 명령 중인 부대의 병사는 cmd_range 로 넓어진다 (전원 교전)
        let eff = |w: &World, a: usize| if w.units[a / UNIT_SIZE].attack_cmd { w.soldier_range[a].max(w.cmd_range) } else { w.soldier_range[a] };
        let mut pairs = std::mem::take(&mut t.pairs);
        pairs.clear();
        c.enemy_pairs(rmax, &mut pairs);
        let (mut la, mut lb) = ([0u32; UNIT_SIZE], [0u32; UNIT_SIZE]);
        let reach2 = (rmax + 2.0 * SOLDIER_R) * (rmax + 2.0 * SOLDIER_R);
        for &(i, j) in &pairs {
            let (i, j) = (i as usize, j as usize);
            let (hi, hj) = (c.h[0][i], c.h[0][j]);
            let (mut na, mut nb) = (0, 0);
            for s in 0..UNIT_SIZE {
                let (a, b) = (i * UNIT_SIZE + s, j * UNIT_SIZE + s);
                if self.alive(a) && (self.sx[a] - hj.0).hypot(self.sy[a] - hj.1) < hj.2 + rmax + SOLDIER_R { la[na] = a as u32; na += 1; }
                if self.alive(b) && (self.sx[b] - hi.0).hypot(self.sy[b] - hi.1) < hi.2 + rmax + SOLDIER_R { lb[nb] = b as u32; nb += 1; }
            }
            t.soldier_checks += 2 * UNIT_SIZE as u64;
            for p in 0..na {
                let a = la[p] as usize;
                for q in 0..nb {
                    let b = lb[q] as usize;
                    t.soldier_checks += 1;
                    let (dx, dy) = (self.sx[b] - self.sx[a], self.sy[b] - self.sy[a]);
                    let d2 = dx * dx + dy * dy;
                    if d2 > reach2 { continue; }
                    let g = d2.sqrt() - 2.0 * SOLDIER_R;       // 병사 원 사이 간격
                    if g <= eff(self, a) && (d2 < t.best[a] || (d2 == t.best[a] && (b as i32) < t.soldier[a])) { t.best[a] = d2; t.soldier[a] = b as i32; }
                    if g <= eff(self, b) && (d2 < t.best[b] || (d2 == t.best[b] && (a as i32) < t.soldier[b])) { t.best[b] = d2; t.soldier[b] = a as i32; }
                }
            }
        }
        // 타겟 유지: 이전 타겟이 아직 적이고 해제 범위(범위×release_factor) 안이면 유지.
        // 새로 찾은 적이 (범위×switch_margin) 넘게 더 가까울 때만 갈아탐
        if rel > 0.0 && prev_soldier.len() == n {
            for a in 0..n {
                let p = prev_soldier[a];
                if p < 0 || p as usize >= n || p == t.soldier[a] { continue; }
                let b = p as usize;
                if self.units[a / UNIT_SIZE].faction == self.units[b / UNIT_SIZE].faction { continue; }
                if !self.alive(a) || !self.alive(b) { continue; }   // 죽은 병사는 타겟이 되지도, 유지되지도 않음
                let (dx, dy) = (self.sx[b] - self.sx[a], self.sy[b] - self.sy[a]);
                let g = (dx * dx + dy * dy).sqrt() - 2.0 * SOLDIER_R;
                let ra = eff(self, a);
                if g > ra * rel { continue; }
                let new = t.soldier[a];
                if new >= 0 && t.best[a].sqrt() - 2.0 * SOLDIER_R + margin * ra < g { continue; }
                t.soldier[a] = p;
            }
        }
        if self.death { for a in 0..n { if self.hp[a] <= 0.0 { t.soldier[a] = -1; } } }   // 죽은 병사는 타겟을 갖지 않음
        t.pairs = pairs;
        self.collider = c;
        self.targets = t;
    }

    /// 자동 접근: 타겟이 있는 개체가 그 타겟 쪽으로 걸어간다 (공격은 아직 없음).
    /// 멈추는 기준 = 두 개체의 **하위 단위(앞줄)** 가 서로 맞닿을 때: 만부장은 천부장 그룹끼리, 천부장은 부대끼리, 부대는 자기 원끼리.
    /// (상위 원은 모서리까지 감싸 실제 전열보다 훨씬 먼저 닿으므로, 그 원으로 멈추면 하위 단계가 시작되지 못한다)
    /// 위계별 속도는 자유 이동과 같다: 만부장 25 < 천부장 50 < 백부장 80 (px/초). 큰 단위부터 처리해, 그룹이 통째로 이동한 위에 하위 단위가 더 움직인다.
    pub(crate) fn approach(&mut self, dt: f32) {
        let nu = self.units.len();
        if self.collider.h[0].len() != nu { return; }
        for lvl in (0..3).rev() {
            let (size, speed) = match lvl { 0 => (1, SPEED_UNIT), 1 => (G1, SPEED_G1), _ => (G2, SPEED_G2) };
            for e in 0..self.collider.h[lvl].len() {
                let t = match lvl { 0 => self.targets.unit.get(e), 1 => self.targets.g1.get(e), _ => self.targets.g2.get(e) };
                let Some(&t) = t else { continue };
                if t < 0 || t as usize >= self.collider.h[lvl].len() { continue; }
                let t = t as usize;
                let h = &self.collider.h;
                if h[lvl][e].2 < 0.0 || h[lvl][t].2 < 0.0 { continue; }
                // 앞줄 간격: 하위 단위 쌍 중 가장 가까운 간격 (부대는 자기 원 간격)
                let g = if lvl == 0 { gap(h[0][e], h[0][t]) } else {
                    let (ch, n) = (&h[lvl - 1], h[lvl - 1].len());
                    let mut best = f32::INFINITY;
                    for a in e * 10..((e + 1) * 10).min(n) { for b in t * 10..((t + 1) * 10).min(n) { if ch[a].2 >= 0.0 && ch[b].2 >= 0.0 { best = best.min(gap(ch[a], ch[b])); } } }
                    best
                };
                let (he, ht) = (h[lvl][e], h[lvl][t]);
                let (dx, dy) = (ht.0 - he.0, ht.1 - he.1);
                let d = dx.hypot(dy);
                if g <= 0.0 || d < 1e-3 { continue; }          // 앞줄이 이미 맞닿음
                let step = (speed * dt).min(g);
                self.shift_units(e * size, ((e + 1) * size).min(nu), dx / d * step, dy / d * step, false);
            }
        }
    }

    /// 병사 자동 접근 (기본 켜짐, **걷는** 속도): 타겟 병사가 있는 병사의 접근 오프셋(슬롯에서 타겟 쪽으로 옮긴 만큼)을
    /// 걷는 속도로 키워 가고(최대 SOLDIER_LEASH), follow 가 슬롯+오프셋을 쫓아 걸어간다.
    /// `soldier_run` 이 켜지면 달리는 속도로 키운다. 타겟이 없으면 같은 속도로 오프셋을 0 으로 줄여 슬롯으로 복귀.
    /// 병사 원이 맞닿으면 오프셋을 더 키우지 않는다. 공격은 별개(combat).
    pub(crate) fn approach_soldiers(&mut self, dt: f32) {
        let n = self.soldier_count();
        if self.targets.soldier.len() != n || self.apx.len() != n { return; }
        let step = (if self.soldier_run { SOLDIER_RUN_SPEED } else { SOLDIER_WALK_SPEED }) * dt;
        for a in 0..n {
            if !self.alive(a) { continue; }
            let (mut ox, mut oy) = (self.apx[a], self.apy[a]);
            let mut t = self.targets.soldier[a];
            if t >= 0 && !self.alive(t as usize) { t = -1; }   // 타겟이 이미 죽었으면 없는 것으로
            // 슬롯에서 벗어날 수 있는 최대 거리: 알아챈 적(타겟 범위 안)에게는 항상 닿을 수 있어야 한다 → max(기본 8, 범위 − 공격 거리).
            // (범위가 이탈 한계+공격 거리보다 크면, 알아챘는데도 닿지 못해 양쪽이 서로를 보고 멈춰 서는 교착이 생긴다)
            let leash = if self.units[a / UNIT_SIZE].attack_cmd { self.cmd_leash.max(SOLDIER_LEASH) } else { SOLDIER_LEASH.max(self.soldier_range[a] - self.range_of_soldier(a)) };
            if t >= 0 {
                let b = t as usize;
                let (dx, dy) = (self.sx[b] - self.sx[a], self.sy[b] - self.sy[a]);
                let d = dx.hypot(dy);
                let len = ox.hypot(oy);
                let stand_off = if self.is_ranged(a) { 0.85 * self.range_of_soldier(a) } else { 0.0 };   // 궁병은 사거리 안에 들어오면 멈춰 서서 쏜다
                if len > leash {                                                // 한계를 넘은 오프셋(공격 명령이 끝난 직후 등)은 한계까지 부드럽게 줄임
                    let k = (step / len).min(1.0); ox -= ox * k; oy -= oy * k;
                } else if d - 2.0 * SOLDIER_R > stand_off && d > 1e-4 {        // 아직 공격 거리(근접은 접촉, 원거리는 사거리의 85%)에 못 들어왔으면 타겟 쪽으로
                    ox += dx / d * step; oy += dy / d * step;
                    let len = ox.hypot(oy);
                    if len > leash { ox *= leash / len; oy *= leash / len; }
                }
            } else {
                let len = ox.hypot(oy);
                if len > 0.0 { let k = (step / len).min(1.0); ox -= ox * k; oy -= oy * k; }   // 슬롯으로 복귀
            }
            self.apx[a] = ox; self.apy[a] = oy;
        }
    }

    /// 디버그 표시용: 위계 level(1=백부장 2=천부장 3=만부장)에서 타겟이 있는 개체의 [x0,y0,x1,y1, ...] (외곽 원 중심 → 타겟 원 중심).
    /// level 0 = 병사: 병사 위치 → 타겟 병사 위치 (최대 20,000개까지만)
    pub fn target_lines(&self, level: usize) -> Vec<f32> {
        if level == 0 {
            let mut out = Vec::new();
            for (a, &t) in self.targets.soldier.iter().enumerate() {
                if t >= 0 && out.len() < 80_000 { out.extend_from_slice(&[self.sx[a], self.sy[a], self.sx[t as usize], self.sy[t as usize]]); }
            }
            return out;
        }
        let (v, h) = match level {
            1 => (&self.targets.unit, &self.collider.h[0]),
            2 => (&self.targets.g1, &self.collider.h[1]),
            _ => (&self.targets.g2, &self.collider.h[2]),
        };
        let mut out = Vec::new();
        for (e, &t) in v.iter().enumerate() {
            if t >= 0 && e < h.len() && (t as usize) < h.len() { out.extend_from_slice(&[h[e].0, h[e].1, h[t as usize].0, h[t as usize].1]); }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 병사 개별 위치를 직접 지정할 수 있는 2부대(진영 0/1) 월드. 나머지 병사는 멀리 흩어 둔다.
    fn duel() -> World {
        let mut w = World::new(1);
        w.spawn(2); w.roam = false; w.soldier_collision = false; w.release_factor = 0.0;   // 유지 끔: 순수 '가장 가까운 적'
        w.set_faction(0, 0); w.set_faction(1, 1);
        for i in 0..100 { w.sx[i] = 1000.0 + i as f32; w.sy[i] = 0.0; w.sx[100 + i] = -1000.0 - i as f32; w.sy[100 + i] = 0.0; }
        w
    }

    #[test]
    fn soldier_targets_the_nearest_enemy_inside_its_range() {
        let mut w = duel();
        let (a, ally) = (3, 4);                        // 부대 0 (진영 0)
        let (b_far, b_mid, b_near) = (100, 101, 102);  // 부대 1 (진영 1)
        w.sx[a] = 0.0; w.sy[a] = 0.0;
        w.sx[ally] = 2.0; w.sy[ally] = 0.0;            // 아군: 가까워도 대상이 아님
        w.sx[b_far] = 15.0; w.sy[b_far] = 0.0;         // 거리 15 → 간격 13.2 (범위 10 밖)
        w.sx[b_mid] = -11.0; w.sy[b_mid] = 0.0;        // 거리 11 → 간격 9.2 (범위 안)
        w.sx[b_near] = 0.0; w.sy[b_near] = 5.0;        // 거리 5  → 간격 3.2 (가장 가까움)
        w.update_targets();
        assert_eq!(w.target(0, a), Some(b_near), "범위 안 적 중 가장 가까운 병사");
        assert_ne!(w.target(0, a), Some(ally));
        // 범위를 줄이면 아무도 안 들어옴, 늘려도 가장 가까운 쪽 (먼 쪽으로 바뀌지 않음)
        w.set_range(0, a, 3.0); w.update_targets();
        assert_eq!(w.target(0, a), None, "간격 3.2 > 범위 3.0");
        w.set_range(0, a, 3.3); w.update_targets();
        assert_eq!(w.target(0, a), Some(b_near));
        w.set_range(0, a, 30.0); w.update_targets();
        assert_eq!(w.target(0, a), Some(b_near), "범위가 넓어도 가장 가까운 적");
        // 반대쪽: b_far 는 범위(10) 안에 적이 없으므로 타겟 없음, b_near·b_mid 는 a 를 본다
        assert_eq!(w.target(0, b_far), None);
        assert_eq!(w.target(0, b_near), Some(a));
        assert_eq!(w.target(0, b_mid), Some(a));
        // 아군(ally)의 타겟은 적 병사: b_near (거리 5.39) 가 가장 가까움
        assert_eq!(w.target(0, ally), Some(b_near));
    }

    #[test]
    fn each_soldier_has_its_own_range() {
        let mut w = duel();
        w.sx[0] = 0.0; w.sy[0] = 0.0; w.sx[1] = 0.0; w.sy[1] = 0.0;   // 같은 자리의 두 아군
        w.sx[100] = 8.0; w.sy[100] = 0.0;                              // 적: 간격 6.2
        w.set_range(0, 0, 5.0);
        w.set_range(0, 1, 7.0);
        w.update_targets();
        assert_eq!(w.target(0, 0), None, "범위 5 < 간격 6.2");
        assert_eq!(w.target(0, 1), Some(100), "범위 7 ≥ 간격 6.2");
    }

    /// 부대(백부장) 두 진영 + 아군 하나. 외곽 원 간격으로 범위를 판정하는지, 가장 가까운 적을 고르는지
    #[test]
    fn unit_level_targets_nearest_enemy_unit_by_circle_gap() {
        let mut w = World::new(1);
        w.spawn(4); w.roam = false; w.soldier_collision = false; w.release_factor = 0.0;
        for (u, f) in [(0, 0), (1, 1), (2, 1), (3, 0)] { w.set_faction(u, f); }
        // 부대 0 은 원점. 적 1 은 x=100, 적 2 는 x=−60 (더 가까움), 아군 3 은 x=20 (가장 가깝지만 아군)
        for (u, x) in [(0, 0.0f32), (1, 100.0), (2, -60.0), (3, 20.0)] {
            let (cx, cy) = (w.sx[u * 100], w.sy[u * 100]);
            for i in u * 100..(u + 1) * 100 { w.sx[i] += x - cx - 9.9; w.sy[i] += -cy; }   // 방진 중심이 x 가 되도록
        }
        w.update_targets();
        let c = &w.collider;
        let g2 = gap(c.h[0][0], c.h[0][2]);
        let g1 = gap(c.h[0][0], c.h[0][1]);
        assert!(g2 < g1 && g2 > 0.0);
        w.set_range(1, 0, g2 + 1.0); w.update_targets();
        assert_eq!(w.target(1, 0), Some(2), "범위 안에 든 가장 가까운 적 부대");
        w.set_range(1, 0, g2 - 1.0); w.update_targets();
        assert_eq!(w.target(1, 0), None, "범위 밖");
        w.set_range(1, 0, g1 + 50.0); w.update_targets();
        assert_eq!(w.target(1, 0), Some(2), "범위에 둘 다 들어와도 더 가까운 쪽");
        assert_ne!(w.target(1, 0), Some(3), "아군은 타겟이 아님");
    }

    /// 만부장 그룹끼리: 군단(만 단위 진영) 두 개가 범위 안으로 들어오면 서로를 타겟으로 삼고, 섞인 그룹은 제외
    #[test]
    fn corps_level_targets_and_mixed_groups_are_excluded() {
        let mut w = World::new(1);
        w.spawn(200); w.roam = false; w.soldier_collision = false; w.release_factor = 0.0;
        for i in 0..200 { w.set_faction(i, (i / 100) as u8); }
        w.shift_units(100, 200, 1500.0, 0.0, true);   // 두 군단을 확실히 떼어 놓음 (초기 배치에서는 외곽 원이 겹쳐 있음)
        w.update_targets();
        let d = gap(w.collider.h[2][0], w.collider.h[2][1]);
        assert!(d > 0.0, "전제: 두 군단은 떨어져 있음 ({d})");
        w.set_range(3, 0, d - 1.0); w.set_range(3, 1, d + 1.0);
        w.update_targets();
        assert_eq!(w.target(3, 0), None, "군단 0 은 범위가 모자람");
        assert_eq!(w.target(3, 1), Some(0), "군단 1 은 범위 안: 군단 0 을 타겟");
        // 군단 0 안에 다른 편 부대가 하나라도 섞이면 그 군단은 진영이 없다 → 만 위계 타겟 없음
        w.set_faction(5, 1);
        w.update_targets();
        assert_eq!(w.target(3, 0), None);
        assert_eq!(w.target(3, 1), None, "섞인 군단은 타겟이 되지도 않음");
    }

    /// 타겟 유지(병사): 해제 범위(범위×1.5) 안에서는 유지, 밖이면 해제. 훨씬 가까운 적이 생기면 갈아탐
    #[test]
    fn soldier_target_is_retained_until_release_range_and_switches_only_to_clearly_closer_enemy() {
        let mut w = duel();
        w.release_factor = 1.5; w.switch_margin = 0.25;          // 범위 10 → 해제 범위 15, 갈아타기 여유 2.5
        let (a, b, c) = (3, 100, 101);
        w.sx[a] = 0.0; w.sy[a] = 0.0;
        w.sx[b] = 3.2 + 1.8; w.sy[b] = 0.0;                      // b: 간격 3.2
        w.update_targets();
        assert_eq!(w.target(0, a), Some(b));
        // b 가 멀어져 간격 12 (범위 10 밖, 해제 범위 15 안): 유지
        w.sx[b] = 12.0 + 1.8;
        w.update_targets();
        assert_eq!(w.target(0, a), Some(b), "범위를 조금 벗어나도 해제 범위 안이면 유지");
        // 유지를 끄면 그 자리에서 해제 (기존 동작)
        w.release_factor = 0.0; w.update_targets();
        assert_eq!(w.target(0, a), None);
        w.release_factor = 1.5;
        // 해제 범위 밖(간격 20): 해제 → 이후 범위 안으로 들어와도 새로 '가장 가까운 적'을 고름
        w.sx[b] = 20.0 + 1.8; w.update_targets();
        assert_eq!(w.target(0, a), None);
        // 갈아타기: b 를 간격 5로 잡은 뒤 c 가 간격 4.0 (1.0 만 가까움 < 2.5) → 유지, c 가 간격 1.0 (4.0 가까움 > 2.5) → 갈아탐
        w.sx[b] = 5.0 + 1.8; w.sy[b] = 0.0; w.update_targets();
        assert_eq!(w.target(0, a), Some(b));
        w.sx[c] = 0.0; w.sy[c] = 4.0 + 1.8; w.update_targets();
        assert_eq!(w.target(0, a), Some(b), "조금 더 가까운 정도로는 갈아타지 않음");
        w.sy[c] = 1.0 + 1.8; w.update_targets();
        assert_eq!(w.target(0, a), Some(c), "확연히 가까운 적이 생기면 갈아탐");
    }

    /// 타겟 유지(그룹): 군단이 범위를 조금 벗어나도 해제 범위 안이면 유지
    #[test]
    fn group_target_is_retained_between_range_and_release_range() {
        let mut w = World::new(1);
        w.spawn(200); w.roam = false; w.soldier_collision = false;
        for i in 0..200 { w.set_faction(i, (i / 100) as u8); }
        w.shift_units(100, 200, 1500.0, 0.0, true);
        w.update_targets();
        let d = gap(w.collider.h[2][0], w.collider.h[2][1]);
        w.set_range(3, 0, d + 5.0);                              // 군단 0 의 범위: 간격보다 5 큼 → 타겟 있음
        w.update_targets();
        assert_eq!(w.target(3, 0), Some(1));
        w.shift_units(100, 200, 0.3 * (d + 5.0), 0.0, true);     // 간격이 범위의 30% 더 멀어짐: 범위 밖, 해제 범위(×1.5) 안
        w.update_targets();
        assert_eq!(w.target(3, 0), Some(1), "유지");
        w.shift_units(100, 200, 0.5 * (d + 5.0), 0.0, true);     // 해제 범위 밖
        w.update_targets();
        assert_eq!(w.target(3, 0), None, "해제");
    }

    /// 병사 접근: 기본 켜짐(걷기), 달리기는 기본 꺼짐. 슬롯에서 LEASH 까지만 나가고, 타겟을 잃으면 복귀
    #[test]
    fn soldier_approach_is_on_by_default_walks_and_is_leashed() {
        let w0 = World::new(1);
        assert!(w0.soldier_approach, "병사 접근은 기본 켜짐");
        assert!(!w0.soldier_run && !w0.auto_approach, "달리기와 그룹 접근은 기본 꺼짐");
        // 병사 a(부대 0) 와 b(부대 1)가 서로 타겟 범위 안: 거리 9 → 간격 7.2 ≤ 10. 슬롯 = 현재 위치
        let run = |approach: bool| {
            let mut w = duel();
            w.sx[3] = 0.0; w.sy[3] = 0.0; w.sx[100] = 9.0; w.sy[100] = 0.0;
            for i in 0..200 { w.tx[i] = w.sx[i]; w.ty[i] = w.sy[i]; }
            w.soldier_approach = approach; w.soldier_collision = true;
            for _ in 0..180 { w.update(1.0 / 60.0); }
            ((w.sx[100] - w.sx[3]).hypot(w.sy[100] - w.sy[3]), w.target(0, 3))
        };
        let (d_off, t_off) = run(false);
        let (d_on, _) = run(true);
        assert_eq!(t_off, Some(100), "전제: 서로 타겟이 정해져 있음");
        assert!((d_off - 9.0).abs() < 0.01, "꺼짐: 타겟이 있어도 움직이지 않음 ({d_off})");
        assert!(d_on < 2.4 && d_on > 1.6, "켜짐: 병사 원이 맞닿을 때까지 걸어가 멈춤 ({d_on})");
        // 슬롯 이탈 한계: a 만 b 를 타겟으로 잡고(b 는 범위 3) 멀리 있는 b 쪽으로 걸어가도 슬롯에서 LEASH 까지만 나간다
        let mut w = duel();
        w.sx[3] = 0.0; w.sy[3] = 0.0; w.sx[100] = 25.0; w.sy[100] = 0.0;
        for i in 0..200 { w.tx[i] = w.sx[i]; w.ty[i] = w.sy[i]; }
        w.set_range(0, 3, 30.0); w.set_range(0, 100, 3.0);
        for _ in 0..360 { w.update(1.0 / 60.0); }
        let out = (w.sx[3] - w.tx[3]).hypot(w.sy[3] - w.ty[3]);
        // 이탈 한계 = max(8, 범위 30 − 공격 거리 2) = 28: 알아챈 적(간격 23.2)에게는 닿을 때까지 걸어간다 → 약 21 나가서 공격 거리 안
        assert!(out > 15.0 && out <= 28.0 + 0.05, "슬롯에서 나간 거리 {out} (한계 28)");
        let gap_ab = (w.sx[100] - w.sx[3]).hypot(w.sy[100] - w.sy[3]) - 1.8;
        assert!(gap_ab <= w.attack_range + 0.3, "알아챈 적에게 공격 거리까지 접근 (간격 {gap_ab})");   // 닿고 나면 b(범위 3)도 a 를 타겟으로 잡는다
        // 타겟이 사라지면(적이 멀어지면) 다시 슬롯으로 돌아온다
        w.sx[100] = 500.0; w.tx[100] = 500.0;   // 슬롯도 같이 (안 그러면 슬롯으로 되돌아옴)
        for _ in 0..240 { w.update(1.0 / 60.0); }
        let back = (w.sx[3] - w.tx[3]).hypot(w.sy[3] - w.ty[3]);
        assert!(back < 0.5, "타겟을 잃으면 슬롯으로 복귀 ({back})");
    }

    /// 걷기 vs 달리기: 접근 오프셋이 자라는 속도가 걷기 40 / 달리기 120 px/s
    #[test]
    fn walking_is_slow_and_running_is_fast_and_off_by_default() {
        let offset_after = |run: bool, secs: f32| {
            let mut w = duel();
            w.sx[3] = 0.0; w.sy[3] = 0.0; w.sx[100] = 25.0; w.sy[100] = 0.0;
            for i in 0..200 { w.tx[i] = w.sx[i]; w.ty[i] = w.sy[i]; }
            w.set_range(0, 3, 30.0); w.set_range(0, 100, 3.0);   // a 만 b 를 본다
            w.soldier_run = run; w.soldier_collision = false;
            w.target_interval = 1;   // 타겟을 매 프레임 갱신 (기본은 6프레임마다)
            for _ in 0..(secs * 60.0) as usize { w.update(1.0 / 60.0); }
            w.apx[3]
        };
        let (walk, run) = (offset_after(false, 0.1), offset_after(true, 0.1));
        // 첫 프레임은 타겟이 정해지기 전이라 접근 5걸음: 걷기 5×(40/60)=3.3, 달리기는 5×2.0=10 → 한계 8
        assert!(walk > 0.5 && walk < 4.0 + 0.1, "0.1초 걷기 오프셋 {walk}");
        assert!(run > walk * 2.0, "달리기가 훨씬 빠름: 걷기 {walk} / 달리기 {run}");
        assert!(offset_after(true, 0.5) <= 28.0 + 1e-4 && offset_after(false, 0.5) <= 28.0 + 1e-4);   // 이탈 한계 max(8, 30−2)
    }

    /// 자동 접근: 두 군단이 서로를 타겟으로 잡고 다가가서 외곽 원이 맞닿으면 멈춘다. 꺼 두면 움직이지 않는다
    #[test]
    fn armies_approach_each_other_until_hulls_touch_and_only_when_enabled() {
        let build = |auto: bool| {
            let mut w = World::new(1);
            w.spawn(200); w.roam = false;
            for i in 0..200 { w.set_faction(i, (i / 100) as u8); }
            w.shift_units(100, 200, 1500.0, 0.0, true);
            w.update_targets();
            let g0 = gap(w.collider.h[2][0], w.collider.h[2][1]);
            w.shift_units(100, 200, 300.0 - g0, 0.0, true);   // 만부장 원 간격 300 (기본 범위 500 안)
            w.auto_approach = auto;
            w.attack = false;          // 이 테스트는 접근만 본다 (공격으로 병사가 죽어 접촉이 사라지지 않게)
            w
        };
        let gap2 = |w: &World| gap(w.collider.h[2][0], w.collider.h[2][1]);
        let (mut off, mut on) = (build(false), build(true));
        for w in [&mut off, &mut on] { w.update_targets(); }
        let start = gap2(&on);
        assert!(start > 250.0 && start < 350.0 && on.target(3, 0) == Some(1), "전제: 서로 타겟 {start}");
        for _ in 0..(60 * 60) { off.update(1.0 / 60.0); on.update(1.0 / 60.0); }
        off.update_targets(); on.update_targets();
        assert!((gap2(&off) - start).abs() < 5.0, "접근을 끄면 군단이 움직이지 않음 ({} → {})", start, gap2(&off));
        assert!(gap2(&on) < 0.0, "접근을 켜면 60초 안에 군단이 맞붙음 ({start} → {})", gap2(&on));
        // 하위 단계(천부장 → 부대 → 병사)까지 이어져 병사 타겟과 병사 충돌이 생김
        let cnt = |v: &Vec<i32>| v.iter().filter(|t| **t >= 0).count();
        assert!(cnt(&on.targets.g1) > 0 && cnt(&on.targets.unit) > 0, "하위 위계 타겟 천 {} / 백 {}", cnt(&on.targets.g1), cnt(&on.targets.unit));
        assert!(cnt(&on.targets.soldier) > 0 && on.collider.contacts > 0, "병사 타겟 {} / 병사 충돌 {}", cnt(&on.targets.soldier), on.collider.contacts);
    }

    /// 정답 비교: 전수 검사(O(n²)) 구현과 모든 위계의 타겟이 같아야 한다 (개체별 무작위 범위, 섞인 진영)
    #[test]
    fn matches_brute_force_on_all_levels() {
        let mut w = World::new(7);
        w.spawn(300); w.roam = false; w.soldier_collision = false; w.release_factor = 0.0;
        // 만부장 그룹 0·1 은 한 편으로 통일(군단), 그룹 2 는 천부장 단위로 섞음 → 만 위계에서는 0·1 만 진영을 가짐
        for i in 0..300 { w.set_faction(i, if i < 100 { 0 } else if i < 200 { 1 } else { ((i / 10) % 2) as u8 }); }
        // 부대를 가깝게 모아 접촉이 많게 함
        let mut r: u32 = 99;
        let mut rnd = move || { r ^= r << 13; r ^= r >> 17; r ^= r << 5; (r >> 8) as f32 / 16777216.0 };
        for u in 0..300 { let (dx, dy) = ((rnd() - 0.5) * 900.0, (rnd() - 0.5) * 900.0); w.shift_units(u, u + 1, dx - (w.units[u].dx - 1200.0), dy - (w.units[u].dy - 900.0), true); }
        for i in 0..w.soldier_count() { w.set_range(0, i, 4.0 + rnd() * 16.0); }
        for u in 0..300 { w.set_range(1, u, 20.0 + rnd() * 120.0); }
        for g in 0..30 { w.set_range(2, g, 60.0 + rnd() * 300.0); }
        for g in 0..3 { w.set_range(3, g, 200.0 + rnd() * 800.0); }
        w.update_targets();
        // 병사
        let n = w.soldier_count();
        let mut mismatches = 0;
        let mut with_target = 0;
        for a in 0..n {
            let ua = a / 100;
            let mut best: Option<(f32, usize)> = None;
            for b in 0..n {
                if w.units[b / 100].faction == w.units[ua].faction { continue; }
                let (dx, dy) = (w.sx[b] - w.sx[a], w.sy[b] - w.sy[a]);
                let d2 = dx * dx + dy * dy;
                if d2.sqrt() - 2.0 * SOLDIER_R > w.soldier_range[a] { continue; }
                if best.map_or(true, |x| d2 < x.0 || (d2 == x.0 && b < x.1)) { best = Some((d2, b)); }
            }
            if best.is_some() { with_target += 1; }
            if best.map(|x| x.1) != w.target(0, a) { mismatches += 1; }
        }
        assert_eq!(mismatches, 0, "병사 타겟 불일치 (타겟 있는 병사 {with_target})");
        assert!(with_target > 100, "전제: 타겟이 있는 병사가 충분해야 함 ({with_target})");
        // 그룹 위계
        let c = &w.collider;
        for (lvl, ranges) in [(0usize, &w.unit_range), (1, &w.g1_range), (2, &w.g2_range)] {
            let mut found = 0;
            for e in 0..c.h[lvl].len() {
                let expect = c.fac[lvl][e].and_then(|f| {
                    let mut best: Option<(f32, usize)> = None;
                    for k in 0..c.h[lvl].len() {
                        if k == e { continue; }
                        match c.fac[lvl][k] { Some(g) if g != f => {}, _ => continue }
                        let g = gap(c.h[lvl][e], c.h[lvl][k]);
                        if g > ranges[e] { continue; }
                        if best.map_or(true, |x| g < x.0 || (g == x.0 && k < x.1)) { best = Some((g, k)); }
                    }
                    best.map(|x| x.1)
                });
                if expect.is_some() { found += 1; }
                assert_eq!(expect, w.target(lvl + 1, e), "위계 {} 개체 {e}", LEVEL_NAMES[lvl + 1]);
            }
            assert!(found > 0, "전제: 위계 {} 에서 타겟이 있는 개체가 있어야 함", LEVEL_NAMES[lvl + 1]);
        }
    }
}
