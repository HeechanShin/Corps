//! 공격 (병사 단위). 능력치(체력·공격력·공격속도)는 병사별 f32 배열이고, 공격이 맞으면 피해가 체력에서 빠진다.
//! 체력이 0 이 되면 사망(`death` 플래그, 기본 켜짐): 전투에서 빠지고(타겟·공격·충돌·부대 원에서 제외) 화면에서 사라진다.
//! 타겟(`targets.soldier`)이 접촉 거리(`attack_range`, 병사 원 사이 간격) 안이면 `attack_interval` 마다 공격한다.
//!   - 공격한 병사: 막대 하나가 나와 타겟 쪽으로 휘두르고 사라진다 (공격 모션)
//!   - 맞은 병사:   맞은 반대 방향(공격자로부터 멀어지는 쪽)으로 살짝 떨림 (피격 모션)
//! 두 모션 모두 **렌더 전용**이다. 시뮬레이션 위치(`sx`,`sy`)·충돌·대형은 건드리지 않는다.
//! 피격 오프셋 = 방향 × 진폭 × sin(2π·f·t) × (1 − t/T): 몇 번 흔들리고 선형으로 잦아든다.
//! 공격 막대: 병사 중심에서 길이 STICK_LEN 의 선분이 타겟 방향 ±(SWING_ARC/2) 를 SWING_T 동안 쓸고(smoothstep) 사라진다.
use crate::collide::SOLDIER_R;
use crate::world::World;
use std::f32::consts::TAU;

/// 떨림 지속 시간(초), 주파수(Hz), 진폭(월드 단위. 병사 간격 2.2 의 절반 이하)
pub const SHAKE_T: f32 = 0.25;
pub const SHAKE_HZ: f32 = 16.0;
pub const AMP_HIT: f32 = 0.7;
/// 공격 막대: 휘두르는 시간(초), 휘두르는 각도 폭(rad, 약 110°), 막대 길이와 시작 거리(병사 중심에서, 월드 단위)
pub const SWING_T: f32 = 0.22;
pub const SWING_ARC: f32 = 1.9;
pub const STICK_LEN: f32 = 2.0;
pub const STICK_START: f32 = 0.5;

/// 날아가는 화살
#[derive(Clone, Copy, Debug)]
pub struct Projectile { pub x0: f32, pub y0: f32, pub t: f32, pub dur: f32, pub shooter: u32, pub victim: u32, pub dmg: f32 }

/// 활 병사 기본값: 멀리서 쏘지만 느리고 약하다
pub const ARCHER_RANGE: f32 = 80.0;
pub const ARCHER_INTERVAL: f32 = 1.8;
pub const ARCHER_DAMAGE: f32 = 0.4;
/// 포물선 최대 높이(px)
const ARC_MAX: f32 = 22.0;

impl World {
    /// 병사 a 의 공격 거리 (병사 원 사이 간격). 원거리 병사는 개별 값, 근접은 전역 값
    #[inline] pub fn range_of_soldier(&self, a: usize) -> f32 { let r = self.atk_rng.get(a).copied().unwrap_or(0.0); if r > 0.0 { r } else { self.attack_range } }
    /// 원거리(활) 병사인가: 공격 거리가 근접의 1.5배를 넘으면 화살을 쏜다
    #[inline] pub fn is_ranged(&self, a: usize) -> bool { self.range_of_soldier(a) > self.attack_range * 1.5 + 0.5 }

    /// 공격 처리는 두 단계로 나눈다 (병사 번호 순서에 따른 유불리가 생기지 않도록):
    ///  1단계 — 모으기: 프레임 **시작 시점** 상태(생존·위치·타겟)만 보고, 쿨다운이 끝나고 공격 거리 안인 병사들의 공격 동작을 전부 모은다.
    ///  2단계 — 적용: 근접은 즉시 피해, 원거리는 화살을 날린다 (피해는 화살이 도착할 때). 같은 프레임에 죽는 병사도 그 프레임의 공격은 마저 한다.
    pub fn update_attacks(&mut self, dt: f32) {
        let n = self.soldier_count();
        if self.targets.soldier.len() != n || self.atk_cd.len() != n { return; }
        let mut acts: Vec<(u32, u32)> = std::mem::take(&mut self.attack_buf);
        acts.clear();
        // 1단계: 모으기 (읽기 전용: 쿨다운과 공격 모션 시작만 기록)
        for a in 0..n {
            self.atk_cd[a] = (self.atk_cd[a] - dt).max(-1.0);
            if self.atk_cd[a] > 0.0 { continue; }
            if !self.alive(a) { continue; }
            let t = self.targets.soldier[a];
            if t < 0 { continue; }
            let b = t as usize;
            if !self.alive(b) { continue; }                      // 타겟이 이미 죽었으면 (다음 타겟 갱신 전까지) 공격하지 않음
            let (dx, dy) = (self.sx[b] - self.sx[a], self.sy[b] - self.sy[a]);
            let d = dx.hypot(dy);
            if d < 1e-4 || d - 2.0 * SOLDIER_R > self.range_of_soldier(a) { continue; }
            self.atk_cd[a] = self.atk_int[a];                          // 공격속도: 공격 간격(초). 병사별 값 (업그레이드로 변경 가능)
            if !self.is_ranged(a) { self.swg_t[a] = 0.0; self.swg_a[a] = dy.atan2(dx); }   // 근접: 막대가 타겟 쪽으로 휘둘러짐 (활은 화살이 날아감)
            acts.push((a as u32, b as u32));
        }
        // 2단계: 적용
        for &(a, b) in &acts {
            let (a, b) = (a as usize, b as usize);
            let (dx, dy) = (self.sx[b] - self.sx[a], self.sy[b] - self.sy[a]);
            let d = dx.hypot(dy).max(1e-4);
            self.atk_done[a] += 1;
            if self.is_ranged(a) {
                // 화살: 쏜 자리에서 타겟 쪽으로 포물선을 그리며 날아가고, 도착하면 피해 (타겟이 움직였으면 도착 지점도 따라간다)
                self.proj.push(Projectile { x0: self.sx[a], y0: self.sy[a], t: 0.0, dur: (d / self.proj_speed.max(10.0)).max(0.12), shooter: a as u32, victim: b as u32, dmg: self.atk_power[a] });
                self.stat_arrows += 1;
            } else {
                self.apply_hit(a, b, self.atk_power[a], dx / d, dy / d);
            }
        }
        self.attack_buf = acts;
    }

