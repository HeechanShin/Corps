//! 위계별 동시 명령과 가중합 이동.
//!
//! 명령은 지휘 단위마다 따로 걸린다: 0=부대(백부장), 1=천부장 그룹, 2=만부장 그룹. 서로 다른 위치로 동시에 걸 수 있다.
//! 각 단위의 명령(이동/공격 이동)은 **그 아래 단위의 이동 이유**가 된다:
//! 만부장의 명령 → 천부장·백부장·병사가 움직이는 이유, 천부장의 명령 → 백부장·병사의 이유, 백부장의 명령 → 병사의 이유.
//! 부대(슬롯 앵커)의 이동 = 자기·소속 천부장·소속 만부장 세 단위가 내놓는 **의도 방향의 가중 평균** × 행군 속도.
//! 가중치 `intent_w` = [백부장, 천부장, 만부장] (기본 0.4 / 0.6 / 1.0): 큰 그림은 만부장, 중간은 천부장, 세세한 것은 백부장 방향.
//!
//! 단위 하나의 의도:
//! - 공격 명령 아래(자기나 상위 단위가 공격 명령 중)에서 같은 위계의 타겟이 잡혀 있으면: 타겟 쪽으로 (앞줄이 맞닿으면 정지 = 가중치만 차지)
//! - 아니고 자기에게 이동/공격 명령이 있으면: 목적지 쪽으로 (단위 중심 → 목적지)
//! - 아무것도 없으면 의도 없음
use crate::formation::UNIT_SIZE;
use crate::target::gap;
use crate::world::{Order, World, G1, G2, MARCH_SPEED, SPEED_G1, SPEED_G2, SPEED_UNIT};

const SIZES: [usize; 3] = [1, G1, G2];
/// 진전이 없는 채 이 시간이 지나면 그 명령을 포기한다 (충돌에 막힌 경우)
const STUCK_GIVE_UP: f32 = 1.5;

impl World {
    /// 단위(level 0=부대 1=천부장 2=만부장, idx)에 이동 명령. 구성 부대들은 목적지 방향으로 대형을 돌린다
    pub fn order_move_node(&mut self, level: usize, idx: usize, x: f32, y: f32) { self.issue_order(level, idx, x, y, false); }

    /// 단위에 공격 명령(어택땅): 목적지로 가는 도중 만나는 적과 교전 (이 단위 아래 병사 전원 동원)
    pub fn attack_move_node(&mut self, level: usize, idx: usize, x: f32, y: f32) { self.issue_order(level, idx, x, y, true); }

    pub fn order_move(&mut self, ui: usize, x: f32, y: f32) { self.issue_order(0, ui, x, y, false); }
    pub fn attack_move(&mut self, ui: usize, x: f32, y: f32) { self.issue_order(0, ui, x, y, true); }

    /// 단위의 명령 해제
    pub fn clear_order(&mut self, level: usize, idx: usize) {
        if let Some(o) = self.orders.get_mut(level).and_then(|v| v.get_mut(idx)) { *o = Order::default(); }
        self.sync_orders();
    }

    pub fn clear_all_orders(&mut self) {
        for v in &mut self.orders { for o in v.iter_mut() { *o = Order::default(); } }
        self.sync_orders();
    }

    pub fn order_of(&self, level: usize, idx: usize) -> Option<Order> {
        self.orders.get(level).and_then(|v| v.get(idx)).copied().filter(|o| o.active)
    }

    /// 단위 (level, idx) 가 덮는 부대 번호 범위
    pub fn node_range(&self, level: usize, idx: usize) -> (usize, usize) {
        let s = SIZES[level.min(2)];
        (idx * s, ((idx + 1) * s).min(self.units.len()))
    }

    /// 독립 명령: 상위 단위의 명령 의도를 따르지 않고 이 명령만 따른다 (후퇴·교대)
    pub fn order_solo(&mut self, level: usize, idx: usize, x: f32, y: f32, attack: bool) {
        self.issue_order(level, idx, x, y, attack);
        if let Some(o) = self.orders.get_mut(level).and_then(|v| v.get_mut(idx)) { if o.active { o.solo = true; o.precise = true; } }
        self.sync_orders();
    }

    /// 이 부대가 따르는 가장 높은 지휘 단위 (0=자기 명령만, 1=천부장까지, 2=만부장까지).
    /// 후퇴한 부대/그룹이나 독립 명령을 받은 단위는 상위 의도를 따르지 않는다
    pub(crate) fn top_level(&self, i: usize) -> usize {
        if self.retired_u.get(i).copied().unwrap_or(false) { return 0; }
        if self.orders[0][i].active && self.orders[0][i].solo { return 0; }
        let k = i / G1;
        if self.retired_g1.get(k).copied().unwrap_or(false) { return 1; }
        if self.orders[1][k].active && self.orders[1][k].solo { return 1; }
        2
    }

