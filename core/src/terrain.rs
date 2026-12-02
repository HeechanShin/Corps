//! 위계별 지형 (LOD). 칸 종류 하나가 어느 위계까지 막는지를 정한다.
//!
//! 종류: 0 평지, 1 진흙(×0.7), 2 늪(×0.4) — 속도만 줄임 / 3 작은 장애물, 4 중간 장애물, 5 큰 장애물 — 통행 불가.
//! 장애물 등급 k(작음=1, 중간=2, 큼=3)는 이동 주체 위계 L(병사·부대=1, 천부장 그룹=2, 만부장 그룹=3) 중 L ≤ k 를 막는다:
//! 큰 장애물은 모두를 막고, 작은 장애물은 병사·부대만 막으며 천부장·만부장 그룹은 무시한다 (상위 장애물은 하위가 못 지나가고, 하위 장애물은 상위가 무시).
//! 원본은 가장 촘촘한 격자(8px)이고, 큰 장애물도 이 작은 칸들의 모음이다. 위계별 통행 마스크는 원본에서 만든다:
//! 부대는 8px 칸에 부대 크기만큼, 천부장은 32px 칸에 그룹 크기만큼, 만부장은 64px 칸에 군단 크기만큼 부풀려서, 중심점 하나로 검사한다
//! (그래서 군단은 자기보다 좁은 틈을 지나지 못하고 부대는 지난다).
use std::collections::VecDeque;

pub const CELL: f32 = 8.0;
pub const KIND_MUD: u8 = 1;
pub const KIND_SWAMP: u8 = 2;
pub const KIND_SMALL: u8 = 3;
pub const KIND_MEDIUM: u8 = 4;
pub const KIND_LARGE: u8 = 5;
const SPEED_MULT: [f32; 3] = [1.0, 0.7, 0.4];
/// 위계별 이동 주체의 통행 반지름(px): 병사, 부대, 천부장 그룹, 만부장 그룹
pub const MOVER_R: [f32; 4] = [0.0, 24.0, 120.0, 380.0];
/// 위계별 마스크 칸 크기 / 원본 칸 대비 배수
const FACTOR: [usize; 4] = [1, 1, 4, 8];

/// 장애물 등급 (0=장애물 아님)
#[inline] pub fn class_of(kind: u8) -> u8 { if kind >= KIND_SMALL { kind - 2 } else { 0 } }

pub struct Mask {
    pub cs: f32,
    pub w: usize,
    pub h: usize,
    pub blocked: Vec<bool>,
    near: Vec<u32>, // 칸마다 가장 가까운 막힌 칸 번호 (깊이 한도 밖이면 MAX). 막힌 칸이면 자기 자신
    free: Vec<u32>, // 막힌 칸마다 가장 가까운 빈 칸 번호 (빈 칸이면 MAX)
    pub any: bool,
}

/// 다중 시작점 8방향 BFS (출발 칸 번호를 전파). depth 칸까지만 번진다. claim 이 참인 칸만 차지
fn spread(w: usize, h: usize, seeds: Vec<usize>, depth: usize, claim: &dyn Fn(usize) -> bool) -> Vec<u32> {
    let mut src = vec![u32::MAX; w * h];
    let mut dist = vec![0u32; w * h];
    let mut q: VecDeque<usize> = VecDeque::new();
    for s in seeds { src[s] = s as u32; q.push_back(s); }
    while let Some(p) = q.pop_front() {
        if dist[p] as usize >= depth { continue; }
        let (px, py) = ((p % w) as i32, (p / w) as i32);
        for dy in -1i32..=1 { for dx in -1i32..=1 {
            let (nx, ny) = (px + dx, py + dy);
            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 { continue; }
            let n = ny as usize * w + nx as usize;
            if src[n] != u32::MAX || !claim(n) { continue; }
            src[n] = src[p]; dist[n] = dist[p] + 1; q.push_back(n);
        } }
    }
    src
}

impl Mask {
    fn empty() -> Mask { Mask { cs: CELL, w: 0, h: 0, blocked: Vec::new(), near: Vec::new(), free: Vec::new(), any: false } }