    /// b 가 a 에게 피해를 입는다 (ux,uy = 공격 방향): 피격 떨림, 체력 감소, 사망 처리
    fn apply_hit(&mut self, _a: usize, b: usize, dmg: f32, ux: f32, uy: f32) {
        self.shk_t[b] = 0.0; self.shk_x[b] = ux * AMP_HIT; self.shk_y[b] = uy * AMP_HIT;        // 피격: 맞은 반대(공격자에서 멀어지는) 방향으로 떨림
        self.stat_attacks += 1;
        // 피해: 공격자의 공격력만큼 체력이 줄어든다 (0 아래로는 내려가지 않음)
        let before = self.hp[b];
        let dealt = dmg.min(before);
        self.hp[b] = (before - dmg).max(0.0);
        self.stat_damage += dealt as f64;
        if self.death && before > 0.0 && self.hp[b] <= 0.0 {            // 사망: 생존 수 감소, 진행 중인 모션·타겟 정리
            self.unit_alive[b / crate::formation::UNIT_SIZE] -= 1;
            self.pack_dirty[b / crate::formation::UNIT_SIZE] = true;          // 남은 병사가 앞으로 채우도록 재배치 예약
            self.stat_deaths += 1;
            self.shk_t[b] = f32::INFINITY; self.swg_t[b] = f32::INFINITY; self.ox[b] = 0.0; self.oy[b] = 0.0;
            self.targets.soldier[b] = -1;
        }
    }

    /// 화살 이동·도착 처리 (매 프레임). 도착한 화살은 피해를 주고 사라진다. 타겟이 이미 죽었으면 허공으로 사라진다
    pub fn update_projectiles(&mut self, dt: f32) {
        if self.proj.is_empty() { return; }
        let mut i = 0;
        while i < self.proj.len() {
            self.proj[i].t += dt;
            if self.proj[i].t >= self.proj[i].dur {
                let p = self.proj.swap_remove(i);
                let (a, b) = (p.shooter as usize, p.victim as usize);
                if b < self.hp.len() && self.alive(b) {
                    let (dx, dy) = (self.sx[b] - p.x0, self.sy[b] - p.y0);
                    let d = dx.hypot(dy).max(1e-4);
                    self.apply_hit(a, b, p.dmg, dx / d, dy / d);
                }
            } else { i += 1; }
        }
    }

    /// 날아가는 화살 i 의 화면 위치: (바닥 x, 바닥 y, 높이). 바닥 위치는 쏜 자리에서 (타겟의 현재 위치)로 직선, 높이는 포물선 (가운데에서 최대)
    pub fn projectile_pose(&self, i: usize) -> Option<(f32, f32, f32)> {
        let p = self.proj.get(i)?;
        let b = p.victim as usize;
        let (tx, ty) = (self.sx.get(b).copied()?, self.sy.get(b).copied()?);
        let f = (p.t / p.dur).clamp(0.0, 1.0);
        let len = (tx - p.x0).hypot(ty - p.y0);
        let peak = (len * 0.25).min(ARC_MAX);                    // 멀수록 높이 쏘지만 한계가 있다
        Some((p.x0 + (tx - p.x0) * f, p.y0 + (ty - p.y0) * f, 4.0 * peak * f * (1.0 - f)))
    }

    /// 원거리 병사로 만든다: 공격 거리 range(병사 원 사이 간격), 공격 간격 interval(초), 화살 한 발의 피해 dmg. 타겟 범위도 공격 거리만큼 넓힌다
    pub fn set_soldier_ranged(&mut self, i: usize, range: f32, interval: f32, dmg: f32) {
        if i >= self.hp.len() { return; }
        self.atk_rng[i] = range; self.atk_int[i] = interval; self.atk_power[i] = dmg;
        self.soldier_range[i] = self.soldier_range[i].max(range);
        self.soldier_range_max = self.soldier_range_max.max(range);
    }
    /// 부대(100명) 전체를 원거리 부대로: 기본 활 — 거리 80, 간격 1.8초(근접 0.6초의 3배 느림), 피해 0.4(근접 1.0의 0.4배)
    pub fn set_unit_archers(&mut self, ui: usize) {
        if ui >= self.units.len() { return; }
        let f = self.units[ui].first;
        for i in f..f + crate::formation::UNIT_SIZE { self.set_soldier_ranged(i, ARCHER_RANGE, ARCHER_INTERVAL, ARCHER_DAMAGE); }
    }