    fn issue_order(&mut self, level: usize, idx: usize, x: f32, y: f32, attack: bool) {
        if level > 2 { return; }
        let (a, b) = self.node_range(level, idx);
        if a >= b { return; }
        let Some((cx, cy)) = self.group_center(a, b) else { return };
        self.orders[level][idx] = Order { active: true, attack, solo: false, precise: false, gx: x, gy: y, prev: f32::MAX, stuck: 0.0 };
        match level {
            0 => self.units[idx].detached = true,       // 직접 명령한 부대는 지휘관 쪽으로 끌어당기지 않음
            1 => self.g1_detached[idx] = true,
            _ => {}
        }
        let (a_ang, far) = ((y - cy).atan2(x - cx), (x - cx).hypot(y - cy) > 8.0);
        for ui in a..b {
            if self.unit_alive[ui] == 0 { continue; }
            let (form, face) = (self.units[ui].form, self.units[ui].face);
            self.apply_formation(ui, form, if far { a_ang } else { face });
        }
        self.sync_orders();
    }

    /// 부대별 읽기용 미러 갱신: has_goal = 부대·천·만 중 하나라도 명령 중, (gx,gy) = 가장 낮은 단위 명령의 목적지,
    /// attack_cmd = 부대·천·만 중 하나라도 공격 명령 중 (→ 병사 전원 동원)
    pub(crate) fn sync_orders(&mut self) {
        let nu = self.units.len();
        for i in 0..nu {
            let os = [self.orders[0][i], self.orders[1][i / G1], self.orders[2][i / G2]];
            let top = self.top_level(i);
            let u = &mut self.units[i];
            u.attack_cmd = os[..=top].iter().any(|o| o.active && o.attack);   // 후퇴·독립 중인 단위는 상위의 공격 명령으로 병사가 동원되지 않는다
            u.has_goal = os.iter().any(|o| o.active);
            if let Some(o) = os.iter().find(|o| o.active) { u.gx = o.gx; u.gy = o.gy; }
        }
    }

    /// 목적지 (명령이 없으면 현재 앵커)
    pub fn goal(&self, ui: usize) -> (f32, f32) {
        let u = &self.units[ui];
        if u.has_goal { (u.gx, u.gy) } else { (u.dx, u.dy) }
    }

    /// 명령 중인 단위의 [level, 중심x, 중심y, 목적지x, 목적지y, 공격(1/0)] 목록 (화면 표시용)
    pub fn order_lines(&self) -> Vec<f32> {
        let mut out = Vec::new();
        for lvl in 0..3 {
            for (n, o) in self.orders[lvl].iter().enumerate() {
                if !o.active { continue; }
                let (a, b) = self.node_range(lvl, n);
                if let Some((cx, cy)) = self.group_center(a, b) { out.extend_from_slice(&[lvl as f32, cx, cy, o.gx, o.gy, if o.attack { 1.0 } else { 0.0 }]); }
            }
        }
        out
    }

