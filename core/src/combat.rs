//! 공격 (병사 단위). 지금은 연출만: 체력·피해는 아직 없다.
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
            self.atk_cd[a] = self.attack_interval * self.sph[a];       // 병사마다 0.85~1.15배: 일제히 떨리지 않게
            self.shk_t[a] = 0.0; self.shk_x[a] = ux * AMP_ATTACK; self.shk_y[a] = uy * AMP_ATTACK;   // 공격: 타겟 방향
            self.shk_t[b] = 0.0; self.shk_x[b] = ux * AMP_HIT;    self.shk_y[b] = uy * AMP_HIT;      // 피격: 맞은 반대(공격자에서 멀어지는) 방향
            self.stat_attacks += 1;
        }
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
        w.attack_interval = 0.5;
        for _ in 0..(60 * 3) { w.update(1.0 / 60.0); }
        // 3초 동안 a 가 0.5초×(0.85~1.15) 간격으로 반복 공격: 대략 5~7회
        assert!(w.stat_attacks >= 5 && w.stat_attacks <= 8, "공격 횟수 {}", w.stat_attacks);
        // 공격을 끄고 떨림이 끝나면 오프셋이 0
        w.attack = false;
        for _ in 0..30 { w.update(1.0 / 60.0); }
        assert!(w.ox[3] == 0.0 && w.ox[100] == 0.0, "떨림이 끝나면 오프셋 0");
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
