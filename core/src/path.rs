//! A* 길찾기. 이동 명령마다(부대·천부장 그룹·군단 단위, 교전 접근 포함) 자기 경로를 따로 찾아 경유점을 따라간다.
//!
//! 위계별로 격자가 다르다 (부대 16px 칸 / 천부장 32px / 만부장 64px). 칸이 통과 가능한지는 그 위계의 이동 주체가 들어갈 수 있는지
//! (장애물과의 여유 ≥ 대표 반지름)로 정하므로, 군단은 군단이 들어갈 만한 길로만 가고 부대는 좁은 틈도 지난다.
//! 8방향 A* (옥타일 휴리스틱, 진흙·늪은 느린 만큼 비싸다), 모서리를 끼고 지나가는 대각선 이동은 금지.
//! 찾은 칸 경로는 직선 시야가 열리는 만큼 이어서(줄 당기기) 경유점 몇 개로 줄인다.
//!
//! 사용: 목적지까지 직선 시야가 열려 있으면 그대로 직진. 아니면 키(명령 주체)별로 저장된 경로의 다음 경유점으로 간다.
//! 경로는 목적지가 2칸 넘게 움직이거나, 경로에서 크게 벗어나거나, 지형이 바뀌면 다시 찾는다 (같은 키는 0.5초(30틱) 안에 다시 찾지 않는다).
use crate::terrain::{Terrain, CELL};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

/// 위계별 길찾기 격자 배수 (8px 기준) / 이동 주체의 대표 반지름
const FACTOR: [usize; 4] = [2, 2, 4, 8];
pub const PATH_R: [f32; 4] = [0.0, 30.0, 140.0, 380.0];
/// 같은 키의 경로 재탐색 최소 간격 (틱 = 프레임)
const REPLAN_TICKS: u64 = 30;
/// 실패한 탐색을 다시 하기까지 (틱)
const RETRY_FAILED_TICKS: u64 = 150;
/// A* 한 번에 확장할 칸 상한 (넘으면 포기: 직선으로 가게 둔다). 가중 A*(휴리스틱 ×1.5)로 대부분은 훨씬 적게 확장한다
const MAX_EXPAND: u32 = 30_000;
const H_WEIGHT: u32 = 3; // /2 → 1.5배

struct Grid { w: usize, h: usize, cs: f32, ok: Vec<bool>, cost: Vec<u32>, ver: u32 }

struct Path {
    ver: u32,
    lvl: usize,
    goal_cell: usize,
    planned: u64,
    wps: Vec<(f32, f32)>,
    idx: usize,
    /// 길을 못 찾았음 (잠시 다시 시도하지 않는다: 닿을 수 없는 목적지로 매 프레임 전체 격자를 훑지 않도록)
    failed: bool,
}

#[derive(Default)]
pub struct Pather {
    grids: [Option<Grid>; 4],
    paths: HashMap<u64, Path>,
    tick: u64,
    // A* 작업 공간 (재사용)
    g: Vec<u32>,
    came: Vec<u32>,
    stamp: Vec<u32>,
    gen: u32,
    /// 지금까지 A* 를 실행한 횟수 / 확장한 칸 수 (비용 확인용)
    pub computed: u64,
    pub expanded: u64,
    /// 위계별 [실행 횟수, 확장 칸 수]
    pub per_lvl: [(u64, u64); 4],
}