    /// 명령 처리 + 가중합 행군 (매 프레임). 자유 이동(roam) 중에는 wander 가 이동을 맡는다.
    pub(crate) fn update_commands(&mut self, dt: f32) {
        let nu = self.units.len();
        if nu == 0 { return; }
        self.pathing.step();
        let n1 = self.orders[1].len();
        let n2 = self.orders[2].len();
        let tgt = |v: &Vec<i32>, i: usize| v.get(i).copied().unwrap_or(-1);

        // 1) 전멸한 단위의 명령 제거, 단위 중심, 교전 중(busy) 여부
        let mut busy = [vec![false; nu], vec![false; n1], vec![false; n2]];
        for i in 0..nu { busy[0][i] = tgt(&self.targets.unit, i) >= 0 && self.unit_alive[i] > 0; }
        for k in 0..n1 {
            let (a, b) = self.node_range(1, k);
            busy[1][k] = (tgt(&self.targets.g1, k) >= 0) || busy[0][a..b].iter().any(|v| *v);
        }
        for m in 0..n2 {
            let (a, b) = self.node_range(2, m);
            busy[2][m] = (tgt(&self.targets.g2, m) >= 0) || busy[1][a / G1..(b + G1 - 1) / G1].iter().any(|v| *v);
        }
        let mut dirv: [Vec<Option<(f32, f32, bool)>>; 3] = [vec![None; nu], vec![None; n1], vec![None; n2]];   // 흐름장 방향 (단위 방향, 직선 여부)
        // 직전 프레임에 회피(양보)로 느려진 부대가 있는 단위는 진전이 없어도 막힌 것으로 보지 않는다 (줄 서서 기다리는 중)
        self.yielded.resize(nu, false);
        let mut yb = [self.yielded.clone(), vec![false; n1], vec![false; n2]];
        for k in 0..n1 { let (a, b) = self.node_range(1, k); yb[1][k] = yb[0][a..b].iter().any(|v| *v); }
        for m in 0..n2 { let (a, b) = self.node_range(2, m); yb[2][m] = yb[0][a..b].iter().any(|v| *v); }
        let mut cen: [Vec<(f32, f32)>; 3] = [vec![(0.0, 0.0); nu], vec![(0.0, 0.0); n1], vec![(0.0, 0.0); n2]];
        let max_step = MARCH_SPEED * dt;
        for lvl in 0..3 {
            for n in 0..self.orders[lvl].len() {
                let (a, b) = self.node_range(lvl, n);
                let c = self.group_center(a, b);
                let o = &mut self.orders[lvl][n];
                if !o.active { continue; }
                let Some(c) = c else { *o = Order::default(); continue };   // 전멸
                cen[lvl][n] = c;
                let d = (o.gx - c.0).hypot(o.gy - c.1);
                if o.attack && busy[lvl][n] { o.stuck = 0.0; o.prev = f32::MAX; continue; }   // (공격 명령만: 일반 이동은 교전과 무관하게 도착하면 끝)   // 교전 중에는 도착·포기 판정 보류
                if d < 0.5 { *o = Order::default(); continue; }
                // 지형이 있으면 흐름장 방향과 (길을 따라 잰) 남은 거리. 돌아가는 길에서는 직선거리가 늘어도 진전으로 봐야 한다
                let flow = if self.use_path { self.pathing.direction(&self.terrain, ((lvl as u64) << 32) | n as u64, lvl + 1, c.0, c.1, o.gx, o.gy) } else { None };
                let rem = flow.map_or(d, |f| f.2);
                dirv[lvl][n] = flow.map(|f| (f.0, f.1, f.3));
                if rem > o.prev - 0.2 * max_step { if !yb[lvl][n] { o.stuck += dt } } else { o.stuck = 0.0 }
                o.prev = rem;
                if o.stuck > STUCK_GIVE_UP { *o = Order::default(); }
            }
        }

        // 2) 단위별 교전 의도: 공격 명령 아래의 단위가 타겟을 가졌으면 (정규화 방향, 정지는 (0,0)). 앞줄(하위 단위) 간격 기준
        let att2: Vec<bool> = self.orders[2].iter().map(|o| o.active && o.attack).collect();
        let tops: Vec<usize> = (0..nu).map(|i| self.top_level(i)).collect();   // 후퇴·독립 단위는 상위 명령 의도를 따르지 않음
        let att1: Vec<bool> = (0..n1).map(|k| {
            let o1 = self.orders[1][k];
            (o1.active && o1.attack) || (!self.retired_g1.get(k).copied().unwrap_or(false) && !(o1.active && o1.solo) && att2[(k * G1 / G2).min(n2 - 1)])
        }).collect();
        let att0: Vec<bool> = (0..nu).map(|i| {
            let (o0, o1) = (self.orders[0][i], self.orders[1][i / G1]);
            (o0.active && o0.attack) || (tops[i] >= 1 && o1.active && o1.attack) || (tops[i] >= 2 && att2[i / G2])
        }).collect();
        let ratio = [SPEED_UNIT / MARCH_SPEED, SPEED_G1 / MARCH_SPEED, SPEED_G2 / MARCH_SPEED];   // 교전 접근은 단위별 걸음 속도 (자유 이동·자동 접근과 같은 속도)
        let mut eng: [Vec<Option<(f32, f32)>>; 3] = [vec![None; nu], vec![None; n1], vec![None; n2]];
        if self.collider.h[0].len() == nu {
            let attn = [&att0, &att1, &att2];
            for lvl in 0..3 {
                let hl = &self.collider.h[lvl];
                let tv = match lvl { 0 => &self.targets.unit, 1 => &self.targets.g1, _ => &self.targets.g2 };
                for e in 0..hl.len().min(attn[lvl].len()) {
                    if !attn[lvl][e] { continue; }
                    let t = tgt(tv, e);
                    if t < 0 || t as usize >= hl.len() { continue; }
                    let t = t as usize;
                    let (he, ht) = (hl[e], hl[t]);
                    if he.2 < 0.0 || ht.2 < 0.0 { continue; }
                    // 접근 방향의 기준점: 부대는 자기 외곽 원 중심 → 타겟 중심. 그룹·군단은 **가장 가까운 하위 단위 쌍**(내 앞줄 → 적 앞줄)의 중심.
                    // (흩어진 부대 때문에 커진 외곽 원의 중심을 향하면, 겹쳐 있는 두 그룹이 서로의 어긋난 중심을 쫓아 끝없이 같은 방향으로 이동한다)
                    let (g, from, to) = if lvl == 0 { (gap(he, ht), (he.0, he.1), (ht.0, ht.1)) } else {
                        let ch = &self.collider.h[lvl - 1];
                        let mut best = (f32::INFINITY, (he.0, he.1), (ht.0, ht.1));
                        for p in e * 10..((e + 1) * 10).min(ch.len()) { for q in t * 10..((t + 1) * 10).min(ch.len()) {
                            if ch[p].2 >= 0.0 && ch[q].2 >= 0.0 { let gg = gap(ch[p], ch[q]); if gg < best.0 { best = (gg, (ch[p].0, ch[p].1), (ch[q].0, ch[q].1)); } }
                        } }
                        best
                    };
                    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
                    let d = dx.hypot(dy);
                    // 장애물에 가로막혀 직선으로 갈 수 없으면 흐름장 방향으로 돌아서 접근 (그 위계가 지날 수 있는 길로)
                    let flow = if g > 0.0 && self.use_path { self.pathing.direction(&self.terrain, (1u64 << 40) | ((lvl as u64) << 32) | e as u64, lvl + 1, from.0, from.1, to.0, to.1) } else { None };
                    if let Some((ux, uy, _, false)) = flow { eng[lvl][e] = Some((ux * ratio[lvl], uy * ratio[lvl])); continue; }
                    // 부대(백) 단위는 병사들이 실제로 맞붙었을 때(타겟과 10px 안으로 붙은 병사가 8명 이상) 멈춘다. 외곽 원이 닿았다고 멈추면
                    // 횡대처럼 넓은 대형은 원만 닿고 병사끼리는 100px 넘게 떨어진 채 서로 못 치는 교착이 생긴다.
                    let soldiers_in_contact = if lvl == 0 {
                        let f = self.units[e].first;
                        (f..f + crate::formation::UNIT_SIZE).filter(|&s| self.alive(s) && self.targets.soldier.get(s).map_or(false, |&t| t >= 0 && {
                            let t = t as usize; (self.sx[s] - self.sx[t]).hypot(self.sy[s] - self.sy[t]) < 10.0f32.max(self.range_of_soldier(s)) })).count()
                    } else { 0 };
                    // 그룹·군단 단위도 마찬가지: 소속 부대 중 실제로 교전 중인(타겟을 잡은) 부대가 하나라도 있어야 멈춘다.
                    // (흩어진 부대 때문에 외곽 원이 커져 먼 적과 "닿은" 것으로 계산되면, 아무도 안 싸우는데 그룹 전체가 멈춰 대치하는 교착이 생긴다)
                    let unit_contact = lvl > 0 && {
                        let (ua, ub) = ((e * SIZES[lvl]).min(nu), ((e + 1) * SIZES[lvl]).min(nu));
                        (ua..ub).any(|u| self.targets.unit.get(u).map_or(false, |t| *t >= 0) && self.unit_alive[u] > 0)
                    };
                    let m = if d < 1e-3 { 0.0 }
                        else if lvl == 0 && soldiers_in_contact >= 8 { 0.0 }
                        else if g <= 0.0 { if lvl == 0 { 0.5 * ratio[lvl] / d } else if unit_contact { 0.0 } else { 0.5 * ratio[lvl] / d } }     // 원이 닿았어도 아직 아무도 안 싸우면 천천히 더 붙는다
                        else { (g / max_step).min(ratio[lvl]) / d };                               // 앞줄이 맞닿는 지점에서 정확히 멈춤
                    eng[lvl][e] = Some((dx * m, dy * m));
                }
            }
        }

        // 3) 부대별 가중합: 의도 방향 Σ w·dir / Σ w (정지 의도는 가중치만 차지) × 행군 속도
        let w = self.intent_w;
        let mut vel = vec![(0.0f32, 0.0f32); nu];
        for i in 0..nu {
            if self.unit_alive[i] == 0 { continue; }
            let (mut sx, mut sy, mut sw) = (0.0f32, 0.0f32, 0.0f32);
            for lvl in 0..=tops[i] {
                let n = i / SIZES[lvl];
                if let Some((dx, dy)) = eng[lvl][n] { sx += w[lvl] * dx; sy += w[lvl] * dy; sw += w[lvl]; continue; }
                let o = self.orders[lvl][n];
                if !o.active { continue; }
                if let Some((ux, uy, false)) = dirv[lvl][n] { sx += w[lvl] * ux; sy += w[lvl] * uy; sw += w[lvl]; continue; }   // 장애물을 돌아가는 길: 흐름장 방향
                let c = cen[lvl][n];
                let (dx, dy) = (o.gx - c.0, o.gy - c.1);
                let d = dx.hypot(dy);
                if d > 1e-4 {
                    let m = (d / max_step).min(1.0) / d;   // 마지막 걸음은 목적지에 정확히 멈춤
                    sx += w[lvl] * dx * m; sy += w[lvl] * dy * m;
                }
                sw += w[lvl];
            }
            if sw > 0.0 && (sx != 0.0 || sy != 0.0) {
                let k = max_step / sw * self.terrain.speed_at(self.units[i].dx, self.units[i].dy);   // 진흙·늪에서는 느려짐
                vel[i] = (sx * k, sy * k);
            }
        }
        // 4) 국소 회피: 아군 부대끼리 부딪힐 것 같으면 비켜 가고, 앞이 막혀 있으면 속도를 맞춘다. 그 다음 이동 적용
        let mut yielded = vec![false; nu];
        if self.local_avoid { self.avoid_units(&mut vel, dt, &mut yielded); }
        self.yielded = yielded;
        for i in 0..nu { if vel[i] != (0.0, 0.0) { self.shift_units(i, i + 1, vel[i].0, vel[i].1, false); } }
        let _ = UNIT_SIZE;
        self.sync_orders();
    }
}

