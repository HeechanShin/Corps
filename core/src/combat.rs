//! 공격 (병사 단위). 능력치(체력·공격력·공격속도)는 병사별 f32 배열이고, 공격이 맞으면 피해가 체력에서 빠진다.
//! 체력이 0 이 되어도 아직 죽지는 않는다 (사망 처리는 다음 단계).
//! 타겟(`targets.soldier`)이 접촉 거리(`attack_range`, 병사 원 사이 간격) 안이면 `attack_interval` 마다 공격한다.
//!   - 공격한 병사: 타겟 방향으로 살짝 떨림
//!   - 맞은 병사:   맞은 반대 방향(공격자로부터 멀어지는 쪽)으로 살짝 떨림
//! 떨림은 **렌더 전용 오프셋**(`ox`,`oy`)이다. 시뮬레이션 위치(`sx`,`sy`)·충돌·대형은 건드리지 않는다.
//! 오프셋 = 방향 × 진폭 × sin(2π·f·t) × (1 − t/T): 몇 번 흔들리고 선형으로 잦아든다.
use crate::collide::SOLDIER_R;
use crate::world::World;
use std::f32::consts::TAU;

/// 떨림 지속 시간(초), 주파수(Hz), 진폭(월드 단위. 병사 간격 2.2 의 절반 이하)
pub const SHAKE_T: f32 = 0.25;
pub const SHAKE_HZ: f32 = 16.0;
pub const AMP_ATTACK: f32 = 0.9;
pub const AMP_HIT: f32 = 0.7;

impl World {
    /// 타겟이 접촉 거리 안에 있고 쿨다운이 끝난 병사가 공격한다 (공격자·피격자 모두 떨림 시작)
    pub fn update_attacks(&mut self, dt: f32) {
        let n = self.soldier_count();
        if self.targets.soldier.len() != n || self.atk_cd.len() != n { return; }
        for a in 0..n {
            self.atk_cd[a] = (self.atk_cd[a] - dt).max(-1.0);
            if self.atk_cd[a] > 0.0 { continue; }
            let t = self.targets.soldier[a];
            if t < 0 { continue; }
            let b = t as usize;
            let (dx, dy) = (self.sx[b] - self.sx[a], self.sy[b] - self.sy[a]);
            let d = dx.hypot(dy);
            if d < 1e-4 || d - 2.0 * SOLDIER_R > self.attack_range { continue; }
            let (ux, uy) = (dx / d, dy / d);
            self.atk_cd[a] = self.atk_int[a];                          // 공격속도: 공격 간격(초). 병사별 값 (업그레이드로 변경 가능)
            self.shk_t[a] = 0.0; self.shk_x[a] = ux * AMP_ATTACK; self.shk_y[a] = uy * AMP_ATTACK;   // 공격: 타겟 방향
            self.shk_t[b] = 0.0; self.shk_x[b] = ux * AMP_HIT;    self.shk_y[b] = uy * AMP_HIT;      // 피격: 맞은 반대(공격자에서 멀어지는) 방향
            self.stat_attacks += 1;
            // 피해: 공격자의 공격력만큼 체력이 줄어든다 (0 아래로는 내려가지 않음)
            let dealt = self.atk_power[a].min(self.hp[b]);
            self.hp[b] = (self.hp[b] - self.atk_power[a]).max(0.0);
            self.stat_damage += dealt as f64;
        }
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
    fn attacker_shakes_toward_target_and_victim_away_from_attacker_render_only() {
        let mut w = pair(1.0);                       // 간격 1.0 ≤ attack_range(2.0), 타겟 범위(10) 안
        let (sx3, sx100) = (w.sx[3], w.sx[100]);
        let (mut max_a, mut min_a, mut max_b, mut min_b) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        let mut first_seen = None;
        for f in 0..30 {
            w.update(1.0 / 60.0);
            if w.ox[3].abs() > 1e-6 && first_seen.is_none() { first_seen = Some((f, w.ox[3], w.ox[100])); }
            max_a = max_a.max(w.ox[3]); min_a = min_a.min(w.ox[3]); max_b = max_b.max(w.ox[100]); min_b = min_b.min(w.ox[100]);
            assert!(w.oy[3].abs() < 1e-6 && w.oy[100].abs() < 1e-6, "공격 축(+x)과 수직인 떨림은 없음");
        }
        let (_, oa, ob) = first_seen.expect("공격이 일어나 떨림이 시작되어야 함");
        // 첫 움직임: 공격자는 타겟 방향(+x), 피격자는 공격자에서 멀어지는 방향(+x)으로
        assert!(oa > 0.0 && ob > 0.0, "처음 움직임 방향 공격자 {oa}, 피격자 {ob}");
        // 떨림: 앞뒤로 흔들림 (양쪽 부호 모두), 진폭은 설정한 값 이하
        assert!(min_a < -0.05 && min_b < -0.05, "되돌아오며 떨림");
        assert!(max_a <= AMP_ATTACK + 1e-4 && max_b <= AMP_HIT + 1e-4);
        // 렌더 전용: 시뮬레이션 위치는 그대로
        assert_eq!((w.sx[3], w.sx[100]), (sx3, sx100), "떨림은 시뮬레이션 위치를 바꾸지 않음");
        assert!(w.stat_attacks >= 1);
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
        assert_eq!(w.hp[100], 0.0, "체력은 0 아래로 내려가지 않음 (아직 죽지는 않음)");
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
}
