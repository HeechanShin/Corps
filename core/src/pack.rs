//! 대형 재배치(죽은 병사 삭제 후 앞으로 채우기)와 군단 단위 명령.
//!
//! 죽은 병사는 전투·충돌·부대 원·그리기에서 이미 제외된다(삭제). 남은 병사가 원래 슬롯에 그대로 서 있으면
//! 앞줄이 죽은 뒤 뒷줄이 적에 닿지 못해 교전이 멈춘다(교착). 그래서 부대마다 남은 n 명이 대형의 **적 쪽 앞** 슬롯 n 개를
//! 다시 채우도록 슬롯을 재배정한다: 앞줄은 항상 채워지고 대형은 뒤에서부터 줄어든다.
use crate::formation::UNIT_SIZE;
use crate::world::World;
use std::cmp::Ordering;
use std::f32::consts::FRAC_PI_2;

/// 같은 부대의 재배치 최소 간격(초): 사망이 이어질 때 매 프레임 정렬하지 않도록
pub const PACK_INTERVAL: f32 = 0.4;

impl World {
    /// 부대가 향하는 '앞' 방향(단위 벡터): 타겟 부대가 있으면 그쪽, 없으면 병사 타겟들의 평균 방향, 그것도 없으면 대형의 진행 방향
    pub fn front_dir(&self, ui: usize) -> (f32, f32) {
        let nu = self.units.len();
        if let Some(&t) = self.targets.unit.get(ui) {
            if t >= 0 && self.collider.h[0].len() == nu && (t as usize) < nu {
                let (he, ht) = (self.collider.h[0][ui], self.collider.h[0][t as usize]);
                let (dx, dy) = (ht.0 - he.0, ht.1 - he.1);
                let d = dx.hypot(dy);
                if he.2 >= 0.0 && ht.2 >= 0.0 && d > 1e-3 { return (dx / d, dy / d); }
            }
        }
        let first = self.units[ui].first;
        let (mut vx, mut vy) = (0.0f32, 0.0f32);
        if self.targets.soldier.len() == self.soldier_count() {
            for i in first..first + UNIT_SIZE {
                if !self.alive(i) { continue; }
                let t = self.targets.soldier[i];
                if t >= 0 && self.alive(t as usize) {
                    vx += self.sx[t as usize] - self.sx[i]; vy += self.sy[t as usize] - self.sy[i];
                }
            }
        }
        let d = vx.hypot(vy);
        if d > 1e-3 { return (vx / d, vy / d); }
        let f = self.units[ui].face;
        (f.cos(), f.sin())
    }

    /// 부대의 남은 병사 n 명을 대형의 앞쪽(적 쪽) 슬롯 n 개에 다시 배정한다 (죽은 병사의 빈자리를 앞으로 채움)
    pub fn pack_unit(&mut self, ui: usize) {
        let n = self.unit_alive[ui] as usize;
        if n == 0 { return; }
        let (fx, fy) = self.front_dir(ui);
        let (first, form, face, dx, dy) = { let u = &self.units[ui]; (u.first, u.form, u.face, u.dx, u.dy) };
        let (rs, rc) = (face + FRAC_PI_2).sin_cos();
        let mut wx = [0f32; UNIT_SIZE];
        let mut wy = [0f32; UNIT_SIZE];
        for (i, s) in self.forms[form].slots.iter().enumerate() {
            wx[i] = dx + s[0] * rc - s[1] * rs;
            wy[i] = dy + s[0] * rs + s[1] * rc;
        }
        // 앞쪽(적 방향)일수록, 같은 앞뒤 위치라면 중심선(적을 향한 축)에 가까울수록 먼저 채운다.
        // (앞뒤 위치만 보면 횡대의 앞줄처럼 같은 깊이의 슬롯들이 번호 순서로 채워져, 생존자가 한쪽 끝에 몰리고 반대쪽이 빈다)
        let (ox, oy) = (dx, dy);
        let key = |x: f32, y: f32| { let (rx, ry) = (x - ox, y - oy); (rx * fx + ry * fy).mul_add(2.0, 0.0).round() * 10000.0 - (rx * fy - ry * fx).abs() };   // 앞뒤 위치는 0.5px 단위로 묶고, 같은 줄 안에서는 중앙 우선
        let mut slots: Vec<usize> = (0..UNIT_SIZE).collect();
        slots.sort_by(|&a, &b| key(wx[b], wy[b]).partial_cmp(&key(wx[a], wy[a])).unwrap_or(Ordering::Equal));
        slots.truncate(n);                                                // 앞쪽·중앙 n 개만 사용
        let mut alive: Vec<usize> = (first..first + UNIT_SIZE).filter(|&i| self.alive(i)).collect();
        alive.sort_by(|&a, &b| key(self.sx[b], self.sy[b]).partial_cmp(&key(self.sx[a], self.sy[a])).unwrap_or(Ordering::Equal));
        for (k, &i) in alive.iter().enumerate() {                         // 가장 앞선 병사 → 가장 앞쪽 슬롯
            self.tx[i] = wx[slots[k]];
            self.ty[i] = wy[slots[k]];
        }
    }

    /// 죽은 병사가 생긴 부대를 (PACK_INTERVAL 마다 한 번) 재배치한다
    pub fn update_packing(&mut self, dt: f32) {
        for ui in 0..self.units.len() {
            if self.pack_cd[ui] > 0.0 { self.pack_cd[ui] -= dt; }
            if self.pack_dirty[ui] && self.pack_cd[ui] <= 0.0 {
                self.pack_unit(ui);
                self.pack_dirty[ui] = false;
                self.pack_cd[ui] = PACK_INTERVAL;
            }
        }
    }

    // ---------- 군단/그룹 단위 명령 ----------

    /// 부대 a..b 의 (생존) 앵커 평균
    pub fn group_center(&self, a: usize, b: usize) -> Option<(f32, f32)> {
        let b = b.min(self.units.len());
        let (mut x, mut y, mut c) = (0.0f32, 0.0f32, 0u32);
        for ui in a..b { if self.unit_alive[ui] > 0 { x += self.units[ui].dx; y += self.units[ui].dy; c += 1; } }
        if c == 0 { None } else { Some((x / c as f32, y / c as f32)) }
    }

    /// 군단(부대 a..b) 이동: 무리의 중심이 (x, y) 로 가도록 각 부대가 자기 위치를 유지한 채 같은 만큼 이동한다 (대형 유지)
    pub fn order_move_group(&mut self, a: usize, b: usize, x: f32, y: f32) {
        let Some((cx, cy)) = self.group_center(a, b) else { return };
        for ui in a..b.min(self.units.len()) {
            if self.unit_alive[ui] == 0 { continue; }
            let (ux, uy) = (self.units[ui].dx, self.units[ui].dy);
            self.order_move(ui, ux + x - cx, uy + y - cy);
        }
    }

    /// 군단(부대 a..b) 공격 명령: 군단 중심이 (x, y) 로 가도록 이동하되, 각 부대는 도중에 만나는 적을 전부 공격한다.
    /// 부대마다 따로 교전하고(멈춰서 싸움), 적이 없어지면 다시 목적지로 간다.
    pub fn attack_move_group(&mut self, a: usize, b: usize, x: f32, y: f32) {
        let Some((cx, cy)) = self.group_center(a, b) else { return };
        for ui in a..b.min(self.units.len()) {
            if self.unit_alive[ui] == 0 { continue; }
            let (ux, uy) = (self.units[ui].dx, self.units[ui].dy);
            self.attack_move(ui, ux + x - cx, uy + y - cy);
        }
    }
}