    fn build(blocked: Vec<bool>, w: usize, h: usize, cs: f32, reach: f32) -> Mask {
        let any = blocked.iter().any(|b| *b);
        let (mut near, mut free) = (Vec::new(), Vec::new());
        if any {
            let depth = (reach / cs).ceil() as usize + 2;
            let bl_seeds: Vec<usize> = (0..w * h).filter(|&i| blocked[i]).collect();
            near = spread(w, h, bl_seeds, depth, &|n| !blocked[n]);
            let nb = |x: i32, y: i32| x >= 0 && y >= 0 && x < w as i32 && y < h as i32 && blocked[y as usize * w + x as usize];
            let fr_seeds: Vec<usize> = (0..w * h).filter(|&i| !blocked[i] && {
                let (x, y) = ((i % w) as i32, (i / w) as i32);
                (-1..=1).any(|dy| (-1..=1).any(|dx| nb(x + dx, y + dy)))
            }).collect();
            free = spread(w, h, fr_seeds, usize::MAX, &|n| blocked[n]);
        }
        Mask { cs, w, h, blocked, near, free, any }
    }

    #[inline]
    fn cell(&self, x: f32, y: f32) -> Option<usize> {
        if x < 0.0 || y < 0.0 { return None; }
        let (cx, cy) = ((x / self.cs) as usize, (y / self.cs) as usize);
        if cx >= self.w || cy >= self.h { None } else { Some(cy * self.w + cx) }
    }
    #[inline] pub fn is_blocked(&self, x: f32, y: f32) -> bool { self.any && self.cell(x, y).map_or(false, |i| self.blocked[i]) }

    /// 반지름 r 의 원이 장애물과 겹치면, 겹침이 없어지도록 옮겨야 할 변위 (dx, dy). 겹치지 않으면 None.
    /// 장애물 칸 안이면 가장 가까운 빈 칸의 중심을 향한 변위
    pub fn push_out(&self, x: f32, y: f32, r: f32) -> Option<(f32, f32)> {
        if !self.any { return None; }
        let i = self.cell(x, y)?;
        if self.blocked[i] {
            let f = self.free[i];
            if f == u32::MAX { return None; }
            let f = f as usize;
            return Some((((f % self.w) as f32 + 0.5) * self.cs - x, ((f / self.w) as f32 + 0.5) * self.cs - y));
        }
        if r <= 0.0 { return None; }
        // 이 칸과 이웃 칸들이 기억한 "가장 가까운 막힌 칸" 후보 중 실제로 가장 가까운 점 (BFS 전파가 근사라서 이웃도 확인)
        let (cx, cy) = ((i % self.w) as i32, (i / self.w) as i32);
        let mut best: Option<(f32, f32, f32)> = None;   // (거리, dx, dy)
        for oy in -1i32..=1 { for ox in -1i32..=1 {
            let (nx, ny) = (cx + ox, cy + oy);
            if nx < 0 || ny < 0 || nx >= self.w as i32 || ny >= self.h as i32 { continue; }
            let nr = self.near[ny as usize * self.w + nx as usize];
            if nr == u32::MAX { continue; }
            let nr = nr as usize;
            let (bx, by) = ((nr % self.w) as f32 * self.cs, (nr / self.w) as f32 * self.cs);
            let (px, py) = (x.clamp(bx, bx + self.cs), y.clamp(by, by + self.cs));
            let (dx, dy) = (x - px, y - py);
            let d = dx.hypot(dy);
            if best.map_or(true, |b| d < b.0) { best = Some((d, dx, dy)); }
        } }
        let Some((d, dx, dy)) = best else { return None };
        if d >= r || d < 1e-4 { return None; }
        Some((dx / d * (r - d), dy / d * (r - d)))
    }
}

pub struct Terrain {
    pub w: usize,
    pub h: usize,
    pub kind: Vec<u8>,
    pub masks: [Mask; 4],
    pub active: bool,
    /// 지형이 바뀔 때마다 증가 (렌더 캐시 무효화용)
    pub version: u32,
}

impl Terrain {
    pub fn new(w: usize, h: usize) -> Terrain {
        Terrain { w, h, kind: vec![0; w * h], masks: [Mask::empty(), Mask::empty(), Mask::empty(), Mask::empty()], active: false, version: 0 }
    }

    pub fn clear(&mut self) { self.kind.iter_mut().for_each(|k| *k = 0); self.rebuild(); }

