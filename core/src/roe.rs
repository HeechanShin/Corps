//! 교전 수칙 (Rules Of Engagement): 부대(백부장)와 천부장 그룹이 상위 작전과 별개로 스스로 따르는 규칙.
//! 작전(tactics.rs)이 "어디로 어떻게 움직일까"라면, 수칙은 "상황이 이러면 이렇게 한다"이다. 기본은 모두 꺼짐.
//!
//! 부대(백부장): 후퇴(전력이 기준 아래면 전선을 이탈) · 교대(교전 중인 부대가 약해지면 뒤의 건강한 부대와 자리를 바꿈) · 접촉 시 진형 전환
//! 천부장 그룹: 후퇴(그룹 전력이 기준 아래면 종대로 빠짐) · 지원(옆 그룹이 싸우는데 자신은 놀고 있으면 도우러 감)
//!
//! 후퇴한 단위는 상위 명령을 더는 따르지 않는다 (`retired_*`). 교대하는 두 부대는 잠깐 독립 명령(`order_solo`)으로 움직인다.
use crate::formation::FORM_COUNT;
use crate::world::{World, G1, G2};

#[derive(Clone, Copy)]
pub struct Roe0 {
    /// 부대 생존 비율이 이 값 아래이고 교전 중이면 전선에서 후퇴 (0 = 없음)
    pub retreat_ratio: f32,
    /// 교전 중인 부대의 생존 비율이 이 값 아래이면, 뒤의 더 건강한 부대와 자리를 바꾼다 (0 = 없음)
    pub rotate_ratio: f32,
    /// 교전이 시작되면 이 진형으로 전환하고, 교전이 끝나면 되돌린다 (-1 = 없음)
    pub contact_form: i8,
    prev_form: u8,
    in_contact: bool,
    idle: f32,
    /// 후퇴 기준에 곱하는 배율: 재집결해 복귀할 때마다 절반이 된다 (복귀하자마자 다시 후퇴하는 왕복 방지)
    scale: f32,
    rally_t: f32,
    home: (f32, f32),   // 후퇴할 때 그룹 중심에 대한 자기 위치 (복귀할 자리)
}
impl Default for Roe0 { fn default() -> Self { Roe0 { retreat_ratio: 0.0, rotate_ratio: 0.0, contact_form: -1, prev_form: 0, in_contact: false, idle: 0.0, scale: 1.0, rally_t: 0.0, home: (0.0, 0.0) } } }

#[derive(Clone, Copy)]
pub struct Roe1 {
    /// 그룹 생존 비율이 이 값 아래이고 교전 중이면 후퇴 (0 = 없음, 음수 = 군단 작전의 후퇴 기준을 따름)
    pub retreat_ratio: f32,
    /// 이 거리 안의 아군 그룹이 싸우는데 자신은 교전도 명령도 없으면 도우러 간다 (0 = 없음)
    pub support_range: f32,
    cd: f32,
    rot_cd: f32,
    scale: f32,
    rally_t: f32,
}
impl Default for Roe1 { fn default() -> Self { Roe1 { retreat_ratio: -1.0, support_range: 0.0, cd: 0.0, rot_cd: 0.0, scale: 1.0, rally_t: 0.0 } } }

const TICK: f32 = 0.5;
/// 후퇴해서 집결지에 도착한 뒤 전열로 복귀하기까지 기다리는 시간(초): 그룹 / 부대
const RALLY_GROUP: f32 = 10.0;
const RALLY_UNIT: f32 = 8.0;
const FORM_COLUMN: usize = 1;

impl World {
    /// 군단 m 전체에 수칙 세트를 건다. id: 0 없음 1 교대 2 후퇴 3 지원 4 접촉 시 방진 5 전부
    pub fn set_roe_preset(&mut self, m: usize, id: u8) {
        self.ensure_roe();
        let (a, b) = self.node_range(2, m);
        for u in a..b {
            let r = &mut self.roe0[u];
            *r = Roe0::default();
            if id == 1 || id == 5 { r.rotate_ratio = 0.5; }
            if id == 2 || id == 5 { r.retreat_ratio = 0.25; }
            if id == 4 { r.contact_form = 2; }
        }
        for k in a / G1..(b + G1 - 1) / G1 {
            let r = &mut self.roe1[k];
            *r = Roe1::default();
            if id == 2 || id == 5 { r.retreat_ratio = 0.4; }
            if id == 3 || id == 5 { r.support_range = 700.0; }
        }
    }