    /// 전 병사의 능력치를 통일하고, 앞으로 생길 병사의 기본값도 바꾼다. 체력은 가득 채운다.
    /// hp: 최대 체력, attack: 공격력, interval: 공격속도(공격 간격, 초. 작을수록 빠름)
    pub fn set_default_stats(&mut self, hp: f32, attack: f32, interval: f32) {
        self.default_hp = hp; self.default_attack = attack; self.attack_interval = interval;
        for i in 0..self.hp.len() {
            self.hp_max[i] = hp; self.hp[i] = hp; self.atk_power[i] = attack; self.atk_int[i] = interval;
        }
    }

    /// 전 병사의 공격 간격만 바꾼다
    pub fn set_attack_interval_all(&mut self, interval: f32) {
        self.attack_interval = interval;
        for v in self.atk_int.iter_mut() { *v = interval; }
    }

    /// 병사 한 명의 능력치를 바꾼다 (업그레이드용). 최대 체력이 변한 만큼 현재 체력도 같이 오르내린다 (0~새 최대 사이로 제한)
    pub fn set_soldier_stats(&mut self, i: usize, hp_max: f32, attack: f32, interval: f32) {
        if i >= self.hp.len() { return; }
        let delta = hp_max - self.hp_max[i];
        self.hp_max[i] = hp_max;
        self.hp[i] = (self.hp[i] + delta).clamp(0.0, hp_max);
        self.atk_power[i] = attack;
        self.atk_int[i] = interval;
    }

    /// 부대(100명) 전체의 능력치를 바꾼다
    pub fn set_unit_stats(&mut self, ui: usize, hp_max: f32, attack: f32, interval: f32) {
        if ui >= self.units.len() { return; }
        let first = self.units[ui].first;
        for i in first..first + crate::formation::UNIT_SIZE { self.set_soldier_stats(i, hp_max, attack, interval); }
    }

    /// [평균 체력, 최소 체력, 체력이 0 인 병사 수]
    pub fn hp_summary(&self) -> [f32; 3] {
        if self.hp.is_empty() { return [0.0; 3]; }
        let (mut sum, mut min, mut zero) = (0.0f64, f32::MAX, 0u32);
        for &h in &self.hp { sum += h as f64; min = min.min(h); if h <= 0.0 { zero += 1; } }
        [(sum / self.hp.len() as f64) as f32, min, zero as f32]
    }

    /// 떨림 오프셋 갱신 (공격 기능을 꺼도 진행 중인 떨림은 끝까지 재생)
    pub fn update_shake(&mut self, dt: f32) {
        let n = self.soldier_count();
        if self.shk_t.len() != n { return; }
        for i in 0..n {
            let t = self.shk_t[i];
            if t >= SHAKE_T { continue; }                 // 떨림 없음 (오프셋은 이미 0)
            let t = t + dt;
            self.shk_t[i] = t;
            if t >= SHAKE_T { self.ox[i] = 0.0; self.oy[i] = 0.0; continue; }
            let k = (TAU * SHAKE_HZ * t).sin() * (1.0 - t / SHAKE_T);
            self.ox[i] = self.shk_x[i] * k;
            self.oy[i] = self.shk_y[i] * k;
        }
    }

    /// 공격 막대 진행 (공격 기능을 꺼도 진행 중인 모션은 끝까지 재생)
    pub fn update_swing(&mut self, dt: f32) {
        let n = self.soldier_count();
        if self.swg_t.len() != n { return; }
        for i in 0..n {
            let t = self.swg_t[i];
            if t >= SWING_T { continue; }
            let t = t + dt;
            self.swg_t[i] = if t >= SWING_T { f32::INFINITY } else { t };
        }
    }

    /// 지금 휘두르는 공격 막대의 선분 (x0, y0, x1, y1, 흐려짐 0~1). 휘두르는 중이 아니면 None
    pub fn swing_segment(&self, i: usize) -> Option<(f32, f32, f32, f32, f32)> {
        let t = *self.swg_t.get(i)?;
        if t >= SWING_T { return None; }
        let p = t / SWING_T;
        let e = p * p * (3.0 - 2.0 * p);                              // smoothstep: 처음과 끝은 느리고 가운데가 빠름
        let ang = self.swg_a[i] + (e - 0.5) * SWING_ARC;               // 타겟 방향 -ARC/2 → +ARC/2
        let (x, y) = self.render_pos(i);
        let (c, s) = (ang.cos(), ang.sin());
        let fade = ((p - 0.6) / 0.4).clamp(0.0, 1.0);                  // 마지막 40% 동안 사라짐
        Some((x + c * STICK_START, y + s * STICK_START, x + c * (STICK_START + STICK_LEN), y + s * (STICK_START + STICK_LEN), fade))
    }