    /// 월드 좌표 사각형 (x0,y0)-(x1,y1) 에 종류 kind 를 칠한다 (rebuild 는 따로)
    pub fn paint_rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, kind: u8) {
        let (cx0, cx1) = (((x0.min(x1) / CELL).floor().max(0.0)) as usize, ((x0.max(x1) / CELL).ceil().max(0.0) as usize).min(self.w));
        let (cy0, cy1) = (((y0.min(y1) / CELL).floor().max(0.0)) as usize, ((y0.max(y1) / CELL).ceil().max(0.0) as usize).min(self.h));
        for y in cy0..cy1 { for x in cx0..cx1 { self.kind[y * self.w + x] = kind; } }
    }

    pub fn paint_circle(&mut self, cx: f32, cy: f32, r: f32, kind: u8) {
        let (x0, x1) = (((cx - r) / CELL).floor().max(0.0) as usize, (((cx + r) / CELL).ceil().max(0.0) as usize).min(self.w));
        let (y0, y1) = (((cy - r) / CELL).floor().max(0.0) as usize, (((cy + r) / CELL).ceil().max(0.0) as usize).min(self.h));
        for y in y0..y1 { for x in x0..x1 {
            let (px, py) = ((x as f32 + 0.5) * CELL, (y as f32 + 0.5) * CELL);
            if (px - cx).hypot(py - cy) <= r { self.kind[y * self.w + x] = kind; }
        } }
    }

    /// 칸 종류에서 위계별 통행 마스크를 다시 만든다
    pub fn rebuild(&mut self) {
        self.version = self.version.wrapping_add(1);
        self.active = self.kind.iter().any(|k| *k != 0);
        let (w, h) = (self.w, self.h);
        for lvl in 0..4 {
            let need = lvl.max(1) as u8;   // 병사(0)도 부대(1)와 같은 장애물을 본다
            let f = FACTOR[lvl];
            let (cw, ch) = ((w + f - 1) / f, (h + f - 1) / f);
            let mut b = vec![false; cw * ch];
            for y in 0..h { for x in 0..w {
                if class_of(self.kind[y * w + x]) >= need { b[(y / f) * cw + x / f] = true; }
            } }
            self.masks[lvl] = Mask::build(b, cw, ch, CELL * f as f32, MOVER_R[lvl].max(400.0));
        }
    }

    /// 위계 lvl(0=병사 1=부대 2=천부장 3=만부장)의 반지름 r 이동 주체가 막혀 있는가 (장애물과 겹침)
    #[inline] pub fn blocked(&self, lvl: usize, x: f32, y: f32, r: f32) -> bool { self.active && self.masks[lvl].push_out(x, y, r).is_some() }

    /// 그 지점의 이동 속도 배율 (진흙 0.7, 늪 0.4)
    #[inline]
    pub fn speed_at(&self, x: f32, y: f32) -> f32 {
        if !self.active || x < 0.0 || y < 0.0 { return 1.0; }
        let (cx, cy) = ((x / CELL) as usize, (y / CELL) as usize);
        if cx >= self.w || cy >= self.h { return 1.0; }
        match self.kind[cy * self.w + cx] { k @ 1..=2 => SPEED_MULT[k as usize], _ => 1.0 }
    }

    /// 렌더용 이미지: lvl 0 = 모든 칸(8px), 2 = 32px 칸에 중간 이상 장애물+속도 지형, 3 = 64px 칸에 큰 장애물만. (w, h, 칸 크기, RGBA)
    pub fn image(&self, lvl: usize) -> (usize, usize, f32, Vec<u8>) {
        let f = FACTOR[lvl.min(3)];
        let (cw, ch) = ((self.w + f - 1) / f, (self.h + f - 1) / f);
        let mut out = vec![0u8; cw * ch * 4];
        let color = |k: u8| -> [u8; 4] { match k {
            KIND_MUD => [124, 98, 52, 150], KIND_SWAMP => [42, 112, 118, 175],
            KIND_SMALL => [150, 138, 120, 255], KIND_MEDIUM => [92, 98, 116, 255], KIND_LARGE => [48, 48, 66, 255], _ => [0, 0, 0, 0] } };
        for cy in 0..ch { for cx in 0..cw {
            let mut cnt = [0u32; 6];
            for y in cy * f..((cy + 1) * f).min(self.h) { for x in cx * f..((cx + 1) * f).min(self.w) { cnt[self.kind[y * self.w + x] as usize] += 1; } }
            let total = (f * f) as u32;
            let pick = if f == 1 { (1..6).find(|&k| cnt[k] > 0) } else {
                // 칸 안에서 높은 등급 장애물이 25% 이상이면 그 색, 아니면 속도 지형이 25% 이상이면 그 색
                let min_class = lvl as usize;           // 2 → 중간(4)부터, 3 → 큰(5)만
                let hi = (KIND_SMALL as usize..=5).rev().find(|&k| class_of(k as u8) as usize >= min_class && cnt[k] * 4 >= total);
                hi.or_else(|| if lvl <= 2 { (1..=2).rev().find(|&k| cnt[k] * 4 >= total) } else { None })
            };
            if let Some(k) = pick { out[(cy * cw + cx) * 4..][..4].copy_from_slice(&color(k as u8)); }
        } }
        (cw, ch, CELL * f as f32, out)
    }

    /// 예시 지형: 능선(큰 장애물, 좁은 틈=부대만, 넓은 틈=천부장도 통과, 끝을 돌아야 군단 통과) + 진흙 숲 + 늪 강 + 바위들
    pub fn demo(&mut self, seed: u32) {
        let mut r = crate::rng::Rng::new(seed);
        self.kind.iter_mut().for_each(|k| *k = 0);
        // 능선: x 2600~2900, y 0~2600. 경계를 울퉁불퉁하게 (큰 장애물도 작은 칸들의 모음)
        for cy in 0..(2600.0 / CELL) as usize {
            let y = cy as f32 * CELL;
            let in_narrow = (600.0..720.0).contains(&y);
            let in_wide = (1400.0..1740.0).contains(&y);
            if in_narrow || in_wide { continue; }
            let (a, b) = (2600.0 + r.range(-40.0, 40.0), 2900.0 + r.range(-40.0, 40.0));
            self.paint_rect(a, y, b, y + CELL, KIND_LARGE);
        }
        // 능선 앞뒤 가장자리의 중간·작은 장애물 (경사)
        for cy in 0..(2600.0 / CELL) as usize {
            let y = cy as f32 * CELL;
            if (590.0..730.0).contains(&y) || (1390.0..1750.0).contains(&y) { continue; }
            self.paint_rect(2540.0 + r.range(-20.0, 20.0), y, 2600.0, y + CELL, KIND_MEDIUM);
            self.paint_rect(2900.0, y, 2960.0 + r.range(-20.0, 20.0), y + CELL, KIND_SMALL);
        }
        // 진흙 숲 x 1700~2350
        self.paint_circle(2000.0, 800.0, 380.0, KIND_MUD);
        self.paint_circle(2200.0, 1200.0, 280.0, KIND_MUD);
        // 늪 강 (능선 오른쪽, 가로로 흐름)
        for cx in (3000.0 / CELL) as usize..(5200.0 / CELL) as usize {
            let x = cx as f32 * CELL;
            let yc = 1900.0 + (x / 260.0).sin() * 80.0;
            self.paint_rect(x, yc - 50.0, x + CELL, yc + 50.0, KIND_SWAMP);
        }
        // 작은 바위들 / 중간 벽 조각
        for _ in 0..40 {
            let (x, y) = (r.range(3000.0, 5200.0), r.range(300.0, 3200.0));
            if (y - 1900.0).abs() < 140.0 { continue; }
            self.paint_circle(x, y, r.range(10.0, 26.0), KIND_SMALL);
        }
        self.paint_rect(3900.0, 700.0, 3950.0, 1300.0, KIND_MEDIUM);
        self.rebuild();
    }
}