/// 회피 파라미터: 부대 회피 반지름(px), 예측 시간(초), 양보를 시작하는 앞 간격
const AV_R: f32 = 22.0;
const AV_T: f32 = 1.2;
const AV_CELL: f32 = 200.0;   // 탐색 범위(look≈164)보다 커야 어느 방향이든 look 안의 이웃을 빠짐없이 본다 (작으면 칸 안 위치에 따라 앞·뒤 탐색 거리가 달라져 좌우 편향)

impl World {
    /// 부대 i 에서 radius 안에 적 부대가 있는가 (회피용 격자 사용: 칸 200px)
    fn enemy_within(&self, i: usize, radius: f32, grid: &std::collections::HashMap<(i32, i32), Vec<u32>>) -> bool {
        let u = &self.units[i];
        let (cx, cy) = ((u.dx / AV_CELL).floor() as i32, (u.dy / AV_CELL).floor() as i32);
        let n = (radius / AV_CELL).ceil() as i32;
        for gy in cy - n..=cy + n { for gx in cx - n..=cx + n {
            let Some(cell) = grid.get(&(gx, gy)) else { continue };
            for &j in cell { let j = j as usize; if self.units[j].faction != u.faction && (self.units[j].dx - u.dx).hypot(self.units[j].dy - u.dy) < radius { return true; } }
        } }
        false
    }

