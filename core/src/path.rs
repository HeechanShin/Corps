//! 흐름장(flow field) 길찾기. 지형은 고정이므로 목적지마다 한 번 계산한 거리장을 같은 위계의 모든 이동 주체가 공유한다
//! (A* 처럼 부대마다 탐색하지 않는다: 목적지 하나에 100개 부대가 가도 탐색은 1번).
//!
//! 위계별로 따로 만든다 (부대 16px 칸 / 천부장 32px / 만부장 64px). 칸이 통과 가능한지는 그 위계의 이동 주체가 들어갈 수 있는지
//! (장애물과의 여유 ≥ 대표 반지름)로 정하므로, 군단은 군단이 들어갈 만한 길로만 흐르고 부대는 좁은 틈도 지난다.
//! 비용은 8방향 다익스트라, 진흙·늪은 느린 만큼 비싸다.
//! 사용: 목적지까지 직선 시야가 열려 있으면 그대로 직진, 아니면 거리장의 내리막 방향 (이웃 칸 기울기의 합으로 부드럽게).
use crate::terrain::{Terrain, CELL};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// 위계별 길찾기 격자 배수 (8px 기준) / 이동 주체의 대표 반지름
const FACTOR: [usize; 4] = [2, 2, 4, 8];
pub const PATH_R: [f32; 4] = [0.0, 30.0, 140.0, 380.0];
const INF: u32 = u32::MAX;
const CACHE: usize = 24;

struct Grid { w: usize, h: usize, cs: f32, ok: Vec<bool>, cost: Vec<u32>, ver: u32 }
struct Flow { lvl: usize, goal: usize, dist: Vec<u32>, ver: u32, used: u64 }

#[derive(Default)]
pub struct Pather {
    grids: [Option<Grid>; 4],
    flows: Vec<Flow>,
    tick: u64,
    /// 직전까지 계산한 흐름장 수 (비용 확인용)
    pub computed: u64,
}

impl Pather {
    fn grid(&mut self, t: &Terrain, lvl: usize) -> &Grid {
        let stale = self.grids[lvl].as_ref().map_or(true, |g| g.ver != t.version);
        if stale {
            let f = FACTOR[lvl];
            let cs = CELL * f as f32;
            let (w, h) = ((t.w + f - 1) / f, (t.h + f - 1) / f);
            let mut ok = vec![true; w * h];
            let mut cost = vec![10u32; w * h];
            let lm = lvl.max(1);
            for y in 0..h { for x in 0..w {
                let (px, py) = ((x as f32 + 0.5) * cs, (y as f32 + 0.5) * cs);
                if t.blocked(lm, px, py, PATH_R[lm]) { ok[y * w + x] = false; }
                let sp = t.speed_at(px, py);
                cost[y * w + x] = (10.0 / sp).round() as u32;
            } }
            self.grids[lvl] = Some(Grid { w, h, cs, ok, cost, ver: t.version });
            self.flows.retain(|f| f.lvl != lvl);
        }
        self.grids[lvl].as_ref().unwrap()
    }

    fn cell_of(g: &Grid, x: f32, y: f32) -> Option<usize> {
        if x < 0.0 || y < 0.0 { return None; }
        let (cx, cy) = ((x / g.cs) as usize, (y / g.cs) as usize);
        if cx >= g.w || cy >= g.h { None } else { Some(cy * g.w + cx) }
    }

    /// 그 위계에서 (x0,y0)→(x1,y1) 직선이 전부 통과 가능한가
    fn line_clear(g: &Grid, x0: f32, y0: f32, x1: f32, y1: f32) -> bool {
        let (dx, dy) = (x1 - x0, y1 - y0);
        let n = (dx.hypot(dy) / (g.cs * 0.5)).ceil().max(1.0) as usize;
        (0..=n).all(|k| {
            let t = k as f32 / n as f32;
            Self::cell_of(g, x0 + dx * t, y0 + dy * t).map_or(true, |c| g.ok[c])
        })
    }