use crate::world::{World, G1, G2};

impl World {
    /// 지휘 단위(부대/천부장/만부장 그룹)를 지형 밖으로 밀어낸다: 단위의 실제 외곽 원 반지름만큼 장애물에서 떨어지게.
    /// 이동 의도가 장애물에 닿으면 가장자리를 따라 미끄러진다. 큰 단위일수록 넓은 틈이 필요하다
    pub(crate) fn terrain_units(&mut self) {
        if !self.terrain.active { return; }
        let nu = self.units.len();
        // 단위 하나 (부대): 자기 외곽 원 반지름만큼 떨어지게
        if self.terrain.masks[1].any {
            for i in 0..nu {
                if self.unit_alive[i] == 0 { continue; }
                let r = self.collider.h[0].get(i).map(|h| h.2).filter(|r| *r >= 0.0).unwrap_or(crate::path::PATH_R[1]).min(crate::path::PATH_R[1]);   // 길찾기가 가정한 반지름 이하로 (흐름장이 열어 준 길은 실제로 통과)
                let (x, y) = (self.units[i].dx, self.units[i].dy);
                if let Some((dx, dy)) = self.terrain.masks[1].push_out(x, y, r) { self.push_unit(i, i + 1, dx, dy); }
            }
        }
        // 천부장 / 만부장 그룹: 직접 명령으로 따로 떨어져 나간 부대·그룹을 뺀 "본대"의 중심과 크기(가장 먼 부대 + 부대 반지름)로 검사.
        // (따로 움직이는 부대가 그룹 전체를 끌어 당기거나 밀지 않도록)
        for lvl in [3usize, 2] {
            if !self.terrain.masks[lvl].any { continue; }
            let size = if lvl == 3 { G2 } else { G1 };
            for n in 0..(nu + size - 1) / size {
                let (a, b) = (n * size, ((n + 1) * size).min(nu));
                let core: Vec<usize> = (a..b).filter(|&i| self.unit_alive[i] > 0 && !self.units[i].detached && !(lvl == 3 && self.g1_detached[i / G1])).collect();
                if core.is_empty() { continue; }
                let (mut x, mut y) = (0.0f32, 0.0f32);
                for &i in &core { x += self.units[i].dx; y += self.units[i].dy; }
                let (x, y) = (x / core.len() as f32, y / core.len() as f32);
                let r = (core.iter().map(|&i| (self.units[i].dx - x).hypot(self.units[i].dy - y)).fold(0.0f32, f32::max) + MOVER_R[1]).min(crate::path::PATH_R[lvl]);
                if let Some((dx, dy)) = self.terrain.masks[lvl].push_out(x, y, r) {
                    for &i in &core { self.push_unit(i, i + 1, dx, dy); }
                }
            }
        }
    }