    /// 국소 회피 (아군 부대끼리). vel = 부대별 이번 프레임 이동량(px/프레임). 방향을 비껴 틀고, 앞 부대가 느리면 속도를 맞춘다.
    /// 양보는 목적지까지 남은 거리가 먼 쪽이 한다 (앞서 가는 쪽이 우선). 멈춰 선 부대는 장애물처럼 비켜 간다.
    /// yielded[i] = 이번 프레임 앞 부대 때문에 느려졌는가 (대기 중이라 명령 포기 판정에서 제외하기 위함)
    pub(crate) fn avoid_units(&self, vel: &mut [(f32, f32)], dt: f32, yielded: &mut [bool]) {
        let nu = self.units.len();
        use std::collections::HashMap;
        let mut grid: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for i in 0..nu {
            if self.unit_alive[i] == 0 { continue; }
            let u = &self.units[i];
            grid.entry(((u.dx / AV_CELL).floor() as i32, (u.dy / AV_CELL).floor() as i32)).or_default().push(i as u32);
        }
        // 목적지까지 남은 거리 (명령이 없으면 0 = 가장 우선: 서 있는 부대는 비켜 가야 하는 장애물)
        let goal_d: Vec<f32> = (0..nu).map(|i| { let u = &self.units[i]; if u.has_goal { (u.gx - u.dx).hypot(u.gy - u.dy) } else { 0.0 } }).collect();
        let dmin = 2.0 * AV_R;
        let look = AV_T * crate::world::MARCH_SPEED + dmin;
        let inv = 1.0 / dt.max(1e-4);
        let orig: Vec<(f32, f32)> = vel.to_vec();
        for i in 0..nu {
            let (ox, oy) = orig[i];
            let speed = (ox * ox + oy * oy).sqrt() * inv;
            if speed < 1e-3 || self.unit_alive[i] == 0 { continue; }
            if self.targets.unit.get(i).map_or(false, |t| *t >= 0) { continue; }   // 교전 중인 부대는 회피하지 않는다 (회피는 행군 중 교통 정리용)
            // 정밀 배치 명령(전열 배치, 교대, 후퇴)을 수행 중인 부대는 회피하지 않는다: 회피의 옆걸음·감속이 자리 도착을 막아
            // 배치가 흐트러진 채 끝나면(자리에 못 서고 명령을 포기) 이후 전투가 끝나지 않는 일이 잦았다 (24판 기준 종결 실패 20→6)
            if self.orders[0][i].active && self.orders[0][i].precise { continue; }
            // 전투 지역(적 부대가 1200px 안)에서는 회피하지 않는다: 회피는 아군끼리의 행군 교통 정리용이고, 교전·추격 구간에서는
            // 옆걸음과 줄 서기가 접촉을 늦춰 전투가 끝나지 않았다 (28판 기준 종결 실패 23→1, 회피를 끈 경우와 같음)
            if self.enemy_within(i, 1200.0, &grid) { continue; }
            let (dx, dy) = (ox * inv / speed, oy * inv / speed);
            let (vx, vy) = (dx * speed, dy * speed);
            let (ui, fi) = (&self.units[i], self.units[i].faction);
            let (cx, cy) = ((ui.dx / AV_CELL).floor() as i32, (ui.dy / AV_CELL).floor() as i32);
            let (mut lx, mut ly, mut scale) = (0.0f32, 0.0f32, 1.0f32);
            for gy in cy - 1..=cy + 1 { for gx in cx - 1..=cx + 1 {
                let Some(cell) = grid.get(&(gx, gy)) else { continue };
                for &j in cell {
                    let j = j as usize;
                    if j == i || self.units[j].faction != fi { continue; }
                    let (px, py) = (self.units[j].dx - ui.dx, self.units[j].dy - ui.dy);
                    let d = px.hypot(py);
                    if d > look || d < 1e-3 { continue; }
                    let (jvx, jvy) = (orig[j].0 * inv, orig[j].1 * inv);
                    // 같은 속도로 함께 가는 부대(같은 대형·같은 명령)는 서로 신경 쓰지 않는다 (대형은 응집·충돌이 맡는다)
                    if (vx - jvx).hypot(vy - jvy) < 0.1 * speed + 2.0 && d > dmin { continue; }
                    // 서 있는 아군은 비켜 갈 대상이 아니다 (지나가는 부대가 밀어내는 것은 부대 충돌이 맡는다: 대형이 흐트러지지 않게)
                    if (jvx * jvx + jvy * jvy).sqrt() < 0.05 * speed + 1.0 { continue; }
                    let closing = ((vx - jvx) * px + (vy - jvy) * py) / d;
                    let gap = d - dmin;
                    let t = if gap <= 0.0 { 0.0 } else if closing > 1.0 { gap / closing } else { f32::INFINITY };
                    if t < AV_T {
                        // 비켜 가기: 이웃이 있는 쪽의 반대 방향으로 옆걸음. 정면이면 모두 같은 쪽(시계 방향)으로 비껴 서로 오른쪽으로 지나간다
                        let cross = dx * py - dy * px;
                        let sgn = if cross.abs() < 0.15 * d { 1.0 } else if cross > 0.0 { 1.0 } else { -1.0 };
                        let (nx, ny) = (dy * sgn, -dx * sgn);
                        let w = 1.0 - t / AV_T;
                        lx += nx * w; ly += ny * w;
                    }
                    // 줄 서기: 앞에 있고 (우선권이 있고) 가까우면 그 부대의 진행 속도에 맞춘다. 간격이 0이면 정지
                    let ahead = (dx * px + dy * py) / d;
                    // (서 있는 부대는 줄 서서 기다릴 대상이 아니라 비켜 갈 장애물: 거의 닿았을 때만 멈춘다)
                    let jspeed = (jvx * jvx + jvy * jvy).sqrt();
                    if ahead > 0.6 && gap < 70.0 && jspeed > 0.25 * speed {
                        let prio = goal_d[j] < goal_d[i];
                        if prio {
                            let lead = (jvx * dx + jvy * dy).max(0.0);
                            let allowed = lead + gap.max(0.0) * 1.5;
                            scale = scale.min((allowed / speed).clamp(0.0, 1.0));
                        }
                    }
                }
            } }
            let (mut nx, mut ny) = (dx + lx * 0.9, dy + ly * 0.9);
            let n = nx.hypot(ny);
            if n > 1e-4 { nx /= n; ny /= n; } else { nx = dx; ny = dy; }
            yielded[i] = scale < 0.7;
            vel[i] = (nx * speed * scale * dt, ny * speed * scale * dt);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anchors(w: &World, n: usize) -> Vec<(f32, f32)> { (0..n).map(|i| (w.units[i].dx, w.units[i].dy)).collect() }
    const FAR: f32 = 1.0e6;

    /// 가중합: 만부장(동쪽, 1.0) + 천부장0(북쪽, 0.6) + 부대0(서쪽, 0.4). 부대마다 소속에 따라 받는 이유가 다르다.
    #[test]
    fn unit_velocity_is_the_weighted_average_of_the_intents_of_its_own_chain_of_command() {
        let mut w = World::new(1);
        w.spawn(20); w.roam = false; w.soldier_collision = false;
        let c = w.group_center(0, 20).unwrap();
        w.order_move_node(2, 0, c.0 + FAR, c.1);   // 만부장: 동쪽
        w.order_move_node(1, 0, c.0, c.1 - FAR);   // 천부장 0: 북쪽 (y 감소)
        w.order_move_node(0, 0, c.0 - FAR, c.1);   // 부대 0: 서쪽
        let before = anchors(&w, 20);
        w.update(1.0 / 60.0);
        let step = MARCH_SPEED / 60.0;
        let v = |i: usize| ((w.units[i].dx - before[i].0) / step, (w.units[i].dy - before[i].1) / step);
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 0.08 && (a.1 - b.1).abs() < 0.08;
        // 부대 0: 세 명령 모두 (동 1.0, 북 0.6, 서 0.4) → x = (1.0 − 0.4)/2.0, y = −0.6/2.0
        assert!(near(v(0), (0.3, -0.3)), "부대 0 {:?}", v(0));
        // 부대 1: 같은 천부장 소속, 부대 명령 없음 → (동 1.0, 북 0.6)/1.6
        assert!(near(v(1), (0.625, -0.375)), "부대 1 {:?}", v(1));
        // 부대 10: 다른 천부장 소속 → 만부장 명령만: 정동
        assert!(near(v(10), (1.0, 0.0)), "부대 10 {:?}", v(10));
        // 가중치를 바꾸면 결과도 바뀐다 (천부장 가중치 0 → 부대 1 은 정동)
        let mut w2 = World::new(1);
        w2.spawn(20); w2.roam = false; w2.soldier_collision = false; w2.intent_w = [0.4, 0.0, 1.0];
        w2.order_move_node(2, 0, c.0 + FAR, c.1);
        w2.order_move_node(1, 0, c.0, c.1 - FAR);
        let b2 = anchors(&w2, 20);
        w2.update(1.0 / 60.0);
        let (vx, vy) = ((w2.units[1].dx - b2[1].0) / step, (w2.units[1].dy - b2[1].1) / step);
        assert!(near((vx, vy), (1.0 / 1.0, 0.0)), "천부장 가중치 0: ({vx}, {vy})");
    }

    /// 서로 다른 두 군단에 서로 다른 목적지를 동시에 준다
    #[test]
    fn two_corps_can_march_to_different_places_at_the_same_time() {
        let mut w = World::new(1);
        w.spawn(200); w.roam = false; w.soldier_collision = false;
        let (c0, c1) = (w.group_center(0, 100).unwrap(), w.group_center(100, 200).unwrap());
        w.order_move_node(2, 0, c0.0 - 300.0, c0.1);
        w.order_move_node(2, 1, c1.0, c1.1 + 300.0);
        assert!(w.units[0].has_goal && w.units[150].has_goal);
        for _ in 0..(60 * 2) { w.update(1.0 / 60.0); }
        let (d0, d1) = (w.group_center(0, 100).unwrap(), w.group_center(100, 200).unwrap());
        assert!(d0.0 < c0.0 - 100.0 && (d0.1 - c0.1).abs() < 5.0, "군단 0 은 서쪽으로: {:?} → {:?}", c0, d0);
        assert!(d1.1 > c1.1 + 100.0 && (d1.0 - c1.0).abs() < 5.0, "군단 1 은 남쪽으로: {:?} → {:?}", c1, d1);
    }

    /// 천부장 단위 명령: 도착하면 명령이 끝나고, 도중에 대형(부대들의 상대 위치)이 유지된다
    #[test]
    fn a_node_order_keeps_the_formation_and_clears_itself_on_arrival() {
        let mut w = World::new(1);
        w.spawn(20); w.roam = false; w.soldier_collision = false;
        let other0 = w.units[10].dx;
        let c = w.group_center(0, 10).unwrap();
        let rel0: Vec<(f32, f32)> = (0..10).map(|i| (w.units[i].dx - c.0, w.units[i].dy - c.1)).collect();
        let goal = (c.0 + 400.0, c.1 + 300.0);
        w.order_move_node(1, 0, goal.0, goal.1);
        assert!(w.order_of(1, 0).is_some());
        for _ in 0..(60 * 4) { w.update(1.0 / 60.0); }
        assert!(w.order_of(1, 0).is_some(), "500px 거리는 4초에 도착 못 함");
        for _ in 0..(60 * 3) { w.update(1.0 / 60.0); }
        assert!(w.order_of(1, 0).is_none(), "도착하면 명령 종료");
        assert!(w.units[0..10].iter().all(|u| !u.has_goal));
        let d = w.group_center(0, 10).unwrap();
        assert!((d.0 - goal.0).hypot(d.1 - goal.1) < 1.0, "중심 도착 {:?} / {:?}", d, goal);
        for i in 0..10 {
            let (rx, ry) = (w.units[i].dx - d.0, w.units[i].dy - d.1);
            assert!((rx - rel0[i].0).hypot(ry - rel0[i].1) < 4.0, "부대 {i} 상대 위치 유지 ({rx},{ry}) vs {:?}", rel0[i]);
        }
        // 다른 천부장 그룹은 영향을 받지 않음
        assert!((w.units[10].dx - other0).abs() < 40.0, "{} vs {other0}", w.units[10].dx);
    }

    /// 천부장 단위 공격 명령: 소속 부대 모두가 공격 명령을 받고(병사 전원 동원), 적을 만나면 천부장 그룹이 멈춰 교전한다
    #[test]
    fn a_group_attack_order_commits_every_unit_and_engages_the_enemy_group() {
        let build = || {
            let mut w = World::new(1);
            w.spawn(20); w.roam = false;
            for i in 0..10 { w.set_faction(i, 0); }
            for i in 10..20 { w.set_faction(i, 1); }
            w
        };
        let mut w = build();
        w.attack_move_node(1, 0, 3000.0, 400.0);
        assert!((0..10).all(|i| w.units[i].attack_cmd) && (10..20).all(|i| !w.units[i].attack_cmd));
        let x0 = w.group_center(0, 10).unwrap().0;
        let mut auto = build();
        for _ in 0..(60 * 15) { w.update(1.0 / 60.0); auto.update(1.0 / 60.0); }
        let x1 = w.group_center(0, 10).unwrap().0;
        assert!(w.stat_deaths > 0, "교전이 일어남");
        assert!(x1 < x0 + 400.0, "교전하느라 목적지(3000)로 가지 못함: {x0} → {x1}");
        let part = |w: &World| (0..1000).filter(|&i| w.atk_done[i] > 0).count();
        assert!(part(&w) > part(&auto) + 100, "공격 명령은 병사를 더 많이 동원: 명령 {} vs 자동 전투 {}", part(&w), part(&auto));
    }

    /// 국소 회피: 마주 오는 아군 부대 둘이 서로 비켜 지나간다 (회피가 없으면 서로 파고든다)
    #[test]
    fn allied_units_head_on_sidestep_each_other() {
        let run = |avoid: bool| {
            let mut w = World::new(1);
            w.spawn(20); w.roam = false; w.soldier_collision = false; w.local_avoid = avoid;
            for i in 0..20 { w.set_faction(i, 0); }
            // 서로 다른 천부장 그룹의 두 부대를 한 줄 위에 마주 세운다
            let (ax, ay) = (w.units[0].dx, w.units[0].dy);
            let (bx, by) = (w.units[10].dx, w.units[10].dy);
            w.shift_units(10, 11, ax - bx + 400.0, ay - by, true);
            let (bx, by) = (w.units[10].dx, w.units[10].dy);
            w.order_move(0, bx, by);
            w.order_move(10, ax, ay);
            let mut min_d = f32::MAX;
            for _ in 0..(60 * 8) {
                w.update(1.0 / 60.0);
                min_d = min_d.min((w.units[0].dx - w.units[10].dx).hypot(w.units[0].dy - w.units[10].dy));
            }
            (min_d, w.units[0].dx - ax, w.units[10].dx - bx)
        };
        let (on, a_dx, b_dx) = run(true);
        let (off, _, _) = run(false);
        assert!(on > off + 8.0, "회피가 있으면 더 멀리서 지나감: 회피 {on:.1} / 없음 {off:.1}");
        assert!(a_dx > 300.0 && b_dx < -300.0, "둘 다 진행은 계속함 ({a_dx}, {b_dx})");
    }

    /// 좁은 틈 앞에서 줄을 서서 차례로 지나간다: 서로 파고들어 한 덩어리로 겹치지 않고, 명령을 포기하지 않고 전원 통과한다
    #[test]
    fn units_queue_at_a_gap_and_all_get_through() {
        use crate::terrain::KIND_LARGE;
        let mut w = World::new(1);
        w.spawn(10); w.roam = false; w.soldier_collision = false;
        for i in 0..10 { w.set_faction(i, 0); }
        let (x, y) = (w.units[0].dx, w.units[0].dy);
        w.terrain.paint_rect(x + 500.0, y - 3000.0, x + 560.0, y + 40.0, KIND_LARGE);
        w.terrain.paint_rect(x + 500.0, y + 170.0, x + 560.0, y + 4000.0, KIND_LARGE);   // 130px 틈
        w.terrain.rebuild();
        for i in 0..10 { w.order_move(i, x + 1000.0, y + 20.0 + i as f32 * 28.0); }
        let mut min_d = f32::MAX;
        for _ in 0..(60 * 60) {
            w.update(1.0 / 60.0);
            for i in 0..10 { for j in i + 1..10 {
                min_d = min_d.min((w.units[i].dx - w.units[j].dx).hypot(w.units[i].dy - w.units[j].dy));
            } }
        }
        let through = (0..10).filter(|&i| w.units[i].dx > x + 600.0).count();
        assert_eq!(through, 10, "전원 틈 통과 (통과 {through}/10)");
        assert!(min_d > 20.0, "한 점에 겹치지 않음 (최소 거리 {min_d})");
    }

    #[test]
    fn avoidance_cost_with_many_moving_units() {
        let mut w = World::new(1);
        w.spawn(3000); w.roam = false; w.soldier_collision = false; w.attack = false; w.targeting = false;
        for i in 0..3000 { let (x, y) = (w.units[i].dx, w.units[i].dy); w.order_move(i, x + 600.0, y + 300.0); }
        for avoid in [false, true] {
            w.local_avoid = avoid;
            let s = std::time::Instant::now();
            for _ in 0..20 { w.update(1.0 / 60.0); }
            println!("회피 {avoid}: 3000부대(30만) 이동 중 프레임 {:?}", s.elapsed() / 20);
        }
    }

    /// 교전 접근도 흐름장을 탄다: 벽 너머의 적을 타겟으로 잡아도 직선으로 가다 막히지 않고 틈을 돌아가 교전한다
    #[test]
    fn engagement_approach_goes_around_a_wall_to_reach_the_enemy() {
        use crate::terrain::KIND_LARGE;
        let run = |flow: bool| {
            let mut w = World::new(1);
            w.spawn(2); w.roam = false;
            w.set_faction(0, 0); w.set_faction(1, 1);
            w.set_default_range(1, 500.0);            // 부대 타겟 범위 500: 벽 너머의 적도 보임
            w.use_path = flow;
            let (x, y) = (w.units[0].dx, w.units[0].dy);
            // B 를 벽 건너편 같은 높이에 둔다. 벽에는 아래쪽(y+450)에만 틈
            let (bx, by) = (w.units[1].dx, w.units[1].dy);
            w.shift_units(1, 2, x + 300.0 - bx, y - by, true);
            w.terrain.paint_rect(x + 120.0, y - 3000.0, x + 180.0, y + 350.0, KIND_LARGE);
            w.terrain.paint_rect(x + 120.0, y + 600.0, x + 180.0, y + 4000.0, KIND_LARGE);
            w.terrain.rebuild();
            w.attack_move(0, x + 900.0, y);
            for _ in 0..(60 * 60) { w.update(1.0 / 60.0); }
            (w.stat_deaths, w.unit_alive[1])
        };
        let (d_on, b_on) = run(true);
        let (d_off, _) = run(false);
        assert_eq!(d_off, 0, "흐름장이 없으면 벽 앞에서 막혀 교전하지 못함");
        assert!(d_on > 0 && b_on < 100, "흐름장이 있으면 틈을 돌아가 교전 (사망 {d_on}, B 생존 {b_on})");
    }
}