impl Pather {
    /// 프레임마다 한 번 호출 (재탐색 간격 계산용)
    pub fn step(&mut self) { self.tick += 1; }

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
            self.paths.retain(|_, p| p.lvl != lvl);
        }
        self.grids[lvl].as_ref().unwrap()
    }

    fn cell_of(g: &Grid, x: f32, y: f32) -> Option<usize> {
        if x < 0.0 || y < 0.0 { return None; }
        let (cx, cy) = ((x / g.cs) as usize, (y / g.cs) as usize);
        if cx >= g.w || cy >= g.h { None } else { Some(cy * g.w + cx) }
    }

    fn center(g: &Grid, c: usize) -> (f32, f32) { (((c % g.w) as f32 + 0.5) * g.cs, ((c / g.w) as f32 + 0.5) * g.cs) }

    /// 그 위계에서 (x0,y0)→(x1,y1) 직선이 전부 통과 가능한가
    fn line_clear(g: &Grid, x0: f32, y0: f32, x1: f32, y1: f32) -> bool {
        let (dx, dy) = (x1 - x0, y1 - y0);
        let n = (dx.hypot(dy) / (g.cs * 0.5)).ceil().max(1.0) as usize;
        (0..=n).all(|k| {
            let t = k as f32 / n as f32;
            Self::cell_of(g, x0 + dx * t, y0 + dy * t).map_or(true, |c| g.ok[c])
        })
    }

    /// c 가 막혔으면 가까운 통과 가능한 칸 (최대 r 칸 반경, 바깥 고리 순서). 통과 가능하면 그대로
    fn nearest_ok(g: &Grid, c: usize, r: i32) -> Option<usize> {
        if g.ok[c] { return Some(c); }
        let (cx, cy) = ((c % g.w) as i32, (c / g.w) as i32);
        for rr in 1..=r { for dy in -rr..=rr { for dx in -rr..=rr {
            if dx.abs().max(dy.abs()) != rr { continue; }
            let (nx, ny) = (cx + dx, cy + dy);
            if nx < 0 || ny < 0 || nx >= g.w as i32 || ny >= g.h as i32 { continue; }
            let n = ny as usize * g.w + nx as usize;
            if g.ok[n] { return Some(n); }
        } } }
        None
    }

    /// 8방향 A*: start → goal 칸 경로 (칸 번호 목록, 시작 포함). 길이 없으면 None
    fn astar(&mut self, lvl: usize, start: usize, goal: usize) -> Option<Vec<usize>> {
        let (w, h, n) = { let g = self.grids[lvl].as_ref().unwrap(); (g.w, g.h, g.w * g.h) };
        if self.g.len() != n { self.g = vec![0; n]; self.came = vec![0; n]; self.stamp = vec![0; n]; self.gen = 0; }
        self.gen = self.gen.wrapping_add(1);
        if self.gen == 0 { self.stamp.iter_mut().for_each(|s| *s = 0); self.gen = 1; }
        let gen = self.gen;
        let hfun = |c: usize| -> u32 { let (dx, dy) = (((c % w) as i32 - (goal % w) as i32).unsigned_abs(), ((c / w) as i32 - (goal / w) as i32).unsigned_abs()); 10 * dx.max(dy) + 4 * dx.min(dy) };
        let mut heap = BinaryHeap::new();
        self.g[start] = 0; self.stamp[start] = gen; self.came[start] = start as u32;
        heap.push(Reverse((hfun(start) * H_WEIGHT / 2, start)));
        self.computed += 1; self.per_lvl[lvl].0 += 1;
        let mut found = false;
        let mut expanded_here = 0u32;
        while let Some(Reverse((f, p))) = heap.pop() {
            if p == goal { found = true; break; }
            let gp = self.g[p];
            if f > gp + hfun(p) * H_WEIGHT / 2 { continue; }   // 낡은 항목
            self.expanded += 1; self.per_lvl[lvl].1 += 1; expanded_here += 1;
            if expanded_here > MAX_EXPAND { return None; }
            let (px, py) = ((p % w) as i32, (p / w) as i32);
            let g = self.grids[lvl].as_ref().unwrap();
            for dy in -1i32..=1 { for dx in -1i32..=1 {
                if dx == 0 && dy == 0 { continue; }
                let (nx, ny) = (px + dx, py + dy);
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 { continue; }
                let nc = ny as usize * w + nx as usize;
                if !g.ok[nc] { continue; }
                if dx != 0 && dy != 0 && (!g.ok[py as usize * w + nx as usize] || !g.ok[ny as usize * w + px as usize]) { continue; }   // 모서리 끼어 통과 금지
                let step = if dx != 0 && dy != 0 { 14 } else { 10 };
                let ng = gp + step * (g.cost[p] + g.cost[nc]) / 20;
                if self.stamp[nc] != gen || ng < self.g[nc] {
                    self.stamp[nc] = gen; self.g[nc] = ng; self.came[nc] = p as u32;
                    heap.push(Reverse((ng + hfun(nc) * H_WEIGHT / 2, nc)));
                }
            } }
        }
        if !found { return None; }
        let mut path = vec![goal];
        let mut c = goal;
        while c != start { c = self.came[c] as usize; path.push(c); }
        path.reverse();
        Some(path)
    }

    /// 위계 lvl(0/1=부대, 2=천부장, 3=만부장) 주체 `key` 가 (x,y)에서 (gx,gy)로 가는 방향과 남은 거리.
    /// 반환: (단위 방향 x, y, 남은 길이(px), 직선인가). 지형이 없거나 길이 없으면 None (호출자가 직선으로)
    pub fn direction(&mut self, t: &Terrain, key: u64, lvl: usize, x: f32, y: f32, gx: f32, gy: f32) -> Option<(f32, f32, f32, bool)> {
        if !t.active { return None; }
        let lvl = lvl.clamp(1, 3);
        self.grid(t, lvl);
        let direct = (gx - x).hypot(gy - y);
        if direct < 1e-3 { return None; }
        let g = self.grids[lvl].as_ref().unwrap();
        if Self::line_clear(g, x, y, gx, gy) { self.paths.remove(&key); return Some(((gx - x) / direct, (gy - y) / direct, direct, true)); }
        let goal_raw = Self::cell_of(g, gx, gy)?;
        let start_raw = Self::cell_of(g, x, y)?;
        let cheb = |a: usize, b: usize| -> usize { (((a % g.w) as i32 - (b % g.w) as i32).unsigned_abs().max(((a / g.w) as i32 - (b / g.w) as i32).unsigned_abs())) as usize };
        // 저장된 경로가 아직 쓸 만한가
        let mut need = true;
        if let Some(pa) = self.paths.get(&key) {
            let valid = pa.ver == t.version && pa.lvl == lvl && !pa.wps.is_empty();
            let goal_same = cheb(pa.goal_cell, goal_raw) <= 2;
            let on_path = pa.wps.get(pa.idx).map_or(false, |w| (w.0 - x).hypot(w.1 - y) <= g.cs * 12.0);
            let age = self.tick.saturating_sub(pa.planned);
            if pa.failed && pa.ver == t.version && goal_same && age < RETRY_FAILED_TICKS { return None; }   // 최근에 못 찾은 길은 잠시 다시 찾지 않는다
            let fresh = age < REPLAN_TICKS;   // 방금 찾은 경로는 조건이 조금 어긋나도 잠시 유지
            need = pa.failed || !valid || !((goal_same && on_path) || fresh);
        }
        if need {
            let (Some(s), Some(e)) = (Self::nearest_ok(g, start_raw, 4), Self::nearest_ok(g, goal_raw, 40)) else { return None };
            let Some(cells) = self.astar(lvl, s, e) else {
                self.paths.insert(key, Path { ver: t.version, lvl, goal_cell: goal_raw, planned: self.tick, wps: Vec::new(), idx: 0, failed: true });
                return None;
            };
            let g = self.grids[lvl].as_ref().unwrap();
            // 줄 당기기: 직선 시야가 열리는 가장 먼 칸으로 건너뛴다
            let mut wps = Vec::new();
            let mut i = 0;
            while i + 1 < cells.len() {
                let a = Self::center(g, cells[i]);
                let mut j = cells.len() - 1;
                while j > i + 1 { let b = Self::center(g, cells[j]); if Self::line_clear(g, a.0, a.1, b.0, b.1) { break; } j -= 1; }
                wps.push(Self::center(g, cells[j]));
                i = j;
            }
            if wps.is_empty() { wps.push((gx, gy)); }   // 시작과 목적지가 같은 칸
            if g.ok[goal_raw] { if let Some(last) = wps.last_mut() { *last = (gx, gy); } }
            self.paths.insert(key, Path { ver: t.version, lvl, goal_cell: goal_raw, planned: self.tick, wps, idx: 0, failed: false });
        }
        let g = self.grids[lvl].as_ref().unwrap();
        let p = self.paths.get_mut(&key)?;
        // 다음 경유점: 가까워졌거나, 그 다음 경유점이 직선으로 보이면 넘어간다
        while p.idx + 1 < p.wps.len() {
            let w = p.wps[p.idx];
            let nxt = p.wps[p.idx + 1];
            if (w.0 - x).hypot(w.1 - y) < g.cs * 0.9 || Self::line_clear(g, x, y, nxt.0, nxt.1) { p.idx += 1 } else { break }
        }
        let w = p.wps[p.idx.min(p.wps.len() - 1)];
        let d = (w.0 - x).hypot(w.1 - y);
        if d < 1e-3 { return None; }
        let mut rem = d;
        for k in p.idx..p.wps.len().saturating_sub(1) { rem += (p.wps[k + 1].0 - p.wps[k].0).hypot(p.wps[k + 1].1 - p.wps[k].1); }
        Some(((w.0 - x) / d, (w.1 - y) / d, rem, false))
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
        let d = p.direction(&t, 1, 1, 500.0, 1000.0, 900.0, 1000.0).unwrap();
        assert!(d.3 && d.0 > 0.99, "시야가 열려 있으면 직진 {:?}", d);
        // 벽 건너편 목적지: 처음엔 틈(아래쪽, y 증가) 방향
        let d = p.direction(&t, 1, 1, 800.0, 1000.0, 1400.0, 1000.0).unwrap();
        assert!(!d.3 && d.1 > 0.3, "틈(남쪽)으로 흘러야 함 {:?}", d);
    }

    #[test]
    fn a_walker_following_the_path_reaches_the_goal_through_the_gap() {
        let t = walled();
        let mut p = Pather::default();
        let (mut x, mut y) = (600.0f32, 400.0f32);
        let goal = (1500.0f32, 400.0f32);
        for _ in 0..4000 {
            let d = p.direction(&t, 1, 1, x, y, goal.0, goal.1).expect("방향");
            x += d.0 * 2.0; y += d.1 * 2.0;
            assert!(!t.masks[0].is_blocked(x, y), "벽 안으로 들어감 ({x},{y})");
            if (x - goal.0).hypot(y - goal.1) < 6.0 { break; }
        }
        assert!((x - goal.0).hypot(y - goal.1) < 6.0, "도착 실패 ({x},{y})");
        assert!(p.computed <= 3, "같은 키의 경로는 한 번(또는 몇 번)만 계산: {}", p.computed);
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
        let u = p.direction(&t, 1, 1, 800.0, 2050.0, 1300.0, 2050.0).unwrap();
        assert!(u.3 || u.0 > 0.5, "부대는 좁은 틈으로 곧장 {:?}", u);
        let g = p.direction(&t, 2, 2, 800.0, 2050.0, 1300.0, 2050.0).unwrap();
        assert!(!g.3 && g.1 < -0.3, "천부장 그룹은 넓은 틈(북쪽)으로 돌아야 함 {:?}", g);
    }
}


#[cfg(test)]
mod bench {
    use super::*;
    #[test]
    fn astar_cost_on_demo_map() {
        let mut t = Terrain::new(1024, 1024);
        t.demo(7);
        let mut p = Pather::default();
        for lvl in 1..=3 {
            let s = std::time::Instant::now();
            let d = p.direction(&t, lvl as u64, lvl, 1500.0, 1000.0, 3500.0, 1000.0);
            let first = s.elapsed();
            let (c0, e0) = (p.computed, p.expanded);
            let s = std::time::Instant::now();
            for _ in 0..1000 { p.direction(&t, lvl as u64, lvl, 1500.0, 1000.0, 3500.0, 1000.0); }
            println!("lvl{lvl}: 격자+A* 첫 계산 {:?} (확장 {}칸), 이후 질의 {:?}/회 (추가 탐색 {}회) → {:?}", first, e0, s.elapsed() / 1000, p.computed - c0, d.map(|d| (d.0, d.1, d.3)));
        }
        let _ = Reverse(0);
    }
}