    /// 지형 밀어내기: 변위의 절반(최대 8px)씩 부드럽게
    fn push_unit(&mut self, a: usize, b: usize, dx: f32, dy: f32) {
        let (dx, dy) = (dx * 0.5, dy * 0.5);
        let d = dx.hypot(dy);
        let k = if d > 8.0 { 8.0 / d } else { 1.0 };
        self.shift_units(a, b, dx * k, dy * k, false);
    }

    /// 병사를 장애물 칸 밖으로 (가장 가까운 빈 칸으로) 옮긴다
    pub(crate) fn terrain_soldiers(&mut self) {
        if !self.terrain.active || !self.terrain.masks[0].any { return; }
        for i in 0..self.sx.len() {
            if !self.alive(i) { continue; }
            if let Some((dx, dy)) = self.terrain.masks[0].push_out(self.sx[i], self.sy[i], 0.0) { self.sx[i] += dx; self.sy[i] += dy; }
        }
    }
}

impl World {
    /// 장애물 전장: center 를 중심으로 가운데 능선(큰 장애물)이 세로로 서 있고, 틈이 둘 있다.
    ///  - 넓은 틈 (폭 450): 위쪽 — 천부장 그룹까지 통과, 군단은 못 지남
    ///  - 좁은 틈 (폭 140): 아래쪽 — 부대만 통과
    ///  - 능선 위·아래 끝은 열려 있어 군단 전체는 끝을 돌아가야 한다 (약 +1600px)
    /// 능선 양옆에는 진흙 숲, 작은 바위, 중간 장애물 조각이 흩어져 있다.
    pub fn build_obstacle_field(&mut self, center: (f32, f32)) {
        let (cx, cy) = center;
        let mut r = crate::rng::Rng::new(11);
        self.terrain.kind.iter_mut().for_each(|k| *k = 0);
        let t = &mut self.terrain;
        // 능선: x ∈ [cx−90, cx+90], y ∈ [cy−1700, cy+1700], 틈 두 곳을 뚫는다 (경계는 울퉁불퉁하게)
        let mut y = cy - 1700.0;
        while y < cy + 1700.0 {
            let in_wide = (cy - 700.0..cy - 250.0).contains(&y);
            let in_narrow = (cy + 500.0..cy + 640.0).contains(&y);
            if !in_wide && !in_narrow { t.paint_rect(cx - 90.0 + r.range(-25.0, 25.0), y, cx + 90.0 + r.range(-25.0, 25.0), y + 8.0, KIND_LARGE); }
            y += 8.0;
        }
        // 양옆 진흙 숲 (느려짐)
        t.paint_circle(cx - 650.0, cy - 500.0, 280.0, KIND_MUD);
        t.paint_circle(cx + 650.0, cy + 600.0, 280.0, KIND_MUD);
        t.paint_circle(cx - 500.0, cy + 900.0, 200.0, KIND_SWAMP);
        t.paint_circle(cx + 500.0, cy - 900.0, 200.0, KIND_SWAMP);
        // 작은 바위들
        for _ in 0..30 {
            let (x, yy) = (cx + r.range(-1500.0, 1500.0), cy + r.range(-1300.0, 1300.0));
            if (x - cx).abs() < 200.0 { continue; }
            t.paint_circle(x, yy, r.range(12.0, 24.0), KIND_SMALL);
        }
        // 중간 장애물 조각 (천부장 그룹도 못 지남)
        t.paint_rect(cx - 900.0, cy - 80.0, cx - 840.0, cy + 260.0, KIND_MEDIUM);
        t.paint_rect(cx + 840.0, cy - 260.0, cx + 900.0, cy + 80.0, KIND_MEDIUM);
        t.rebuild();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t() -> Terrain { Terrain::new(256, 256) }

    #[test]
    fn upper_obstacles_block_lower_movers_and_lower_obstacles_are_ignored_by_upper() {
        let mut tr = t();
        tr.paint_rect(400.0, 400.0, 440.0, 1400.0, KIND_SMALL);      // 작은 벽 (40px)
        tr.paint_rect(1000.0, 400.0, 1040.0, 1400.0, KIND_MEDIUM);   // 중간 벽
        tr.paint_rect(1500.0, 400.0, 1540.0, 1400.0, KIND_LARGE);    // 큰 벽
        tr.rebuild();
        // 병사/부대: 셋 다 막힘. 천부장: 중간·큰만. 만부장: 큰만
        for lvl in [0, 1] { assert!(tr.blocked(lvl, 420.0, 900.0, 0.0) && tr.blocked(lvl, 1020.0, 900.0, 0.0) && tr.blocked(lvl, 1520.0, 900.0, 0.0)); }
        assert!(!tr.blocked(2, 420.0, 900.0, 0.0) && tr.blocked(2, 1020.0, 900.0, 0.0) && tr.blocked(2, 1520.0, 900.0, 0.0));
        assert!(!tr.blocked(3, 420.0, 900.0, 0.0) && !tr.blocked(3, 1020.0, 900.0, 0.0) && tr.blocked(3, 1520.0, 900.0, 0.0));
    }

    #[test]
    fn bigger_movers_cannot_squeeze_through_gaps_narrower_than_themselves() {
        let mut tr = t();
        tr.paint_rect(1000.0, 0.0, 1100.0, 800.0, KIND_LARGE);       // 큰 벽, 800~860 사이 60px 틈
        tr.paint_rect(1000.0, 860.0, 1100.0, 2000.0, KIND_LARGE);
        tr.rebuild();
        assert!(!tr.blocked(1, 1050.0, 830.0, 24.0), "반지름 24 부대는 60px 틈 통과");
        assert!(tr.blocked(2, 1050.0, 830.0, 120.0), "반지름 120 천부장 그룹은 못 지나감");
        assert!(tr.blocked(3, 1050.0, 830.0, 380.0), "반지름 380 군단도 못 지나감");
        assert!(!tr.blocked(3, 300.0, 830.0, 380.0), "벽에서 충분히 떨어지면 통과");
    }

    #[test]
    fn escape_points_to_a_free_cell_and_speed_terrain_slows() {
        let mut tr = t();
        tr.paint_rect(800.0, 800.0, 1000.0, 1000.0, KIND_LARGE);
        tr.paint_rect(100.0, 100.0, 300.0, 300.0, KIND_SWAMP);
        tr.paint_rect(300.0, 100.0, 500.0, 300.0, KIND_MUD);
        tr.rebuild();
        let (dx, dy) = tr.masks[0].push_out(810.0, 900.0, 0.0).expect("막힌 칸에서는 탈출 변위");
        assert!(!tr.masks[0].is_blocked(810.0 + dx, 900.0 + dy) && dx.abs() < 30.0, "가장자리 쪽으로: ({dx}, {dy})");
        assert!(tr.masks[0].push_out(100.0, 900.0, 0.0).is_none());
        let (dx, dy) = tr.masks[0].push_out(790.0, 900.0, 20.0).expect("r 만큼 떨어지도록");
        assert!((dx + 10.0).abs() < 1.0 && dy.abs() < 1.0, "벽(800)에서 10px 떨어져 있으니 r=20 이면 10px 더 물러남: ({dx}, {dy})");
        assert_eq!(tr.speed_at(200.0, 200.0), 0.4);
        assert_eq!(tr.speed_at(400.0, 200.0), 0.7);
        assert_eq!(tr.speed_at(700.0, 200.0), 1.0);
        assert!(!tr.blocked(1, 200.0, 200.0, 24.0), "속도 지형은 통행을 막지 않음");
    }

    #[test]
    fn lod_images_show_only_the_levels_that_matter() {
        let mut tr = t();
        tr.paint_rect(400.0, 400.0, 440.0, 1400.0, KIND_SMALL);
        tr.paint_rect(1000.0, 400.0, 1200.0, 1400.0, KIND_LARGE);
        tr.rebuild();
        let (w0, _, cs0, i0) = tr.image(0);
        let (w3, _, cs3, i3) = tr.image(3);
        assert_eq!((cs0, cs3), (8.0, 64.0));
        let px = |im: &Vec<u8>, w: usize, cs: f32, x: f32, y: f32| im[(((y / cs) as usize) * w + (x / cs) as usize) * 4 + 3];
        assert!(px(&i0, w0, cs0, 420.0, 900.0) > 0 && px(&i0, w0, cs0, 1100.0, 900.0) > 0, "확대하면 작은 장애물도 큰 장애물도 보임");
        assert_eq!(px(&i3, w3, cs3, 420.0, 900.0), 0, "축소하면 작은 장애물은 안 보임");
        assert!(px(&i3, w3, cs3, 1100.0, 900.0) > 0, "큰 장애물은 보임");
    }

    #[test]
    fn demo_map_builds() {
        let mut tr = Terrain::new(1024, 1024);
        tr.demo(7);
        assert!(tr.active && tr.masks[3].any && !tr.blocked(1, 2750.0, 660.0, 20.0) && tr.blocked(3, 2750.0, 300.0, 0.0));
    }
}

#[cfg(test)]
mod world_tests {
    use super::*;