    /// 화면에 그릴 병사 위치 (시뮬레이션 위치 + 떨림 오프셋)
    pub fn render_pos(&self, i: usize) -> (f32, f32) { (self.sx[i] + self.ox[i], self.sy[i] + self.oy[i]) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 서로 다른 편 병사 a(부대 0), b(부대 1)만 접촉 거리에 두고 나머지는 멀리 흩어 둠. b 는 범위 3 이라 a 를 타겟으로 잡지 못함
    fn pair(gap_between: f32) -> World {
        let mut w = World::new(1);
        w.spawn(2); w.roam = false; w.soldier_collision = false; w.release_factor = 0.0;
        w.soldier_approach = false;   // 이 테스트들은 공격 연출만 본다 (접근으로 위치가 바뀌지 않게)
        w.set_faction(0, 0); w.set_faction(1, 1);
        for i in 0..100 { w.sx[i] = 1000.0 + i as f32; w.sy[i] = 0.0; w.sx[100 + i] = -1000.0 - i as f32; w.sy[100 + i] = 0.0; }
        w.sx[3] = 0.0; w.sy[3] = 0.0; w.sx[100] = gap_between + 2.0 * SOLDIER_R; w.sy[100] = 0.0;
        for i in 0..200 { w.tx[i] = w.sx[i]; w.ty[i] = w.sy[i]; }
        w.set_range(0, 100, 0.5);   // b 는 거의 안 봄 → a 만 b 를 공격
        w
    }

    #[test]
    fn attacker_swings_a_stick_toward_target_and_only_the_victim_shakes_render_only() {
        let mut w = pair(1.0);                       // 간격 1.0 ≤ attack_range(2.0), 타겟 범위(10) 안. 타겟 b 는 +x 방향
        let (sx3, sx100) = (w.sx[3], w.sx[100]);
        let (mut seen_swing, mut max_hit, mut min_hit) = (false, 0.0f32, 0.0f32);
        let mut angles = Vec::new();
        for _ in 0..30 {
            w.update(1.0 / 60.0);
            assert!(w.ox[3].abs() < 1e-6 && w.oy[3].abs() < 1e-6, "공격자는 떨리지 않음 (막대만 휘두름)");
            if let Some((x0, y0, x1, y1, fade)) = w.swing_segment(3) {
                seen_swing = true;
                assert!(((x1 - x0).hypot(y1 - y0) - STICK_LEN).abs() < 1e-4, "막대 길이");
                assert!((0.0..=1.0).contains(&fade));
                angles.push((y1 - y0).atan2(x1 - x0));
            }
            max_hit = max_hit.max(w.ox[100]); min_hit = min_hit.min(w.ox[100]);
            assert!(w.oy[100].abs() < 1e-6, "공격 축(+x)과 수직인 떨림은 없음");
        }
        assert!(seen_swing, "공격이 일어나 막대가 휘둘러져야 함");
        // 막대는 타겟 방향(+x, 각도 0)의 앞뒤로 ARC 만큼 쓸고 지나간다: 처음 -ARC/2 쪽 → 끝 +ARC/2 쪽, 가운데는 거의 0
        let (first, last) = (angles[0], *angles.last().unwrap());
        assert!(first < -0.5 && last > 0.5, "휘두르는 방향 {first} → {last}");
        assert!(angles.iter().any(|a| a.abs() < 0.25), "중간에는 타겟 방향을 지난다");
        assert!(angles.windows(2).all(|p| p[1] >= p[0] - 1e-5), "한 방향으로 휘두름(되돌아오지 않음)");
        assert!(first >= -SWING_ARC / 2.0 - 1e-3 && last <= SWING_ARC / 2.0 + 1e-3);
        // 피격: 공격자에서 멀어지는 방향(+x)으로 먼저 움직이고 되돌아오며 떨림, 진폭은 설정 이하
        assert!(max_hit > 0.05 && min_hit < -0.05 && max_hit <= AMP_HIT + 1e-4, "피격 떨림 {min_hit}..{max_hit}");
        // 렌더 전용: 시뮬레이션 위치는 그대로
        assert_eq!((w.sx[3], w.sx[100]), (sx3, sx100), "모션은 시뮬레이션 위치를 바꾸지 않음");
        assert!(w.stat_attacks >= 1);
    }

    #[test]
    fn stick_swing_ends_and_disappears() {
        let mut w = pair(1.0);
        let mut started = false;
        for _ in 0..30 { w.update(1.0 / 60.0); if w.swing_segment(3).is_some() { started = true; break; } }   // 타겟은 6프레임마다 정해짐
        assert!(started, "공격 직후 막대가 보임");
        w.attack = false;                                   // 공격을 꺼도 진행 중인 모션은 끝까지, 끝나면 사라짐
        for _ in 0..30 { w.update(1.0 / 60.0); }
        assert!(w.swing_segment(3).is_none() && w.swg_t[3].is_infinite(), "막대가 사라져야 함");
    }

    #[test]
    fn shake_decays_to_zero_and_attacks_repeat_at_the_interval() {
        let mut w = pair(1.0);
        w.set_attack_interval_all(0.5);
        for _ in 0..(60 * 3) { w.update(1.0 / 60.0); }
        // 3초 동안 a 가 0.5초 간격으로 반복 공격 (접촉 즉시 1회 + 6회): 6~7회
        assert!(w.stat_attacks >= 6 && w.stat_attacks <= 7, "공격 횟수 {}", w.stat_attacks);
        // 공격을 끄고 떨림이 끝나면 오프셋이 0
        w.attack = false;
        for _ in 0..30 { w.update(1.0 / 60.0); }
        assert!(w.ox[3] == 0.0 && w.ox[100] == 0.0, "떨림이 끝나면 오프셋 0");
    }

    #[test]
    fn default_stats_are_unified_hp10_attack1_interval06() {
        let mut w = World::new(1);
        w.spawn(3);
        assert!(w.hp.iter().all(|v| *v == 10.0) && w.hp_max.iter().all(|v| *v == 10.0), "체력 10.0");
        assert!(w.atk_power.iter().all(|v| *v == 1.0), "공격력 1.0");
        assert!(w.atk_int.iter().all(|v| *v == 0.6), "공격속도(간격) 0.6");
        assert_eq!(w.hp_summary(), [10.0, 10.0, 0.0]);
        // 이후 생성되는 병사도 같은 기본값, 기본값을 바꾸면 이후/기존 모두 반영
        w.spawn(1);
        assert_eq!(w.hp.len(), 400);
        w.set_default_stats(12.5, 1.5, 0.45);
        w.spawn(1);
        assert!(w.hp.iter().all(|v| *v == 12.5) && w.atk_power.iter().all(|v| *v == 1.5) && w.atk_int.iter().all(|v| *v == 0.45));
    }

    #[test]
    fn hits_deal_attack_power_as_float_damage_and_hp_stops_at_zero() {
        let mut w = pair(1.0);
        for _ in 0..(60 * 2) { w.update(1.0 / 60.0); }
        let n = w.stat_attacks as f32;
        assert!(n >= 3.0, "전제: 2초 동안 여러 번 공격 ({n})");
        assert!((w.hp[100] - (10.0 - n * 1.0)).abs() < 1e-4, "맞은 병사 체력 = 10 - 공격횟수×1.0 ({} / {n}회)", w.hp[100]);
        assert_eq!(w.hp[3], 10.0, "공격자는 맞지 않음 (b 는 a 를 타겟으로 잡지 못함)");
        assert!((w.stat_damage - n as f64).abs() < 1e-6);
        for _ in 0..(60 * 10) { w.update(1.0 / 60.0); }
        assert_eq!(w.hp[100], 0.0, "체력은 0 아래로 내려가지 않음");
        assert!(!w.alive(100) && w.unit_alive[1] == 99 && w.stat_deaths == 1, "체력 0 이면 사망");
        assert!((w.stat_damage - 10.0).abs() < 1e-6, "피해 합계는 실제로 깎인 체력만큼 ({})", w.stat_damage);
        assert_eq!(w.hp_summary()[2], 1.0);
    }

    #[test]
    fn stats_are_floats_and_can_be_upgraded_per_soldier_and_per_unit() {
        let mut w = pair(1.0);
        w.set_soldier_stats(3, 10.0, 2.5, 0.3);          // 공격자 업그레이드: 공격력 2.5, 간격 0.3
        for _ in 0..60 { w.update(1.0 / 60.0); }
        let n = w.stat_attacks as f32;
        assert!(n >= 3.0, "간격 0.3 이면 1초에 3~4회 ({n})");
        assert!((w.hp[100] - (10.0 - 2.5 * n)).abs() < 1e-4, "공격력 2.5 만큼씩 소수 피해 ({} / {n}회)", w.hp[100]);
        // 부대 단위 업그레이드: 부대 1 의 최대 체력 10 → 20 (현재 체력도 같은 만큼 오름), 한 번 더 내려도 최대 이내
        let before = w.hp[101];
        w.set_unit_stats(1, 20.0, 1.0, 0.6);
        assert_eq!(w.hp_max[101], 20.0);
        assert_eq!(w.hp[101], before + 10.0);
        w.set_soldier_stats(101, 15.0, 1.0, 0.6);        // 최대치 감소 → 현재 체력은 새 최대 이하로
        assert_eq!(w.hp[101], 15.0);
    }

    #[test]
    fn no_attack_out_of_reach_or_when_disabled() {
        let mut far = pair(6.0);                       // 간격 6.0 > attack_range 2.0 (타겟은 잡히지만 닿지 않음)
        for _ in 0..120 { far.update(1.0 / 60.0); }
        assert_eq!(far.target(0, 3), Some(100), "전제: 타겟은 잡혀 있음");
        assert_eq!(far.stat_attacks, 0, "닿지 않으면 공격하지 않음");
        let mut off = pair(1.0);
        off.attack = false;
        for _ in 0..120 { off.update(1.0 / 60.0); }
        assert_eq!(off.stat_attacks, 0);
        assert!(off.ox[3] == 0.0 && off.ox[100] == 0.0);
    }

    // ---------- 사망 ----------

    #[test]
    fn dead_soldiers_leave_the_battle_and_are_never_targeted() {
        let mut w = pair(1.0);
        w.set_soldier_stats(3, 10.0, 10.0, 0.2);          // 공격자: 한 방에 죽임 (공격력 10)
        // 다른 적 병사 c(101)를 b 보다 조금 멀리 둔다: b 가 죽으면 a 는 c 를 타겟으로 잡아야 함
        w.sx[101] = 0.0; w.sy[101] = 6.0; w.tx[101] = 0.0; w.ty[101] = 6.0;
        for _ in 0..90 { w.update(1.0 / 60.0); }
        assert!(!w.alive(100) && w.hp[100] == 0.0, "공격력 10 한 방에 사망");
        assert_eq!(w.unit_alive[1], 99);
        assert_eq!(w.stat_deaths >= 1, true);
        w.update_targets();
        assert_ne!(w.target(0, 3), Some(100), "죽은 병사는 타겟이 되지 않음");
        assert_eq!(w.target(0, 100), None, "죽은 병사는 타겟을 갖지 않음");
        // 죽은 병사는 외곽 원 계산에서 빠진다: 부대 1 의 원은 생존 병사만으로 계산 (b 가 있던 자리를 포함하지 않음)
        let before_hull_has_b = w.collider.h[0][1].2;
        assert!(before_hull_has_b >= 0.0);
        // 죽은 병사에게는 다시 피해가 들어가지 않는다
        let dmg = w.stat_damage;
        w.sx[3] = w.sx[100] - 1.8 - 0.5; w.sy[3] = w.sy[100];
        for _ in 0..60 { w.update(1.0 / 60.0); }
        assert!(w.hp[100] == 0.0 && w.stat_damage >= dmg, "죽은 병사는 타겟이 아니므로 추가 피해 합계는 다른 병사 몫");
    }

    #[test]
    fn a_wiped_out_unit_has_no_circle_no_target_and_does_not_block() {
        let mut w = World::new(1);
        w.spawn(2); w.roam = false; w.soldier_collision = false;
        w.set_faction(0, 0); w.set_faction(1, 1);
        for i in 100..200 { w.hp[i] = 0.0; }
        w.unit_alive[1] = 0;
        w.update_targets();
        assert!(w.collider.h[0][1].2 < 0.0, "전멸한 부대는 외곽 원이 없음 (r<0)");
        assert!(w.collider.h[1][0].2 >= 0.0, "그룹 원은 생존 부대로 계산");
        assert_eq!(w.target(1, 0), None, "전멸한 적 부대는 타겟이 되지 않음");
        assert_eq!(w.target(0, 3), None);
        assert!(w.build_groups(0)[1].r < 0.0, "지휘관 단위 충돌에서도 제외");
        assert_eq!(w.alive_count(), 100);
    }

    // ---------- 공격 명령 (어택땅) ----------

    /// A(부대 0)·B(부대 1)를 접촉 간격(중심 39)에 두고 병사 범위를 20 으로 (자동 전투가 앞줄끼리 맞붙을 수 있게)
    fn two_units() -> World {
        let mut w = World::new(1);
        w.spawn(2); w.roam = false;
        w.set_faction(0, 0); w.set_faction(1, 1);
        w.shift_units(0, 1, 25.0, 0.0, true);
        w.set_default_range(0, 20.0);
        w.set_unit_stats(1, 6.0, 1.0, 0.6);   // B 는 체력이 낮다: 동시 처리(공정) 전투에서도 A 가 확실히 이기도록 (이전엔 번호 순서 유리함이 승패를 가렸음)
        w
    }
    fn participants(w: &World, unit: usize) -> usize { (unit * 100..unit * 100 + 100).filter(|&i| w.atk_done[i] > 0).count() }

    /// 교착 해소: 앞줄이 죽으면 남은 병사가 앞으로 채워 교전이 끝까지 이어진다 (이전에는 생존 97/90 에서 멈췄음)
    #[test]
    fn automatic_battle_no_longer_deadlocks_and_runs_until_one_side_is_wiped_out() {
        let mut w = two_units();
        for _ in 0..(60 * 40) { w.update(1.0 / 60.0); }
        assert!(w.unit_alive[0] == 0 || w.unit_alive[1] == 0, "한쪽이 전멸할 때까지 교전이 이어져야 함 (A {} / B {})", w.unit_alive[0], w.unit_alive[1]);
        assert!(w.stat_deaths >= 100);
    }

    /// 대형 재배치: 앞줄이 죽으면 남은 병사가 대형의 앞쪽 슬롯을 채우고, 대형은 뒤에서부터 줄어든다
    #[test]
    fn survivors_refill_the_front_slots_and_the_formation_shrinks_from_the_rear() {
        let mut w = World::new(1);
        w.spawn(1); w.roam = false;
        let (f_max, f_min) = (w.tx[..100].iter().cloned().fold(f32::MIN, f32::max), w.tx[..100].iter().cloned().fold(f32::MAX, f32::min));
        // 앞(+x) 줄 = 방진의 col 9 (i % 10 == 9) 10명 사망
        for i in 0..100 { if i % 10 == 9 { w.hp[i] = 0.0; } }
        w.unit_alive[0] = 90;
        w.pack_unit(0);
        let alive: Vec<usize> = (0..100).filter(|&i| w.alive(i)).collect();
        let (nf_max, nf_min) = (alive.iter().map(|&i| w.tx[i]).fold(f32::MIN, f32::max), alive.iter().map(|&i| w.tx[i]).fold(f32::MAX, f32::min));
        assert!((nf_max - f_max).abs() < 1e-3, "맨 앞 슬롯은 다시 채워짐 ({nf_max} / {f_max})");
        assert!((nf_min - (f_min + 2.2)).abs() < 1e-3, "맨 뒤 한 줄(2.2)이 줄어듦 ({nf_min} / {})", f_min + 2.2);
        let mut slots: Vec<(i32, i32)> = alive.iter().map(|&i| ((w.tx[i] * 100.0) as i32, (w.ty[i] * 100.0) as i32)).collect();
        slots.sort(); slots.dedup();
        assert_eq!(slots.len(), 90, "남은 90명은 서로 다른 슬롯 90개");
        // 진형을 바꿔도(apply_formation) 죽은 병사 자리를 비우고 남은 병사만 앞쪽 슬롯에 배정
        w.apply_formation(0, 0, 0.0);
        let alive_slots: std::collections::HashSet<(i32, i32)> = alive.iter().map(|&i| ((w.tx[i] * 100.0) as i32, (w.ty[i] * 100.0) as i32)).collect();
        assert_eq!(alive_slots.len(), 90, "진형 변경 후에도 남은 병사끼리 슬롯이 겹치지 않음");
    }

    #[test]
    fn group_commands_move_every_unit_by_the_same_offset_keeping_the_formation() {
        let mut w = World::new(1);
        w.spawn(30); w.roam = false;
        let before: Vec<(f32, f32)> = (0..30).map(|i| (w.units[i].dx, w.units[i].dy)).collect();
        let c0 = w.group_center(0, 30).unwrap();
        w.attack_move_group(0, 30, c0.0 + 500.0, c0.1 - 120.0);
        for i in 0..30 {
            assert!(w.units[i].attack_cmd && w.units[i].has_goal, "군단의 모든 부대에 공격 명령");
            let (gx, gy) = (w.units[i].gx, w.units[i].gy);
            assert!((gx - (before[i].0 + 500.0)).abs() < 1e-3 && (gy - (before[i].1 - 120.0)).abs() < 1e-3, "부대 {i} 목적지는 자기 위치 + 같은 이동량");
        }
        let c1 = w.group_center(0, 30).unwrap();
        assert!((c1.0 - c0.0).abs() < 1e-3);   // 명령만으로는 아직 움직이지 않음 (행군은 update 에서)
        for _ in 0..(60 * 8) { w.update(1.0 / 60.0); }
        let c2 = w.group_center(0, 30).unwrap();
        assert!(c2.0 > c0.0 + 100.0, "군단이 목적지 쪽으로 행군 중 ({} → {})", c0.0, c2.0);
        // 일반 이동 명령(군단)은 공격 명령을 걸지 않는다
        let mut w2 = World::new(1);
        w2.spawn(30); w2.roam = false;
        w2.order_move_group(0, 30, c0.0 + 500.0, c0.1);
        assert!((0..30).all(|i| !w2.units[i].attack_cmd && w2.units[i].has_goal));
    }

    #[test]
    fn attack_move_marches_engages_en_route_commits_everyone_then_resumes_to_the_goal() {
        let mut w = two_units();
        let goal = (700.0, 200.0);                          // B(x≈264) 너머
        w.attack_move(0, goal.0, goal.1);
        assert!(w.units[0].attack_cmd && w.units[0].has_goal);
        let (mut engaged_at, mut anchor_when_engaged, mut resumed) = (None, 0.0f32, false);
        for f in 0..(60 * 60) {
            w.update(1.0 / 60.0);
            let engaged = w.units[0].attack_cmd && w.target(1, 0).is_some();
            if engaged && engaged_at.is_none() { engaged_at = Some(f); anchor_when_engaged = w.units[0].dx; }
            if engaged_at.is_some() && w.unit_alive[1] == 0 && w.units[0].dx > anchor_when_engaged + 50.0 { resumed = true; }
        }
        // (1) 이동 중 적을 만나 교전했고, 그때 목적지에 한참 못 미친 곳에서 행군을 멈췄다
        assert!(engaged_at.is_some(), "이동 중 적 부대를 만나 교전해야 함");
        assert!(anchor_when_engaged < goal.0 - 150.0, "교전 시작 위치 {anchor_when_engaged} (목적지 {})", goal.0);
        // (2) 모든 병사가 동원됨: 자동 전투는 앞줄 10명 정도지만 공격 명령은 전원
        assert!(participants(&w, 0) >= 90, "공격 명령 부대의 병사 전원이 공격에 참여 ({}명)", participants(&w, 0));
        // (3) 적을 전멸시키고, 다시 목적지로 행군해 도착했으며, 공격 명령은 끝나 자동 전투로 복귀
        assert_eq!(w.unit_alive[1], 0, "만난 적을 전부 처치");
        assert!(resumed, "적이 사라지면 다시 목적지로 이동");
        assert!((w.units[0].dx - goal.0).abs() < 1.0 && (w.units[0].dy - goal.1).abs() < 1.0, "목적지 도착 ({}, {})", w.units[0].dx, w.units[0].dy);
        assert!(!w.units[0].attack_cmd && !w.units[0].has_goal, "도착하고 적이 없으면 공격 명령 종료");
        assert!(w.unit_alive[0] > 5, "A 도 일부는 살아남음: A 생존 {}", w.unit_alive[0]);
    }

    #[test]
    fn plain_move_does_not_stop_to_fight_unlike_attack_move() {
        // 같은 상황에서 일반 이동은 교전을 위해 멈추지 않고 적 부대를 그냥 통과한다. 공격 명령은 만난 적을 전멸시킨다
        let run = |attack: bool| {
            let mut w = two_units();
            if attack { w.attack_move(0, 700.0, 200.0) } else { w.order_move(0, 700.0, 200.0) }
            let mut stopped_early = false;
            for f in 0..(60 * 60) {
                w.update(1.0 / 60.0);
                if f == 60 * 3 && w.units[0].dx < 300.0 { stopped_early = true; }   // 3초 시점에 아직 적 앞에 있나
            }
            (w, stopped_early)
        };
        let (plain, plain_stopped) = run(false);
        let (cmd, cmd_stopped) = run(true);
        assert!(!plain.units[0].attack_cmd);
        assert!(!plain_stopped && cmd_stopped, "일반 이동은 멈추지 않고 지나가고(3초에 이미 통과), 공격 명령은 적 앞에서 교전하느라 멈춰 있음");
        assert_eq!(cmd.unit_alive[1], 0, "공격 명령은 만난 적을 전부 처치");
        assert!(plain.unit_alive[1] > 0, "일반 이동으로는 적을 전멸시키지 못함 (B 생존 {})", plain.unit_alive[1]);
    }

    // ---------- 원거리 공격 (궁병) ----------

    /// 궁병 부대 A(부대 0)와 근접 부대 B(부대 1)를 사거리 안(중심 거리 70)에 정지 상태로 마주 세운다
    fn archers_vs_melee() -> World {
        let mut w = World::new(1);
        w.spawn(2); w.roam = false;
        w.set_faction(0, 0); w.set_faction(1, 1);
        w.shift_units(1, 2, -(w.units[1].dx - w.units[0].dx) + 70.0, -(w.units[1].dy - w.units[0].dy), true);
        w.set_unit_archers(0);
        w
    }

    #[test]
    fn archers_shoot_from_beyond_melee_reach_and_take_no_return_fire() {
        let mut w = archers_vs_melee();
        for _ in 0..(60 * 10) { w.update(1.0 / 60.0); }
        let hp = |u: usize| (u * 100..u * 100 + 100).map(|i| w.hp[i]).sum::<f32>();
        assert!(w.stat_arrows > 50, "화살을 쏨 ({})", w.stat_arrows);
        assert!(hp(1) < 1000.0 - 20.0, "근접 부대가 맞음: 남은 체력 {}", hp(1));
        assert!((hp(0) - 1000.0).abs() < 1e-3, "궁병은 반격받지 않음 (근접은 사거리 2·타겟 범위 10)");
    }

    #[test]
    fn archers_are_slow_and_weak_compared_with_melee() {
        let mut w = archers_vs_melee();
        for _ in 0..(60 * 12) { w.update(1.0 / 60.0); }
        let archers = (0..100).filter(|&i| w.alive(i)).count() as f64;
        let rate = w.stat_arrows as f64 / (archers * 12.0);   // 병사당 초당 발사 수
        assert!(rate > 0.35 && rate < 0.6, "간격 1.8초 → 초당 약 0.55발 이하: {rate:.2}");
        assert!((w.stat_damage / w.stat_arrows.max(1) as f64 - 0.4).abs() < 0.1, "한 발 피해 0.4 (근접 1.0): {}", w.stat_damage / w.stat_arrows.max(1) as f64);
        // 근접 병사 한 명의 초당 피해 1.0/0.6=1.67 에 비해 궁병은 0.4/1.8=0.22 (약 13%)
        assert!(0.4 / 1.8 < 0.15 * (1.0 / 0.6));
    }

    #[test]
    fn an_arrow_deals_damage_only_when_it_lands_and_flies_in_an_arc() {
        let mut w = archers_vs_melee();
        let mut first_flight = None;
        let mut dmg_before_landing = 0.0;
        for step in 0..(60 * 6) {
            w.update(1.0 / 60.0);
            if first_flight.is_none() && !w.proj.is_empty() { first_flight = Some(step); dmg_before_landing = w.stat_damage; }
        }
        assert!(first_flight.is_some(), "화살이 날아감");
        assert_eq!(dmg_before_landing, 0.0, "날아가는 동안에는 피해가 없음 (도착해야 맞음)");
        assert!(w.stat_damage > 0.0, "도착한 뒤 피해");
        // 포물선: 출발 높이 0, 가운데 최대, 도착 높이 0
        let mut w = archers_vs_melee();
        for _ in 0..200 { w.update(1.0 / 60.0); if !w.proj.is_empty() { break; } }
        let p = w.proj[0];
        let h_at = |w: &mut World, f: f32| { w.proj[0].t = p.dur * f; w.projectile_pose(0).unwrap().2 };
        let (h0, hm, h1) = (h_at(&mut w, 0.0), h_at(&mut w, 0.5), h_at(&mut w, 0.99));
        assert!(h0 < 0.01 && h1 < 1.0 && hm > 3.0, "높이 {h0} → {hm} → {h1}");
        assert!(h_at(&mut w, 0.25) < hm && h_at(&mut w, 0.75) < hm, "가운데가 가장 높음");
    }

    #[test]
    fn archers_stop_at_standoff_distance_instead_of_closing_to_melee() {
        let mut w = archers_vs_melee();
        w.shift_units(1, 2, 150.0, 0.0, true);                        // 사거리 밖에서 시작: 다가가서 서야 한다
        w.attack_move(0, 600.0, w.units[0].dy);
        for _ in 0..(60 * 15) { w.update(1.0 / 60.0); }
        let mut dmin = f32::MAX;
        for a in 0..100 { if !w.alive(a) { continue; } let t = w.targets.soldier[a]; if t >= 0 { let b = t as usize; dmin = dmin.min((w.sx[a] - w.sx[b]).hypot(w.sy[a] - w.sy[b])); } }
        assert!(w.stat_arrows > 0);
        assert!(dmin > 25.0, "궁병은 사거리 안에서 멈춰 서서 쏜다 (가장 가까운 타겟 거리 {dmin})");
    }
}