    fn ensure_roe(&mut self) {
        let (nu, n1) = (self.units.len(), self.orders[1].len());
        if self.roe0.len() != nu { self.roe0.resize(nu, Roe0::default()); }
        if self.roe1.len() != n1 { self.roe1.resize(n1, Roe1::default()); }
        if self.retired_u.len() != nu { self.retired_u.resize(nu, false); }
        if self.retired_g1.len() != n1 { self.retired_g1.resize(n1, false); }
    }

    fn unit_frac(&self, u: usize) -> f32 { self.unit_alive[u] as f32 / crate::formation::UNIT_SIZE as f32 }
    fn group_frac(&self, k: usize) -> f32 {
        let (a, b) = self.node_range(1, k);
        (a..b).map(|u| self.unit_alive[u]).sum::<u32>() as f32 / ((b - a) * crate::formation::UNIT_SIZE).max(1) as f32
    }

    /// 부대 u 가 교전 중인 적 부대의 중심 (없으면 None)
    fn enemy_of_unit(&self, u: usize) -> Option<(f32, f32)> {
        let t = *self.targets.unit.get(u)?;
        if t < 0 { return None; }
        let h = self.collider.h[0].get(t as usize)?;
        if h.2 < 0.0 { None } else { Some((h.0, h.1)) }
    }
    fn enemy_of_group(&self, k: usize) -> Option<(f32, f32)> {
        let t = *self.targets.g1.get(k)?;
        if t < 0 { return None; }
        let h = self.collider.h[1].get(t as usize)?;
        if h.2 < 0.0 { None } else { Some((h.0, h.1)) }
    }

    /// 군단의 후방 집결지: 후퇴하는 그룹 k 를 제외한 본대 중심에서 적 반대쪽으로 900px, 그룹 번호별로 옆으로 나란히 (모두 한곳으로 모인다)
    fn rally_point(&self, k: usize, e: (f32, f32)) -> Option<(f32, f32)> {
        let m = k * G1 / G2;
        let (a, b) = self.node_range(2, m);
        let us: Vec<usize> = (a..b).filter(|&u| self.unit_alive[u] > 0 && !self.retired_u[u] && !self.retired_g1[u / G1] && u / G1 != k).collect();
        if us.is_empty() { return None; }
        let n = us.len() as f32;
        let c = (us.iter().map(|&u| self.units[u].dx).sum::<f32>() / n, us.iter().map(|&u| self.units[u].dy).sum::<f32>() / n);
        let (dx, dy) = (c.0 - e.0, c.1 - e.1);
        let d = dx.hypot(dy).max(1.0);
        let (ux, uy) = (dx / d, dy / d);
        let lat = ((k % (G2 / G1)) as f32 - 4.5) * 140.0;
        Some((c.0 + ux * 900.0 - uy * lat, c.1 + uy * 900.0 + ux * lat))
    }

    /// 후퇴 중이라 싸우지 않는 군단 m 의 병사 수 / 전투 가능한 병사 수
    pub fn corps_retired(&self, m: usize) -> u32 {
        let (a, b) = self.node_range(2, m);
        (a..b).filter(|&u| self.retired_u.get(u).copied().unwrap_or(false) || self.retired_g1.get(u / G1).copied().unwrap_or(false)).map(|u| self.unit_alive[u]).sum()
    }
    pub fn corps_active(&self, m: usize) -> u32 { self.corps_alive(m) - self.corps_retired(m) }