    fn world() -> World { let mut w = World::new(1); w.spawn(20); w.roam = false; w.soldier_collision = false; w }

    #[test]
    fn a_large_wall_stops_a_unit_and_soldiers_never_stand_inside_obstacles() {
        let mut w = world();
        let (x, y) = (w.units[0].dx, w.units[0].dy);
        w.terrain.paint_rect(x + 300.0, 0.0, x + 340.0, 8192.0, KIND_LARGE);   // 지도 끝까지 이어진 벽: 돌아갈 길이 없다
        w.terrain.rebuild();
        w.order_move(0, x + 800.0, y);
        for _ in 0..(60 * 10) { w.update(1.0 / 60.0); }
        assert!(w.units[0].dx < x + 300.0, "벽 앞에서 막힘: {} (벽 {})", w.units[0].dx, x + 300.0);
        assert!(w.units[0].dx > x + 200.0, "벽 근처까지는 감: {}", w.units[0].dx);
        let inside = (0..w.sx.len()).filter(|&i| w.terrain.masks[0].is_blocked(w.sx[i], w.sy[i])).count();
        assert_eq!(inside, 0, "벽 안에 들어간 병사");
    }

    #[test]
    fn a_unit_passes_a_gap_that_a_group_cannot() {
        // 같은 틈(100px): 부대는 통과하고, 천부장 그룹(반지름 ~150)은 벽 앞에서 막힌다
        let build = || {
            let mut w = world();
            let (x, y) = (w.units[0].dx, w.units[0].dy);
            w.terrain.paint_rect(x + 400.0, y - 3000.0, x + 480.0, y - 50.0, KIND_LARGE);
            w.terrain.paint_rect(x + 400.0, y + 50.0, x + 480.0, y + 3000.0, KIND_LARGE);
            w.terrain.rebuild();
            (w, x, y)
        };
        let (mut w, x, y) = build();
        w.order_move(0, x + 900.0, y);
        for _ in 0..(60 * 12) { w.update(1.0 / 60.0); }
        assert!(w.units[0].dx > x + 700.0, "부대는 틈을 통과: {}", w.units[0].dx - x);
        let (mut g, x, y) = build();
        g.order_move_node(1, 0, x + 900.0, y);
        for _ in 0..(60 * 12) { g.update(1.0 / 60.0); }
        let c = g.group_center(0, 10).unwrap();
        assert!(c.0 < x + 400.0, "천부장 그룹은 틈에 못 들어가고 벽 앞: 중심 {}", c.0 - x);
    }