    fn flow_index(&mut self, t: &Terrain, lvl: usize, gx: f32, gy: f32) -> Option<usize> {
        self.grid(t, lvl);
        let g = self.grids[lvl].as_ref().unwrap();
        // 목적지를 거친 격자(칸 여러 개)로 뭉쳐서 흐름장을 공유한다: 적을 쫓는 목적지는 매 프레임 조금씩 움직여서, 칸 단위로 쪼개면
        // 거의 같은 흐름장을 계속 새로 계산하게 된다 (60초 시뮬레이션에 700회). 최종 접근은 직선 시야가 열리면 직선이라 오차는 문제없다.
        let q = [4usize, 4, 4, 2][lvl.min(3)];
        let mut goal = {
            let c = Self::cell_of(g, gx, gy)?;
            let (cx, cy) = ((c % g.w) / q * q + q / 2, (c / g.w) / q * q + q / 2);
            (cy.min(g.h - 1)) * g.w + cx.min(g.w - 1)
        };
        if !g.ok[goal] {                    // 목적지가 막힌 칸이면 가장 가까운 통과 가능한 칸으로
            let (cx, cy) = ((goal % g.w) as i32, (goal / g.w) as i32);
            let mut found = None;
            'r: for r in 1..=40i32 { for dy in -r..=r { for dx in -r..=r {
                if dx.abs().max(dy.abs()) != r { continue; }
                let (nx, ny) = (cx + dx, cy + dy);
                if nx < 0 || ny < 0 || nx >= g.w as i32 || ny >= g.h as i32 { continue; }
                let n = ny as usize * g.w + nx as usize;
                if g.ok[n] { found = Some(n); break 'r; }
            } } }
            goal = found?;
        }
        self.tick += 1;
        if let Some(i) = self.flows.iter().position(|f| f.lvl == lvl && f.goal == goal && f.ver == t.version) {
            self.flows[i].used = self.tick;
            return Some(i);
        }
        let g = self.grids[lvl].as_ref().unwrap();
        let (w, h) = (g.w, g.h);
        let mut dist = vec![INF; w * h];
        let mut heap = BinaryHeap::new();
        dist[goal] = 0; heap.push(Reverse((0u32, goal)));
        while let Some(Reverse((d, p))) = heap.pop() {
            if d > dist[p] { continue; }
            let (px, py) = ((p % w) as i32, (p / w) as i32);
            for dy in -1i32..=1 { for dx in -1i32..=1 {
                if dx == 0 && dy == 0 { continue; }
                let (nx, ny) = (px + dx, py + dy);
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 { continue; }
                let n = ny as usize * w + nx as usize;
                if !g.ok[n] { continue; }
                if dx != 0 && dy != 0 && (!g.ok[py as usize * w + nx as usize] || !g.ok[ny as usize * w + px as usize]) { continue; }   // 모서리 끼어 통과 금지
                let step = if dx != 0 && dy != 0 { 14 } else { 10 };
                let nd = d + step * (g.cost[p] + g.cost[n]) / 20;
                if nd < dist[n] { dist[n] = nd; heap.push(Reverse((nd, n))); }
            } }
        }
        self.computed += 1;
        if self.flows.len() >= CACHE {
            let old = self.flows.iter().enumerate().min_by_key(|(_, f)| f.used).map(|(i, _)| i).unwrap();
            self.flows.swap_remove(old);
        }
        self.flows.push(Flow { lvl, goal, dist, ver: t.version, used: self.tick });
        Some(self.flows.len() - 1)
    }

    /// 위계 lvl(0/1=부대, 2=천부장, 3=만부장) 주체가 (x,y)에서 (gx,gy)로 가는 방향과 남은 거리.
    /// 반환: (단위 방향 x, y, 남은 길이(px), 직선인가). 지형이 없거나 흐름장이 없는 곳이면 None (호출자가 직선으로)
    pub fn direction(&mut self, t: &Terrain, lvl: usize, x: f32, y: f32, gx: f32, gy: f32) -> Option<(f32, f32, f32, bool)> {
        if !t.active { return None; }
        let lvl = lvl.clamp(1, 3);
        self.grid(t, lvl);
        let g = self.grids[lvl].as_ref().unwrap();
        let direct = (gx - x).hypot(gy - y);
        if direct < 1e-3 { return None; }
        if Self::line_clear(g, x, y, gx, gy) { return Some(((gx - x) / direct, (gy - y) / direct, direct, true)); }
        let fi = self.flow_index(t, lvl, gx, gy)?;
        let g = self.grids[lvl].as_ref().unwrap();
        let f = &self.flows[fi];
        let c = Self::cell_of(g, x, y)?;
        let (w, h) = (g.w as i32, g.h as i32);
        let (cx, cy) = ((c % g.w) as i32, (c / g.w) as i32);
        // 자기 칸이 막힌 칸(지형이 살짝 밀어낸 직후 장애물 가까이 선 경우)이면, 가까운 통과 가능한 칸 중 값이 가장 작은 칸으로 향한다
        let here = if f.dist[c] != INF { f.dist[c] } else {
            let (mut best, mut bx, mut by) = (INF, 0.0f32, 0.0f32);
            for dy in -3i32..=3 { for dx in -3i32..=3 {
                let (nx, ny) = (cx + dx, cy + dy);
                if nx < 0 || ny < 0 || nx >= w || ny >= h { continue; }
                let d = f.dist[ny as usize * g.w + nx as usize];
                if d < best { best = d; bx = (nx as f32 + 0.5) * g.cs; by = (ny as f32 + 0.5) * g.cs; }
            } }
            if best == INF { return None; }
            let (ex, ey) = (bx - x, by - y);
            let n = ex.hypot(ey);
            if n < 1e-3 { return None; }
            return Some((ex / n, ey / n, best as f32 / 10.0 * g.cs + n, false));
        };
        // 이웃 칸으로 내려가는 기울기의 합 → 방향
        let (mut vx, mut vy) = (0.0f32, 0.0f32);
        for dy in -1i32..=1 { for dx in -1i32..=1 {
            if dx == 0 && dy == 0 { continue; }
            let (nx, ny) = (cx + dx, cy + dy);
            if nx < 0 || ny < 0 || nx >= w || ny >= h { continue; }
            let d = f.dist[ny as usize * g.w + nx as usize];
            if d == INF || d >= here { continue; }
            let len = ((dx * dx + dy * dy) as f32).sqrt();
            let drop = (here - d) as f32;
            vx += drop * dx as f32 / len; vy += drop * dy as f32 / len;
        } }
        let n = vx.hypot(vy);
        if n < 1e-3 { return None; }
        Some((vx / n, vy / n, here as f32 / 10.0 * g.cs, false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::*;

    /// 세로 큰 벽 x=1000..1080, y 0..3000 에 y 1800..2300 틈 (500px)
    fn walled() -> Terrain {
        let mut t = Terrain::new(512, 512);
        t.paint_rect(1000.0, 0.0, 1080.0, 1800.0, KIND_LARGE);
        t.paint_rect(1000.0, 2300.0, 1080.0, 4000.0, KIND_LARGE);
        t.rebuild();
        t
    }

    #[test]
    fn open_line_goes_straight_and_blocked_line_flows_toward_the_gap() {
        let t = walled();
        let mut p = Pather::default();
        let d = p.direction(&t, 1, 500.0, 1000.0, 900.0, 1000.0).unwrap();
        assert!(d.3 && d.0 > 0.99, "시야가 열려 있으면 직진 {:?}", d);
        // 벽 건너편 목적지: 처음엔 틈(아래쪽, y 증가) 방향
        let d = p.direction(&t, 1, 800.0, 1000.0, 1400.0, 1000.0).unwrap();
        assert!(!d.3 && d.1 > 0.3, "틈(남쪽)으로 흘러야 함 {:?}", d);
    }

    #[test]
    fn a_walker_following_the_flow_reaches_the_goal_through_the_gap() {
        let t = walled();
        let mut p = Pather::default();
        let (mut x, mut y) = (600.0f32, 400.0f32);
        let goal = (1500.0f32, 400.0f32);
        for _ in 0..4000 {
            let d = p.direction(&t, 1, x, y, goal.0, goal.1).expect("방향");
            x += d.0 * 2.0; y += d.1 * 2.0;
            assert!(!t.masks[0].is_blocked(x, y), "벽 안으로 들어감 ({x},{y})");
            if (x - goal.0).hypot(y - goal.1) < 6.0 { break; }
        }
        assert!((x - goal.0).hypot(y - goal.1) < 6.0, "도착 실패 ({x},{y})");
        assert_eq!(p.computed, 1, "같은 목적지의 흐름장은 한 번만 계산");
    }

    #[test]
    fn bigger_movers_only_flow_through_gaps_big_enough_for_them() {
        let mut t = Terrain::new(512, 512);
        // 두 틈: 넓은 틈(y 400~800, 400px)과 좁은 틈(y 2000~2100, 100px). 벽 사이.
        t.paint_rect(1000.0, 0.0, 1080.0, 400.0, KIND_LARGE);
        t.paint_rect(1000.0, 800.0, 1080.0, 2000.0, KIND_LARGE);
        t.paint_rect(1000.0, 2100.0, 1080.0, 4000.0, KIND_LARGE);
        t.rebuild();
        let mut p = Pather::default();
        // 좁은 틈 쪽(y≈2050)에서 출발: 부대는 좁은 틈으로 직진, 천부장 그룹은 넓은 틈(북쪽)으로 돌아야 함
        let u = p.direction(&t, 1, 800.0, 2050.0, 1300.0, 2050.0).unwrap();
        assert!(u.3 || u.0 > 0.5, "부대는 좁은 틈으로 곧장 {:?}", u);
        let g = p.direction(&t, 2, 800.0, 2050.0, 1300.0, 2050.0).unwrap();
        assert!(!g.3 && g.1 < -0.3, "천부장 그룹은 넓은 틈(북쪽)으로 돌아야 함 {:?}", g);
    }
}

#[cfg(test)]
mod bench {
    use super::*;
    #[test]
    fn flow_cost_on_demo_map() {
        let mut t = Terrain::new(1024, 1024);
        t.demo(7);
        let mut p = Pather::default();
        for lvl in 1..=3 {
            let s = std::time::Instant::now();
            let d = p.direction(&t, lvl, 1500.0, 1000.0, 3500.0, 1000.0);
            let first = s.elapsed();
            let s = std::time::Instant::now();
            for _ in 0..1000 { p.direction(&t, lvl, 1500.0, 1000.0, 3500.0, 1000.0); }
            println!("lvl{lvl}: 격자+흐름장 첫 계산 {:?}, 이후 질의 {:?}/회 → {:?}", first, s.elapsed() / 1000, d.map(|d| (d.0, d.1, d.3)));
        }
    }
}
