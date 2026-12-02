//! 작전(교전 수칙). 만부장(군단)이 작전을 고르면, 그 군단의 천부장 그룹들에게 역할(중앙·좌우 날개·예비)과 단계별 명령을 내린다.
//! 명령은 위계 명령(command.rs)을 그대로 쓴다: 이동 명령 = 교전하지 않고 기동, 공격 이동 = 만나는 적과 교전(병사 전원 동원).
//! 판단은 0.5초마다. 단계 전환 때만 명령을 새로 내고(대형 재배치), 같은 단계에서는 목적지만 갱신한다.
//!
//! 작전: 돌진 / 방어 후 반격 / 측면 기동 / 양익 포위 / 유인 후 역습.  수칙: 천부장 그룹 전력이 기준 아래로 떨어지면 후퇴.
use crate::formation::FORM_COUNT;
use crate::world::{World, G1, G2};

const FORM_LINE: usize = 0;   // 횡대
const FORM_COLUMN: usize = 1; // 종대
const FORM_SQUARE: usize = 2; // 방진

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Plan { None, Charge, Defend, Flank, Pincer, Feint }

impl Plan {
    pub const ALL: [Plan; 5] = [Plan::Charge, Plan::Defend, Plan::Flank, Plan::Pincer, Plan::Feint];
    pub fn name(self) -> &'static str {
        match self { Plan::None => "작전 없음", Plan::Charge => "돌진", Plan::Defend => "방어 후 반격", Plan::Flank => "측면 기동", Plan::Pincer => "양익 포위", Plan::Feint => "유인 후 역습" }
    }
    pub fn from_id(i: u8) -> Plan { match i { 1 => Plan::Charge, 2 => Plan::Defend, 3 => Plan::Flank, 4 => Plan::Pincer, 5 => Plan::Feint, _ => Plan::None } }
    pub fn id(self) -> u8 { match self { Plan::None => 0, Plan::Charge => 1, Plan::Defend => 2, Plan::Flank => 3, Plan::Pincer => 4, Plan::Feint => 5 } }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role { Center, Left, Right, Reserve }

/// 군단 하나의 작전 상태
#[derive(Clone)]
pub struct TacState {
    pub plan: Plan,
    /// 수칙: 천부장 그룹의 생존 비율이 이 값 아래면 후퇴 (0 = 후퇴 없음)
    pub retreat_ratio: f32,
    /// 작전 시작 후 시간 / 단계(작전마다 의미가 다름)
    pub t: f32,
    pub phase: u8,
    started: bool,
    /// 전열 배치 단계: 0 시작 전 1 이동 중 2 완료. 작전은 배치가 끝난 뒤 시작한다
    deploy: u8,
    deploy_t0: f32,
    play_t0: f32,   // 작전(배치 후) 시작 시각
    start: (f32, f32),     // 작전 시작 때 군단 중심
    axis: (f32, f32),      // 시작 때 적 방향 (단위 벡터)
    d0: f32,               // 시작 때 적 중심까지 거리
    role: [Role; G2 / G1],
    stage: [u8; G2 / G1],  // 0 대기 1 기동 중 2 공격 중 3 후퇴
    wp: [(f32, f32); G2 / G1], // 기동 목표 지점 (단계 시작 때 한 번 정함)
}

impl Default for TacState {
    fn default() -> Self {
        TacState { plan: Plan::None, retreat_ratio: 0.0, t: 0.0, phase: 0, started: false, deploy: 0, deploy_t0: 0.0, play_t0: 0.0, start: (0.0, 0.0), axis: (1.0, 0.0), d0: 0.0, role: [Role::Center; G2 / G1], stage: [0; G2 / G1], wp: [(0.0, 0.0); G2 / G1] }
    }
}

const TICK: f32 = 0.5;

impl World {
    /// 군단 m 의 작전 (이미 진행 중이면 처음부터 다시)
    pub fn set_plan(&mut self, m: usize, plan: Plan) {
        if self.tac.len() <= m { self.tac.resize(m + 1, TacState::default()); }
        let rr = self.tac[m].retreat_ratio;
        self.tac[m] = TacState { plan, retreat_ratio: rr, ..TacState::default() };
    }
    pub fn set_retreat_ratio(&mut self, m: usize, r: f32) {
        if self.tac.len() <= m { self.tac.resize(m + 1, TacState::default()); }
        self.tac[m].retreat_ratio = r;
    }
    pub fn plan_of(&self, m: usize) -> Plan { self.tac.get(m).map_or(Plan::None, |t| t.plan) }