    #[test]
    fn swamp_slows_a_marching_unit() {
        let run = |swamp: bool| {
            let mut w = world();
            let (x, y) = (w.units[0].dx, w.units[0].dy);
            if swamp { w.terrain.paint_rect(x - 100.0, y - 400.0, x + 2000.0, y + 400.0, KIND_SWAMP); w.terrain.rebuild(); }
            w.order_move(0, x + 3000.0, y);
            for _ in 0..(60 * 5) { w.update(1.0 / 60.0); }
            w.units[0].dx - x
        };
        let (open, slow) = (run(false), run(true));
        assert!(slow < open * 0.5 && slow > open * 0.3, "늪은 0.4배: 평지 {open} / 늪 {slow}");
    }
}

#[cfg(test)]
mod path_world_tests {
    use super::*;

    fn world() -> World { let mut w = World::new(1); w.spawn(20); w.roam = false; w.soldier_collision = false; w }

    /// 틈이 직선에서 벗어난 벽: 흐름장 없이는 벽에 막히고, 흐름장이 있으면 틈을 돌아 목적지에 도착한다
    #[test]
    fn flow_field_lets_a_unit_go_around_a_wall_it_would_otherwise_hit() {
        let run = |flow: bool| {
            let mut w = world();
            w.use_path = flow;
            let (x, y) = (w.units[0].dx, w.units[0].dy);
            w.terrain.paint_rect(x + 300.0, y - 3000.0, x + 380.0, y + 200.0, KIND_LARGE);
            w.terrain.paint_rect(x + 300.0, y + 500.0, x + 380.0, y + 4000.0, KIND_LARGE);   // 틈: y+200 ~ y+500 (직선 아래쪽)
            w.terrain.rebuild();
            w.order_move(0, x + 800.0, y);
            for _ in 0..(60 * 25) { w.update(1.0 / 60.0); }
            (w.units[0].dx - x, w.units[0].dy - y, w.order_of(0, 0).is_some())
        };
        let (fx, fy, f_active) = run(true);
        let (nx, _, _) = run(false);
        assert!(nx < 300.0, "흐름장이 없으면 벽에 막힘: {nx}");
        assert!((fx - 800.0).abs() < 3.0 && fy.abs() < 3.0 && !f_active, "흐름장: 틈을 돌아 목적지에 도착해야 함 ({fx}, {fy}) active={f_active}");
    }

    /// 천부장 그룹도 자기 크기에 맞는 넓은 틈으로 돌아간다
    #[test]
    fn a_group_flows_through_the_gap_wide_enough_for_it() {
        let mut w = world();
        let (x, y) = (w.units[0].dx, w.units[0].dy);
        let c0 = w.group_center(0, 10).unwrap();
        w.terrain.paint_rect(x + 600.0, y - 3000.0, x + 700.0, y + 300.0, KIND_LARGE);
        w.terrain.paint_rect(x + 600.0, y + 800.0, x + 700.0, y + 4000.0, KIND_LARGE);       // 틈 y+300~y+800 (500px)
        w.terrain.rebuild();
        w.order_move_node(1, 0, c0.0 + 1400.0, c0.1);
        for _ in 0..(60 * 40) { w.update(1.0 / 60.0); }
        let c = w.group_center(0, 10).unwrap();
        assert!((c.0 - (c0.0 + 1400.0)).abs() < 5.0 && (c.1 - c0.1).abs() < 5.0, "천부장 그룹이 틈을 돌아 도착: ({}, {}) 목표 ({}, {})", c.0, c.1, c0.0 + 1400.0, c0.1);
    }
}