    /// 수칙 판단 (0.5초마다)
    pub(crate) fn update_roe(&mut self, dt: f32) {
        if self.roe0.is_empty() && self.roe1.is_empty() && !self.tac.iter().any(|t| t.retreat_ratio > 0.0) { return; }
        self.roe_clock += dt;
        if self.roe_clock < TICK { return; }
        let step = self.roe_clock; self.roe_clock = 0.0;
        self.ensure_roe();
        let (nu, n1) = (self.units.len(), self.orders[1].len());
        if self.collider.h[0].len() != nu { return; }

        // ---- 천부장 그룹 ----
        for k in 0..n1 {
            let (a, b) = self.node_range(1, k);
            if self.retired_g1[k] {   // 후퇴 중: 집결지에 도착해 RALLY_GROUP 초가 지나면 전열로 복귀 (후퇴 기준은 절반으로)
                if !self.orders[1][k].active && (a..b).any(|u| self.unit_alive[u] > 0) {
                    self.roe1[k].rally_t += step;
                    if self.roe1[k].rally_t >= RALLY_GROUP {
                        self.retired_g1[k] = false; self.roe1[k].scale *= 0.5; self.roe1[k].rally_t = 0.0;
                        for u in a..b { if self.unit_alive[u] > 0 { self.apply_formation(u, 0, self.units[u].face); } }
                        self.roe_stats[4] += 1;
                    }
                }
                continue;
            }
            self.roe1[k].cd -= step; self.roe1[k].rot_cd -= step;
            if (a..b).all(|u| self.unit_alive[u] == 0) { continue; }
            // 후퇴: 자기 설정이 없으면 군단 작전의 기준을 따른다
            let m = k * G1 / G2;
            let ratio = if self.roe1[k].retreat_ratio >= 0.0 { self.roe1[k].retreat_ratio } else { self.tac.get(m).map_or(0.0, |t| t.retreat_ratio) };
            let ratio = ratio * self.roe1[k].scale;
            if ratio > 0.0 && self.group_frac(k) < ratio {
                if let (Some(e), Some(c)) = (self.enemy_of_group(k), self.group_center(a, b)) {
                    let (dx, dy) = (c.0 - e.0, c.1 - e.1);
                    let d = dx.hypot(dy).max(1.0);
                    let dest = self.rally_point(k, e).unwrap_or((c.0 + dx / d * 900.0, c.1 + dy / d * 900.0));   // 본대 후방 집결지 (본대가 없으면 적 반대쪽으로)
                    self.retired_g1[k] = true; self.roe1[k].rally_t = 0.0;
                    self.order_solo(1, k, dest.0, dest.1, false);
                    for u in a..b { if self.unit_alive[u] > 0 { let f = self.units[u].face; self.apply_formation(u, FORM_COLUMN, f); } }   // 후퇴는 종대
                    self.roe_stats[1] += 1;
                    continue;
                }
            }
            // 지원: 놀고 있는 그룹이 근처에서 싸우는 아군 그룹의 적을 향해 간다
            let range = self.roe1[k].support_range;
            if range > 0.0 && self.roe1[k].cd <= 0.0 && self.targets.g1.get(k).map_or(true, |t| *t < 0) && !self.orders[1][k].active {
                let Some(c) = self.group_center(a, b) else { continue };
                let fac = self.units[a].faction;
                let mut best: Option<(f32, (f32, f32))> = None;
                for j in 0..n1 {
                    if j == k || self.retired_g1[j] { continue; }
                    let (ja, jb) = self.node_range(1, j);
                    if self.units[ja].faction != fac { continue; }
                    let Some(e) = self.enemy_of_group(j) else { continue };
                    let Some(jc) = self.group_center(ja, jb) else { continue };
                    let d = (jc.0 - c.0).hypot(jc.1 - c.1);
                    if d <= range && best.map_or(true, |bb| d < bb.0) { best = Some((d, e)); }
                }
                if let Some((_, e)) = best { self.attack_move_node(1, k, e.0, e.1); self.roe1[k].cd = 3.0; self.roe_stats[3] += 1; }
            }
        }

        // ---- 부대(백부장) ----
        for u in 0..nu {
            if self.unit_alive[u] == 0 { continue; }
            if self.retired_u[u] {   // 후퇴 중: 도착해 RALLY_UNIT 초가 지나면 자기 그룹 안의 원래 자리로 복귀 (후퇴 기준은 절반으로)
                if !self.orders[0][u].active {
                    self.roe0[u].rally_t += step;
                    if self.roe0[u].rally_t >= RALLY_UNIT {
                        self.retired_u[u] = false; self.roe0[u].scale *= 0.5; self.roe0[u].rally_t = 0.0;
                        let (a, b) = self.node_range(1, u / G1);
                        if let Some(c) = self.group_center(a, b) { let h = self.roe0[u].home; self.order_solo(0, u, c.0 + h.0, c.1 + h.1, false); }
                        self.roe_stats[5] += 1;
                    }
                }
                continue;
            }
            let r = self.roe0[u];
            // 후퇴
            if r.retreat_ratio > 0.0 && self.unit_frac(u) < r.retreat_ratio * r.scale && !self.retired_g1[u / G1] {
                if let Some(e) = self.enemy_of_unit(u) {
                    let (x, y) = (self.units[u].dx, self.units[u].dy);
                    let (dx, dy) = (x - e.0, y - e.1);
                    let d = dx.hypot(dy).max(1.0);
                    let (a, b) = self.node_range(1, u / G1);
                    if let Some(c) = self.group_center(a, b) { self.roe0[u].home = (x - c.0, y - c.1); }
                    self.roe0[u].rally_t = 0.0;
                    self.retired_u[u] = true;
                    self.order_solo(0, u, x + dx / d * 600.0, y + dy / d * 600.0, false);
                    self.roe_stats[0] += 1;
                    continue;
                }
            }
            // 접촉 시 진형 전환
            if r.contact_form >= 0 {
                let engaged = self.targets.unit.get(u).map_or(false, |t| *t >= 0);
                let rr = &mut self.roe0[u];
                if engaged {
                    rr.idle = 0.0;
                    if !rr.in_contact {
                        rr.in_contact = true; rr.prev_form = self.units[u].form as u8;
                        let face = self.enemy_of_unit(u).map_or(self.units[u].face, |e| (e.1 - self.units[u].dy).atan2(e.0 - self.units[u].dx));
                        self.apply_formation(u, (r.contact_form as usize).min(FORM_COUNT - 1), face);
                    }
                } else if rr.in_contact {
                    rr.idle += step;
                    if rr.idle > 4.0 { rr.in_contact = false; let (pf, face) = (rr.prev_form as usize, self.units[u].face); self.apply_formation(u, pf, face); }
                }
            }
        }

        // ---- 교대: 천부장 그룹마다, 교전 중인 부대가 약해지면 뒤의 건강한 부대와 자리를 바꾼다 ----
        for k in 0..n1 {
            if self.retired_g1[k] || self.roe1[k].rot_cd > 0.0 { continue; }
            let (a, b) = self.node_range(1, k);
            let live: Vec<usize> = (a..b).filter(|&u| self.unit_alive[u] > 0 && !self.retired_u[u] && !self.orders[0][u].active).collect();
            if live.len() < 2 { continue; }
            let face = self.units[live[0]].face;
            let (fx, fy) = (face.cos(), face.sin());
            let proj = |s: &World, u: usize| s.units[u].dx * fx + s.units[u].dy * fy;
            // 교전 중이면서 기준 아래로 약해진 부대 중 가장 약한 부대 (맨 앞줄에 같은 깊이로 나란히 선 부대가 여럿일 수 있어 "맨 앞 하나"로 한정하지 않는다)
            let weak = live.iter().copied().filter(|&u| { let r = self.roe0[u].rotate_ratio; r > 0.0 && self.unit_frac(u) < r && self.enemy_of_unit(u).is_some() })
                .min_by(|&x, &y| self.unit_alive[x].cmp(&self.unit_alive[y]));
            let Some(front) = weak else { continue };
            // 교대할 부대: 교전 중이 아니고 (약한 부대보다 0.3 이상 건강한) 부대 중 가장 가까운 것
            let (fxp, fyp) = (self.units[front].dx, self.units[front].dy);
            let cand = live.iter().copied().filter(|&u| u != front && self.unit_frac(u) >= self.unit_frac(front) + 0.3 && self.enemy_of_unit(u).is_none() && proj(self, u) < proj(self, front) - 10.0)
                .min_by(|&x, &y| {
                    let (dx, dy) = ((self.units[x].dx - fxp).hypot(self.units[x].dy - fyp), (self.units[y].dx - fxp).hypot(self.units[y].dy - fyp));
                    dx.partial_cmp(&dy).unwrap_or(std::cmp::Ordering::Equal)
                });
            let Some(rear) = cand else { continue };
            let (rx, ry) = (self.units[rear].dx, self.units[rear].dy);
            self.order_solo(0, front, rx, ry, false);       // 약한 부대는 뒤로 빠지고
            self.order_solo(0, rear, fxp, fyp, true);       // 건강한 부대가 그 자리를 채워 교전
            self.roe1[k].rot_cd = 5.0;
            self.roe_stats[2] += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tactics::Plan;

    fn run(w: &mut World, secs: f32) { for _ in 0..(secs * 30.0) as usize { w.update(1.0 / 30.0); } }
    fn kill(w: &mut World, u: usize, keep: u32) {
        let f = w.units[u].first;
        let mut left = 100 - keep;
        for s in f..f + 100 { if left == 0 { break; } if w.hp[s] > 0.0 { w.hp[s] = 0.0; left -= 1; } }
        w.unit_alive[u] = keep; w.pack_dirty[u] = true;
    }
    /// A(부대 0)·B(부대 1)가 접촉해 싸우는 두 부대
    fn two_units() -> World {
        let mut w = World::new(1);
        w.spawn(2); w.roam = false;
        w.set_faction(0, 0); w.set_faction(1, 1);
        w.shift_units(0, 1, 25.0, 0.0, true);
        w.set_default_range(0, 20.0);
        w
    }

    /// 독립 명령은 상위(만부장) 명령 의도를 따르지 않는다. 일반 명령은 가중합으로 상위에 끌려간다
    #[test]
    fn a_solo_order_ignores_the_orders_above_it() {
        let build = |solo: bool| {
            let mut w = World::new(1);
            w.spawn(20); w.roam = false; w.soldier_collision = false;
            let c = w.group_center(0, 20).unwrap();
            w.order_move_node(2, 0, c.0 + 1.0e6, c.1);          // 군단: 동쪽
            let x0 = w.units[3].dx;
            if solo { w.order_solo(0, 3, c.0 - 1.0e6, c.1, false) } else { w.order_move(3, c.0 - 1.0e6, c.1) }   // 부대 3: 서쪽
            run(&mut w, 3.0);
            w.units[3].dx - x0
        };
        assert!(build(true) < -200.0, "독립 명령은 서쪽으로 곧장: {}", build(true));
        assert!(build(false) > 0.0, "일반 명령은 군단 의도(1.0)가 부대 의도(0.4)를 이겨 동쪽으로 끌려감: {}", build(false));
    }

    /// 부대 후퇴: 교전 중 전력이 기준 아래로 떨어지면 전선에서 이탈해 멀어지고, 상위의 공격 명령으로 병사가 동원되지 않는다
    #[test]
    fn a_weakened_unit_retreats_from_the_line() {
        let mut w = two_units();
        w.attack_move(0, 700.0, 200.0);
        w.ensure_roe(); w.roe0[0].retreat_ratio = 0.5;
        run(&mut w, 2.0);
        assert!(!w.retired_u[0], "아직 건강함");
        kill(&mut w, 0, 40);
        let x0 = w.units[0].dx;
        run(&mut w, 5.0);
        assert!(w.retired_u[0] && w.roe_stats[0] == 1, "후퇴 발동");
        assert!(w.units[0].dx < x0 - 150.0, "적에게서 멀어짐 (서쪽으로): {x0} → {}", w.units[0].dx);
        assert!(!w.units[0].attack_cmd, "후퇴 중에는 공격 명령으로 동원되지 않음");
    }

    /// 교대: 맨 앞 부대가 약해지면 뒤의 건강한 부대와 자리를 바꾼다
    #[test]
    fn a_weak_front_unit_swaps_places_with_a_healthy_unit_behind() {
        let mut w = World::new(1);
        w.spawn(20); w.roam = false;
        for i in 0..10 { w.set_faction(i, 0); }
        for i in 10..20 { w.set_faction(i, 1); }
        w.shift_units(10, 20, 200.0, 0.0, true);                     // 적은 앞쪽 부대하고만 닿는 거리 (뒤의 부대는 교전하지 않음)
        w.ensure_roe();
        for u in 0..10 { w.roe0[u].rotate_ratio = 0.5; }
        kill(&mut w, 4, 20);                                        // 천부장 그룹 0 의 맨 앞(동쪽 끝) 부대 4 를 약하게
        w.attack_move_node(1, 0, 3000.0, 400.0);
        run(&mut w, 6.0);
        assert!(w.roe_stats[2] >= 1, "교대 발동");
        assert!((0..10).any(|u| w.units[u].dx > w.units[4].dx + 20.0 && u != 9), "약한 부대 4 보다 앞에 건강한 부대가 서 있음 (자리를 바꿈): 4번 x={}", w.units[4].dx);
    }

    /// 천부장 그룹 후퇴: 그룹 전력이 기준 아래이고 교전 중이면 종대로 빠져나가 더는 상위 명령을 따르지 않는다
    #[test]
    fn a_group_below_its_own_retreat_ratio_pulls_out_and_stays_out() {
        let mut w = World::new(1);
        w.setup_duel(2500.0);
        w.set_plan(0, Plan::Charge); w.set_plan(1, Plan::Charge);
        w.ensure_roe(); w.roe1[0].retreat_ratio = 0.5;
        for _ in 0..(40 * 30) { w.update(1.0 / 30.0); if w.targets.g1.get(0).map_or(false, |t| *t >= 0) { break; } }   // 그룹 0 이 교전할 때까지
        assert!(w.targets.g1[0] >= 0 && !w.retired_g1[0]);
        for u in 0..10 { kill(&mut w, u, 25); }
        run(&mut w, 3.0);
        assert!(w.retired_g1[0] && w.roe_stats[1] >= 1, "그룹 후퇴 발동");
        assert!((0..10).all(|u| w.units[u].form == 1), "후퇴는 종대");
        let x = { let (a, b) = w.node_range(1, 0); w.group_center(a, b).unwrap().0 };
        run(&mut w, 8.0);
        let x2 = { let (a, b) = w.node_range(1, 0); w.group_center(a, b).unwrap().0 };
        assert!(x2 < x - 200.0, "전선에서 멀어짐: {x} → {x2}");
        assert!((0..10).all(|u| !w.units[u].attack_cmd), "상위 공격 명령으로 동원되지 않음");
    }

    /// 지원: 놀고 있는 옆 그룹이, 싸우는 아군 그룹의 적을 향해 공격 이동한다
    #[test]
    fn an_idle_group_supports_a_neighbour_that_is_fighting() {
        let mut w = World::new(1);
        w.spawn(30); w.roam = false;
        for i in 0..20 { w.set_faction(i, 0); }
        for i in 20..30 { w.set_faction(i, 1); }
        w.shift_units(10, 20, 500.0, 0.0, true);                     // 그룹 1 은 적과 떨어져 놀고 있다
        w.ensure_roe(); w.roe1[1].support_range = 900.0;
        run(&mut w, 4.0);
        assert!(w.targets.g1[0] >= 0, "그룹 0 은 아래의 적 그룹과 교전 중");
        assert!(w.orders[1][1].active && w.orders[1][1].attack && w.roe_stats[3] >= 1, "그룹 1 이 지원");
    }

    /// 접촉 시 진형 전환: 교전이 시작되면 지정한 진형으로 바뀐다
    #[test]
    fn a_unit_changes_formation_when_it_makes_contact() {
        let mut w = two_units();
        w.ensure_roe(); w.roe0[0].contact_form = 3;
        assert_eq!(w.units[0].form, 2);
        run(&mut w, 3.0);
        assert_eq!(w.units[0].form, 3, "접촉하면 쐐기로 전환");
        assert_eq!(w.units[1].form, 2, "수칙이 없는 부대는 그대로");
    }

    /// 본대 중심은 후퇴한 그룹을 제외하고 계산한다 (후퇴·산개한 부대가 중심을 끌고 가지 않도록)
    #[test]
    fn main_body_excludes_retired_groups() {
        let mut w = World::new(1);
        w.spawn(20);
        w.ensure_roe();
        let (c_all, _) = w.main_body(0).unwrap();
        w.shift_units(10, 20, 3000.0, 0.0, true);          // 그룹 1 이 멀리 가 있다
        let (c_far, _) = w.main_body(0).unwrap();
        assert!(c_far.0 > c_all.0 + 1000.0, "후퇴 전에는 평균이 끌려감");
        w.retired_g1[1] = true;
        let (c_main, r) = w.main_body(0).unwrap();
        assert!((c_main.0 - c_all.0).abs() < 400.0 && r < 400.0, "후퇴한 그룹을 빼면 본대 중심 {:?} / 반지름 {r}", c_main);
    }

    /// 재집결: 후퇴한 그룹은 본대 후방 집결지로 모이고, 일정 시간 뒤 전열로 복귀한다 (후퇴 기준은 절반으로)
    #[test]
    fn a_retreated_group_rallies_behind_the_main_body_then_returns() {
        let mut w = World::new(1);
        w.setup_duel(2500.0);
        w.set_plan(0, Plan::Charge); w.set_plan(1, Plan::Charge);
        w.ensure_roe(); w.roe1[0].retreat_ratio = 0.5;
        for _ in 0..(40 * 30) { w.update(1.0 / 30.0); if w.targets.g1.get(0).map_or(false, |t| *t >= 0) { break; } }
        for u in 0..10 { kill(&mut w, u, 25); }
        run(&mut w, 2.0);
        assert!(w.retired_g1[0], "후퇴 발동");
        let dest = (w.orders[1][0].gx, w.orders[1][0].gy);
        let body = w.main_body(0).unwrap().0;
        assert!(dest.0 < body.0 - 500.0, "집결지는 본대보다 훨씬 뒤(적 반대쪽): 집결지 x={} 본대 x={}", dest.0, body.0);
        // 도착 후 10초 뒤 복귀
        for _ in 0..(60 * 30) { w.update(1.0 / 30.0); if !w.retired_g1[0] { break; } }
        assert!(!w.retired_g1[0] && w.roe_stats[4] == 1, "집결 후 복귀");
        assert!((w.roe1[0].scale - 0.5).abs() < 1e-6, "복귀한 뒤 후퇴 기준은 절반");
        assert!((0..10).all(|u| w.units[u].form == 0), "복귀하면 횡대로 전개");
    }

    /// 부대도 후퇴 후 집결해 자기 그룹 안의 원래 자리 근처로 복귀한다
    #[test]
    fn a_retreated_unit_returns_to_its_place_in_the_group() {
        let mut w = World::new(1);
        w.spawn(20); w.roam = false;
        for i in 0..10 { w.set_faction(i, 0); }
        for i in 10..20 { w.set_faction(i, 1); }
        w.shift_units(10, 20, 200.0, 0.0, true);
        w.ensure_roe(); w.roe0[4].retreat_ratio = 0.5;
        w.attack_move_node(1, 0, 3000.0, 400.0);
        for _ in 0..(20 * 30) { w.update(1.0 / 30.0); if w.targets.unit.get(4).map_or(false, |t| *t >= 0) { break; } }   // 부대 4 가 교전할 때까지
        let x_front = w.units[4].dx;
        kill(&mut w, 4, 40);
        run(&mut w, 3.0);
        assert!(w.retired_u[4], "후퇴 발동");
        let x_far = w.units[4].dx;
        assert!(x_far < x_front - 100.0, "뒤로 물러남: {x_front} → {x_far}");
        for _ in 0..(60 * 30) { w.update(1.0 / 30.0); if !w.retired_u[4] { break; } }
        assert!(!w.retired_u[4] && w.roe_stats[5] == 1, "집결 후 복귀");
        assert!((w.roe0[4].scale - 0.5).abs() < 1e-6);
        let x_back = w.units[4].dx;
        run(&mut w, 6.0);
        assert!(w.units[4].dx > x_back + 40.0 || w.units[4].dx > x_far + 100.0, "그룹 안의 원래 자리 쪽으로 앞으로 돌아옴: {x_far} → {}", w.units[4].dx);
    }

    /// 전투가 끝난다: 후퇴·날개 기동·수칙이 많은 싸움도 흩어진 부대끼리 끝없이 쫓고 쫓기며 질질 끌지 않는다
    /// (예전에는 28판 중 23판이 300초 안에 끝나지 않았다)
    #[test]
    fn battles_end_instead_of_dragging_on() {
        for seed in 1..=2u32 {
            let mut w = World::new(seed);
            w.setup_duel(2500.0);
            w.set_plan(0, Plan::Pincer); w.set_plan(1, Plan::Charge);
            w.set_roe_preset(0, 5);
            let mut end = None;
            for step in 0..(280 * 30) {
                w.update(1.0 / 30.0);
                if step % 30 == 0 && (w.corps_active(0) == 0 || w.corps_active(1) == 0) { end = Some(step / 30); break; }
            }
            assert!(end.is_some(), "시드 {seed}: 280초 안에 끝나지 않음 (주황 {} / 청색 {})", w.corps_active(0), w.corps_active(1));
        }
    }
}