    /// 군단 m 의 생존 병사 수
    pub fn corps_alive(&self, m: usize) -> u32 {
        let (a, b) = self.node_range(2, m);
        (a..b).map(|u| self.unit_alive[u]).sum()
    }

    /// 두 군단(0·1)이 마주 보도록 배치한다: 서로 `separation` 만큼 떨어져 가로로 서고 대형이 서로를 향한다. 병사는 부대마다 100명.
    /// 군단 0 은 진영 0 (왼쪽, 동쪽을 봄), 군단 1 은 진영 1 (오른쪽, 서쪽을 봄).
    pub fn setup_duel(&mut self, separation: f32) { self.setup_duel_ex(separation, false); }

    /// swap = true 이면 좌우를 맞바꾼다: 번호가 앞선 군단 0 이 오른쪽(서쪽을 봄), 군단 1 이 왼쪽. 편향이 번호 순서 때문인지 위치(방향) 때문인지 가릴 때 쓴다
    pub fn setup_duel_ex(&mut self, separation: f32, swap: bool) { self.setup_duel_at(separation, swap, (0.0, 0.0)); }

    /// 전장 중심이 center 인 대결 배치 (지형은 좌표 0 이상에서만 있으므로 지형 위 전투는 중심을 (4000, 4000) 처럼 옮겨서 한다)
    pub fn setup_duel_at(&mut self, separation: f32, swap: bool, center: (f32, f32)) {
        self.reset();
        self.spawn(2 * G2);
        self.roam = false;
        for i in 0..self.units.len() { self.set_faction(i, if i < G2 { 0 } else { 1 }); }
        let (c0, c1) = (self.group_center(0, G2).unwrap(), self.group_center(G2, 2 * G2).unwrap());
        let s = if swap { -1.0 } else { 1.0 };
        self.shift_units(0, G2, center.0 + s * (-separation / 2.0) - c0.0, center.1 - c0.1, true);
        self.shift_units(G2, 2 * G2, center.0 + s * (separation / 2.0) - c1.0, center.1 - c1.1, true);
        for i in 0..self.units.len() {
            let left = (i < G2) != swap;
            let (form, ang) = (self.units[i].form, if left { 0.0 } else { std::f32::consts::PI });
            self.apply_formation(i, form, ang);
        }
        self.tac.clear();
    }

    /// 작전 판단 (World::update 에서 호출)
    pub(crate) fn update_tactics(&mut self, dt: f32) {
        if self.tac.iter().all(|t| t.plan == Plan::None) { return; }
        self.tac_clock += dt;
        if self.tac_clock < TICK { return; }
        let step = self.tac_clock; self.tac_clock = 0.0;
        let mut tac = std::mem::take(&mut self.tac);
        for m in 0..tac.len() {
            if tac[m].plan != Plan::None { tac[m].t += step; self.tactic_tick(m, &mut tac[m]); }
        }
        self.tac = tac;
    }

    /// 목적지를 갱신하거나 (같은 종류 명령이 이미 있으면) 새로 명령
    fn go(&mut self, k: usize, attack: bool, x: f32, y: f32) {
        match self.orders[1].get_mut(k) {
            Some(o) if o.active && o.attack == attack => { o.gx = x; o.gy = y; o.prev = f32::MAX; o.stuck = 0.0; }
            _ => if attack { self.attack_move_node(1, k, x, y) } else { self.order_move_node(1, k, x, y) },
        }
    }

    /// 천부장 그룹 k 의 모든 부대 진형을 바꾼다 (face = 바라보는 방향). 병사들이 새 슬롯으로 이동한다
    fn set_form_node(&mut self, k: usize, form: usize, face: f32) {
        let (a, b) = self.node_range(1, k);
        for u in a..b { if self.unit_alive[u] > 0 { self.apply_formation(u, form.min(FORM_COUNT - 1), face); } }
    }

    /// 군단 m 의 전열 배치: 천부장 그룹 하나가 세로줄(부대 10개가 앞뒤로) 하나가 되고, 열 개가 가로로 나란히 서서 적을 향한 횡대 전열이 된다.
    /// 부대마다 이동 명령(목적지=자기 자리)을 내고 진형을 횡대로 바꾼다. 군단 중심은 그대로.
    fn deploy_line(&mut self, m: usize, oc: (f32, f32), u_: (f32, f32)) {
        let u = u_;
        let (a, b) = self.node_range(2, m);
        let (px, py) = (-u.1, u.0);
        let face = u.1.atan2(u.0);
        let (sl, sd) = (130.0f32, 36.0f32);   // 열 간격(횡대 폭 110 + 여유), 앞뒤 부대 간격
        let ng = ((b - a) + G1 - 1) / G1;
        // 천부장 그룹은 현재 가로 위치(p 축) 순서대로 열을 배정하고, 그룹 안 부대는 현재 앞쪽(u 축)부터 앞줄을 배정한다
        // (번호 순서로 배정하면 방향에 따라 부대들이 서로 가로질러 가야 해서 배치가 느리고 한쪽에 불리해진다)
        // (가로 위치가 거의 같은 두 그룹은 앞쪽에 있는 그룹을 먼저: 번호 순서로 동률을 가르면 좌우 군단이 비대칭이 된다)
        let mut groups: Vec<(f32, f32, usize)> = (0..ng).map(|k| {
            let (ka, kb) = (a + k * G1, (a + (k + 1) * G1).min(b));
            let live: Vec<usize> = (ka..kb).filter(|&u| self.unit_alive[u] > 0).collect();
            let n = live.len().max(1) as f32;
            let lat = live.iter().map(|&u| self.units[u].dx * px + self.units[u].dy * py).sum::<f32>() / n;
            let front = live.iter().map(|&u| self.units[u].dx * u_.0 + self.units[u].dy * u_.1).sum::<f32>() / n;
            (lat, front, k)
        }).collect();
        groups.sort_by(|x, y| if (x.0 - y.0).abs() > 40.0 { x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal) } else { y.1.partial_cmp(&x.1).unwrap_or(std::cmp::Ordering::Equal) });
        let groups: Vec<(f32, usize)> = groups.into_iter().map(|g| (g.0, g.2)).collect();
        for (rank, &(_, k)) in groups.iter().enumerate() {
            let (ka, kb) = (a + k * G1, (a + (k + 1) * G1).min(b));
            let mut us: Vec<usize> = (ka..kb).filter(|&u| self.unit_alive[u] > 0).collect();
            // 앞쪽(u 축)부터, 거의 같은 앞뒤 위치면 가로(p 축) 순으로 (번호로 가르지 않는다: 번호 순서는 좌우 군단에 비대칭)
            us.sort_by(|&x, &y| {
                let (fx, fy) = (self.units[x].dx * u.0 + self.units[x].dy * u.1, self.units[y].dx * u.0 + self.units[y].dy * u.1);
                if (fx - fy).abs() > 1.0 { return fy.partial_cmp(&fx).unwrap_or(std::cmp::Ordering::Equal); }
                (self.units[x].dx * px + self.units[x].dy * py).partial_cmp(&(self.units[y].dx * px + self.units[y].dy * py)).unwrap_or(std::cmp::Ordering::Equal)
            });
            let lat = (rank as f32 - (ng as f32 - 1.0) / 2.0) * sl;
            for &ui in us.iter().rev().take(self.deploy_archers) { self.set_unit_archers(ui); }   // 맨 뒤 부대들은 궁병 (뒤에서 쏜다)
            for (j, &ui) in us.iter().enumerate() {
                let dep = ((G1 as f32 - 1.0) / 2.0 - j as f32) * sd;   // j=0 이 맨 앞
                let (x, y) = (oc.0 + px * lat + u.0 * dep, oc.1 + py * lat + u.1 * dep);
                self.order_move(ui, x, y);
                self.orders[0][ui].precise = true;   // 배치 중에는 회피로 밀리지 않고 자리에 정확히 선다
                self.apply_formation(ui, FORM_LINE, face);
            }
        }
    }

    fn node_frac(&self, k: usize) -> f32 {
        let (a, b) = self.node_range(1, k);
        let tot = ((b - a) * crate::formation::UNIT_SIZE).max(1) as f32;
        (a..b).map(|u| self.unit_alive[u]).sum::<u32>() as f32 / tot
    }

    /// 군단 m 의 **본대**: 후퇴 중이거나 따로 떨어져 나간 부대·그룹을 뺀 전투 가능 부대들의 중심과 크기(rms 반지름).
    /// (전체 평균을 쓰면 후퇴·산개한 부대가 중심을 끌고 가서, 상대가 그 평균을 쫓아 전투가 엉뚱한 곳으로 표류한다)
    /// 전투 가능 부대가 하나도 없으면 살아 있는 전 부대로 계산한다.
    pub fn main_body(&self, m: usize) -> Option<((f32, f32), f32)> {
        let (a, b) = self.node_range(2, m);
        let active = |u: usize| self.unit_alive[u] > 0 && !self.retired_u.get(u).copied().unwrap_or(false) && !self.retired_g1.get(u / G1).copied().unwrap_or(false);
        let mut us: Vec<usize> = (a..b).filter(|&u| active(u)).collect();
        if us.is_empty() { us = (a..b).filter(|&u| self.unit_alive[u] > 0).collect(); }
        if us.is_empty() { return None; }
        let n = us.len() as f32;
        let c = (us.iter().map(|&u| self.units[u].dx).sum::<f32>() / n, us.iter().map(|&u| self.units[u].dy).sum::<f32>() / n);
        let s: f32 = us.iter().map(|&u| (self.units[u].dx - c.0).powi(2) + (self.units[u].dy - c.1).powi(2)).sum();
        Some((c, 1.6 * (s / n).sqrt() + 50.0))
    }

    fn tactic_tick(&mut self, m: usize, st: &mut TacState) {
        let (a, b) = self.node_range(2, m);
        if a >= b || self.corps_alive(m) == 0 { return; }
        let Some((oc, ro)) = self.main_body(m) else { return };
        let fac = self.units[a].faction;
        // 가장 가까운 적 군단
        let mut enemy: Option<(usize, (f32, f32), f32)> = None;
        for m2 in 0..self.orders[2].len() {
            if m2 == m || self.corps_alive(m2) == 0 { continue; }
            let (a2, _) = self.node_range(2, m2);
            if self.units[a2].faction == fac { continue; }
            let Some((c2, _)) = self.main_body(m2) else { continue };
            let d = (c2.0 - oc.0).hypot(c2.1 - oc.1);
            if enemy.map_or(true, |e| d < e.2) { enemy = Some((m2, c2, d)); }
        }
        let Some((m2, ec, d)) = enemy else { return };
        let re = self.main_body(m2).map_or(0.0, |x| x.1);
        let gap = d - re - ro;
        let (ux, uy) = if d > 1.0 { ((ec.0 - oc.0) / d, (ec.1 - oc.1) / d) } else { (1.0, 0.0) };
        let (px, py) = (-uy, ux);
        let fe = uy.atan2(ux);   // 적을 바라보는 방향
        // 전열 배치: 작전보다 먼저 한다 (부대 하나하나가 자기 자리로 이동). 모두 도착하거나 20초가 지나면 작전 시작
        if st.deploy == 0 { st.deploy = 1; st.deploy_t0 = st.t; self.deploy_line(m, oc, (ux, uy)); return; }
        if st.deploy == 1 {
            let arrived = (a..b).all(|u| self.unit_alive[u] == 0 || !self.orders[0][u].active);
            if !arrived && st.t - st.deploy_t0 < 20.0 { return; }
            for u in a..b { self.clear_order(0, u); }
            st.deploy = 2; st.started = false;
        }
        // 처음 판단: 시작 상태 기록과 역할 배정
        let gs: Vec<usize> = (a / G1..(b + G1 - 1) / G1).filter(|&k| self.node_frac(k) > 0.0).collect();
        if !st.started {
            st.started = true; st.play_t0 = st.t; st.start = oc; st.axis = (ux, uy); st.d0 = d;
            let mut order: Vec<(f32, usize)> = gs.iter().map(|&k| { let (ka, kb) = self.node_range(1, k); let c = self.group_center(ka, kb).unwrap_or(oc); ((c.0 - oc.0) * px + (c.1 - oc.1) * py, k) }).collect();
            order.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));
            let n = order.len();
            let wing = match st.plan { Plan::Flank => (n as f32 * 0.2).round() as usize, Plan::Pincer => (n as f32 * 0.35).round() as usize, Plan::Feint => (n as f32 * 0.3).round() as usize, _ => 0 };
            for (i, &(_, k)) in order.iter().enumerate() {
                let kk = k % (G2 / G1);
                st.role[kk] = if i < wing { Role::Left } else if i >= n - wing { Role::Right } else { Role::Center };
            }
            if st.plan == Plan::Defend {   // 적에 가까운 쪽이 전열, 먼 쪽 30% 가 예비
                let mut by_front: Vec<(f32, usize)> = gs.iter().map(|&k| { let (ka, kb) = self.node_range(1, k); let c = self.group_center(ka, kb).unwrap_or(oc); ((c.0 - oc.0) * ux + (c.1 - oc.1) * uy, k) }).collect();
                by_front.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));
                let res = (n as f32 * 0.3).round() as usize;
                for (i, &(_, k)) in by_front.iter().enumerate() {
                    st.role[k % (G2 / G1)] = if i < res { Role::Reserve } else { Role::Center };
                    if i < res { self.set_form_node(k, FORM_SQUARE, fe); }   // 예비대는 방진으로 모여 대기
                }
            }
        }
        // (후퇴 수칙은 roe.rs 가 천부장 그룹마다 따로 판단한다: 군단의 retreat_ratio 가 기본값)
        let live: Vec<usize> = gs.iter().copied().filter(|&k| !self.retired_g1.get(k).copied().unwrap_or(false)).collect();
        let role = |st: &TacState, k: usize| st.role[k % (G2 / G1)];
        let sidepos = |s: f32, along: f32, lat: f32| (ec.0 + px * s * lat + ux * along, ec.1 + py * s * lat + uy * along);
        match st.plan {
            Plan::None => {}
            Plan::Charge => {
                for &k in &live { st.stage[k % 10] = 2; self.go(k, true, ec.0, ec.1); }
            }
            Plan::Defend => {
                // 적이 가까워질 때까지 대형을 유지하며 대기. 접근하면 전열이 반격하고, 전열 전력이 떨어지면 예비대 투입
                if st.phase == 0 && gap < 500.0 { st.phase = 1; }
                if st.phase >= 1 {
                    let front: Vec<usize> = live.iter().copied().filter(|&k| role(st, k) != Role::Reserve).collect();
                    let avg = if front.is_empty() { 0.0 } else { front.iter().map(|&k| self.node_frac(k)).sum::<f32>() / front.len() as f32 };
                    if st.phase == 1 && avg < 0.6 { st.phase = 2; }
                    for &k in &live {
                        if role(st, k) == Role::Reserve && st.phase < 2 { continue; }
                        if st.stage[k % 10] != 2 && role(st, k) == Role::Reserve { self.set_form_node(k, FORM_LINE, fe); }   // 투입되면 횡대로 전개
                        st.stage[k % 10] = 2; self.go(k, true, ec.0, ec.1);
                    }
                }
            }
            Plan::Flank | Plan::Pincer => {
                let (lat, behind) = (re + 170.0, if st.plan == Plan::Pincer { re * 0.8 } else { 0.0 });
                let wings_ready;
                for &k in &live {
                    let kk = k % 10;
                    let side = match role(st, k) { Role::Left => -1.0, Role::Right => 1.0, _ => 0.0 };
                    if side == 0.0 { continue; }
                    if st.stage[kk] == 0 { st.stage[kk] = 1; let wp = sidepos(side, behind, lat); st.wp[kk] = wp; self.order_move_node(1, k, wp.0, wp.1); self.set_form_node(k, FORM_COLUMN, (wp.1 - oc.1).atan2(wp.0 - oc.0)); }   // 기동 중에는 종대
                    else if st.stage[kk] == 1 {
                        if !self.orders[1][k].active { st.stage[kk] = 2; self.set_form_node(k, FORM_LINE, fe); self.go(k, true, ec.0, ec.1); }   // 자리 잡음 → 횡대로 전개해 측면에서 공격
                    } else { self.go(k, true, ec.0, ec.1); }
                }
                wings_ready = live.iter().all(|&k| role(st, k) == Role::Center || st.stage[k % 10] == 2);
                // 중앙은 날개가 자리를 잡거나 적이 닥치기 전까지 버티고, 그 뒤 정면 공격
                if st.phase == 0 && (wings_ready || gap < 250.0) { st.phase = 1; }
                if st.phase >= 1 { for &k in &live { if role(st, k) == Role::Center { st.stage[k % 10] = 2; self.go(k, true, ec.0, ec.1); } } }
            }
            Plan::Feint => {
                // 중앙은 물러나며 적을 끌어내고, 날개는 옆에 매복. 시간이 되거나 적이 매복 지점에 닿으면 전원 반격
                let amb = |s: f32| (st.start.0 + st.axis.0 * st.d0 * 0.45 + px * s * (re + 170.0), st.start.1 + st.axis.1 * st.d0 * 0.45 + py * s * (re + 170.0));
                if st.phase == 0 {
                    let near_amb = live.iter().any(|&k| matches!(role(st, k), Role::Left | Role::Right) && { let (ka, kb) = self.node_range(1, k); self.group_center(ka, kb).map_or(false, |c| (c.0 - ec.0).hypot(c.1 - ec.1) < re + 400.0) });
                    if st.t - st.play_t0 > 14.0 || near_amb { st.phase = 1; }
                }
                for &k in &live {
                    let kk = k % 10;
                    match (st.phase, role(st, k)) {
                        (0, Role::Center) => { if st.stage[kk] == 0 { st.stage[kk] = 1; self.order_move_node(1, k, st.start.0 - st.axis.0 * 700.0, st.start.1 - st.axis.1 * 700.0); self.set_form_node(k, FORM_COLUMN, fe + std::f32::consts::PI); } }
                        (0, r) => { let s = if r == Role::Left { -1.0 } else { 1.0 }; let (wx, wy) = amb(s); if st.stage[kk] == 0 { st.stage[kk] = 1; self.order_move_node(1, k, wx, wy); self.set_form_node(k, FORM_SQUARE, fe); } }   // 매복은 방진
                        _ => { if st.stage[kk] != 2 { self.set_form_node(k, FORM_LINE, fe); } st.stage[kk] = 2; self.go(k, true, ec.0, ec.1); }   // 반격: 전원 횡대로 전개
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn duel(pa: Plan, pb: Plan) -> World {
        let mut w = World::new(1);
        w.setup_duel(2500.0);
        w.set_plan(0, pa); w.set_plan(1, pb);
        w
    }
    fn run(w: &mut World, secs: f32) { for _ in 0..(secs * 30.0) as usize { w.update(1.0 / 30.0); } }

    #[test]
    fn duel_setup_faces_two_corps_at_each_other() {
        let mut w = World::new(1);
        w.setup_duel(2500.0);
        let (c0, c1) = (w.group_center(0, 100).unwrap(), w.group_center(100, 200).unwrap());
        assert!((c1.0 - c0.0 - 2500.0).abs() < 1.0 && c0.1.abs() < 1.0 && c1.1.abs() < 1.0);
        assert!(w.units[0].faction == 0 && w.units[199].faction == 1);
        assert_eq!((w.corps_alive(0), w.corps_alive(1)), (10000, 10000));
    }

    /// 방어끼리는 서로 기다리기만 한다. 돌진은 방어 쪽으로 가 교전한다
    /// 전열 배치: 군단이 적을 향한 횡대 전열이 된다 (천부장 그룹 10개가 가로로 나란히, 부대 진형은 횡대)
    #[test]
    fn corps_deploys_into_a_battle_line_facing_the_enemy() {
        let mut w = duel(Plan::Defend, Plan::Defend);
        let spread = |w: &World| { let ys: Vec<f32> = (0..10).map(|k| { let (a, b) = w.node_range(1, k); w.group_center(a, b).unwrap().1 }).collect(); (ys.iter().cloned().fold(f32::MIN, f32::max) - ys.iter().cloned().fold(f32::MAX, f32::min), ys) };
        let before = spread(&w).0;
        run(&mut w, 25.0);
        let (after, ys) = spread(&w);
        assert!(before < 900.0 && after > 1100.0, "정면 폭이 넓어짐: {before:.0} → {after:.0} ({ys:?})");
        let (lines, squares) = ((0..100).filter(|&u| w.units[u].form == 0).count(), (0..100).filter(|&u| w.units[u].form == 2).count());
        assert_eq!((lines, squares), (70, 30), "전열은 횡대, 예비대(30%)는 방진으로 대기");
        let depth = |w: &World, k: usize| { let (a, b) = w.node_range(1, k); (a..b).map(|u| w.units[u].dx).fold(f32::MIN, f32::max) - (a..b).map(|u| w.units[u].dx).fold(f32::MAX, f32::min) };
        assert!(depth(&w, 4) > 250.0 && depth(&w, 4) < 450.0, "한 천부장 그룹은 앞뒤로 줄지어 선 세로줄: 깊이 {:.0}", depth(&w, 4));
        assert!((0..10).all(|k| !w.orders[1][k].active), "대기 중이므로 명령 없음");
    }

    #[test]
    fn defend_waits_and_charge_engages() {
        let mut w = duel(Plan::Defend, Plan::Defend);
        run(&mut w, 45.0);
        assert_eq!(w.stat_deaths, 0, "둘 다 기다림");
        let mut w = duel(Plan::Charge, Plan::Defend);
        run(&mut w, 45.0);
        assert!(w.stat_deaths > 0, "돌진한 쪽이 방어 쪽에 닿아 교전");
    }

    /// 측면 기동: 좌우 날개 천부장 그룹(위·아래 줄)은 정면이 아니라 옆으로 도는 이동 명령을 받고, 중앙은 날개가 자리 잡을 때까지 명령 없이 버틴다
    #[test]
    fn flank_sends_the_wings_around_while_the_center_holds() {
        let mut w = duel(Plan::Flank, Plan::Defend);
        for _ in 0..(40 * 30) { w.update(1.0 / 30.0); if (0..10).any(|k| w.orders[1][k].active) { break; } }   // 전열 배치가 끝나고 작전이 시작될 때까지
        run(&mut w, 1.0);
        let wings: Vec<usize> = (0..10).filter(|&k| w.orders[1][k].active).collect();
        assert_eq!(wings.len(), 4, "날개 2+2 그룹만 명령을 받음: {wings:?}");
        assert!(wings.iter().all(|&k| !w.orders[1][k].attack), "날개는 먼저 교전 없이 기동");
        let ys: Vec<f32> = wings.iter().map(|&k| w.orders[1][k].gy).collect();
        assert!(ys.iter().any(|y| *y < -400.0) && ys.iter().any(|y| *y > 400.0), "위와 아래로 갈라져 돌아감: {ys:?}");
        assert!((0..10).filter(|&k| !wings.contains(&k)).all(|k| !w.orders[1][k].active), "중앙은 대기");
        run(&mut w, 40.0);
        assert!((0..10).all(|k| !w.orders[1][k].active || w.orders[1][k].attack), "날개가 자리를 잡은 뒤에는 모두 공격 명령");
    }

    /// 수칙: 전력이 기준 아래로 떨어진 천부장 그룹은 후퇴한다
    #[test]
    fn a_group_below_the_retreat_ratio_withdraws() {
        let mut w = duel(Plan::Charge, Plan::Defend);
        w.set_retreat_ratio(0, 0.5);
        run(&mut w, 22.0);   // 전열 배치가 끝나고 돌진이 시작될 때까지
        for u in 0..10 { for s in 0..75 { w.hp[u * 100 + s] = 0.0; } w.unit_alive[u] = 25; w.pack_dirty[u] = true; }   // 천부장 그룹 0 의 전력을 25% 로
        for _ in 0..(40 * 30) { w.update(1.0 / 30.0); if w.retired_g1[0] { break; } }   // 교전에 들어가 후퇴가 발동할 때까지 (적과 닿아야 후퇴한다)
        assert!(w.retired_g1[0], "후퇴 발동");
        let x0 = { let (a, b) = w.node_range(1, 0); w.group_center(a, b).unwrap().0 };
        run(&mut w, 6.0);
        let x1 = { let (a, b) = w.node_range(1, 0); w.group_center(a, b).unwrap().0 };
        assert!(x1 < x0 - 100.0, "후퇴 (뒤로 이동): {x0} → {x1}");
        assert!(w.orders[1][0].active && !w.orders[1][0].attack, "후퇴는 교전하지 않는 이동 명령");
    }
}
