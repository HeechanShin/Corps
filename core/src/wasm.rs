//! 웹(wasm-bindgen) 셸. 코어 로직은 전혀 포함하지 않고 World를 JS에 노출만 한다.
//! 병사 위치는 복사 없이 wasm 메모리를 직접 Float32Array로 읽는다 (sx_ptr/sy_ptr).
use crate::formation::{FORM_COUNT, UNIT_SIZE};
use crate::raster::{Raster as Rast, PALETTE};
use crate::world::World;
use wasm_bindgen::prelude::*;

fn corps_core_noise(noise: f32) -> f32 { crate::world::SOLDIER_NOISE * noise }

#[wasm_bindgen]
pub struct Core { w: World }

#[wasm_bindgen]
impl Core {
    #[wasm_bindgen(constructor)]
    pub fn new(seed: u32) -> Core { Core { w: World::new(seed) } }

    pub fn spawn(&mut self, count: usize) { self.w.spawn(count); }
    pub fn reset(&mut self) { self.w.reset(); }
    pub fn update(&mut self, dt: f32) { self.w.update(dt); }

    pub fn soldier_count(&self) -> usize { self.w.soldier_count() }
    pub fn unit_count(&self) -> usize { self.w.units.len() }
    pub fn unit_size(&self) -> usize { UNIT_SIZE }
    pub fn sx_ptr(&self) -> *const f32 { self.w.sx.as_ptr() }
    pub fn sy_ptr(&self) -> *const f32 { self.w.sy.as_ptr() }

    pub fn set_roam(&mut self, v: bool) { self.w.roam = v; }
    pub fn roam(&self) -> bool { self.w.roam }
    pub fn set_cohesion(&mut self, v: bool) { self.w.cohesion = v; }
    pub fn cohesion(&self) -> bool { self.w.cohesion }
    /// 적군 병사끼리 충돌 on/off, 진영 지정, 직전 프레임의 겹친 적군 병사 쌍 수
    pub fn set_soldier_collision(&mut self, v: bool) { self.w.soldier_collision = v; }
    pub fn soldier_collision(&self) -> bool { self.w.soldier_collision }
    pub fn set_faction(&mut self, ui: usize, f: u8) { self.w.set_faction(ui, f); }
    pub fn contacts(&self) -> u64 { self.w.collider.contacts }
    // ----- 자동공격 범위 / 타겟 (level: 0=병사, 1=백부장, 2=천부장, 3=만부장) -----
    /// 타겟이 있는 개체가 타겟 쪽으로 자동 접근 (공격은 아직 없음)
    /// 타겟이 있는 병사가 타겟 병사 쪽으로 걸어감 (슬롯에서 일정 거리까지). 기본 꺼짐
    pub fn set_soldier_approach(&mut self, v: bool) { self.w.soldier_approach = v; }
    pub fn soldier_approach(&self) -> bool { self.w.soldier_approach }
    pub fn set_auto_approach(&mut self, v: bool) { self.w.auto_approach = v; }
    pub fn auto_approach(&self) -> bool { self.w.auto_approach }
    /// 부대 a..b 를 즉시 (dx, dy) 만큼 옮긴다 (병사 위치 포함). 시나리오 배치용
    pub fn shift_units(&mut self, a: usize, b: usize, dx: f32, dy: f32) { let b = b.min(self.w.units.len()); if a < b { self.w.shift_units(a, b, dx, dy, true); } }
    /// 외곽 원 사이 간격 (level 0=부대 1=천부장 2=만부장). 직전 프레임의 원 기준
    pub fn hull_gap(&self, level: usize, a: usize, b: usize) -> f32 {
        let h = &self.w.collider.h[level.min(2)];
        if a < h.len() && b < h.len() { crate::target::gap(h[a], h[b]) } else { f32::NAN }
    }
    // ----- GPU 프로토타입용: 병사 이동 루프만 단독 실행 / 입력 배열 노출 -----
    pub fn follow_step(&mut self, dt: f32) { self.w.follow_soldiers(dt); }
    pub fn tx_ptr(&self) -> *const f32 { self.w.tx.as_ptr() }
    pub fn ty_ptr(&self) -> *const f32 { self.w.ty.as_ptr() }
    pub fn sph_ptr(&self) -> *const f32 { self.w.sph.as_ptr() }
    pub fn ph_ptr(&self) -> *const f32 { self.w.ph.as_ptr() }
    pub fn noise_table_ptr(&self) -> *const f32 { self.w.noise_table().as_ptr() }
    pub fn sim_time(&self) -> f32 { self.w.sim_time() }
    /// 병사 속도 노이즈 진폭 (SOLDIER_NOISE × noise)
    pub fn soldier_noise_amp(&self) -> f32 { corps_core_noise(self.w.noise) }
    pub fn set_apply_formation_all(&mut self, form: usize) {
        for i in 0..self.w.units.len() { let f = self.w.units[i].face; self.w.apply_formation(i, form, f); }
    }
    // ----- 공격(떨림 연출)과 타겟 유지 -----
    /// 진영별 색 구분 (표시 전용)
    pub fn set_color_by_faction(&mut self, v: bool) { self.w.color_by_faction = v; }
    pub fn color_by_faction(&self) -> bool { self.w.color_by_faction }
    // ----- 병사 능력치 (전부 소수): 체력 / 공격력 / 공격속도(공격 간격, 초) -----
    /// 전 병사 + 앞으로 생길 병사의 능력치를 통일 (체력은 가득 채움)
    pub fn set_default_stats(&mut self, hp: f32, attack: f32, interval: f32) { self.w.set_default_stats(hp, attack, interval); }
    /// 부대(100명) 전체 업그레이드
    pub fn set_unit_stats(&mut self, unit: usize, hp: f32, attack: f32, interval: f32) { self.w.set_unit_stats(unit, hp, attack, interval); }
    pub fn set_soldier_stats(&mut self, i: usize, hp: f32, attack: f32, interval: f32) { self.w.set_soldier_stats(i, hp, attack, interval); }
    /// [현재 체력, 최대 체력, 공격력, 공격 간격]
    pub fn soldier_stats(&self, i: usize) -> Vec<f32> {
        if i < self.w.hp.len() { vec![self.w.hp[i], self.w.hp_max[i], self.w.atk_power[i], self.w.atk_int[i]] } else { vec![] }
    }
    /// [평균 체력, 최소 체력, 체력 0 병사 수]
    pub fn hp_summary(&self) -> Vec<f32> { self.w.hp_summary().to_vec() }
    /// 지금까지 입힌 피해 합계
    pub fn damage_total(&self) -> f64 { self.w.stat_damage }
    /// 접근 시 걷는 대신 달려감 (기본 꺼짐)
    pub fn set_soldier_run(&mut self, v: bool) { self.w.soldier_run = v; }
    pub fn soldier_run(&self) -> bool { self.w.soldier_run }
    // ----- 공격 명령(어택땅)과 사망 -----
    /// 공격 명령: 목적지로 이동하다 적을 만나면 교전(병사 전원 동원), 적이 없어지면 다시 이동
    pub fn attack_move(&mut self, ui: usize, x: f32, y: f32) { self.w.attack_move(ui, x, y); }
    pub fn unit_attack_cmd(&self, ui: usize) -> bool { self.w.units.get(ui).map_or(false, |u| u.attack_cmd) }
    /// 공격 명령 중인 부대의 병사가 타겟을 찾는 범위 / 슬롯에서 벗어날 수 있는 최대 거리
    pub fn set_cmd_range(&mut self, v: f32) { self.w.cmd_range = v; }
    pub fn set_cmd_leash(&mut self, v: f32) { self.w.cmd_leash = v; }
    /// 사망 처리 on/off (체력 0 이면 전투에서 빠지고 사라짐). 기본 켜짐
    pub fn set_death(&mut self, v: bool) { self.w.death = v; }
    pub fn death(&self) -> bool { self.w.death }
    pub fn alive_count(&self) -> usize { self.w.alive_count() }
    pub fn unit_alive(&self, ui: usize) -> u32 { self.w.unit_alive.get(ui).copied().unwrap_or(0) }
    pub fn deaths_total(&self) -> f64 { self.w.stat_deaths as f64 }
    /// 부대에서 지금까지 한 번이라도 공격에 성공한 병사 수
    pub fn attack_participants(&self, ui: usize) -> u32 {
        if ui >= self.w.units.len() { return 0; }
        let f = self.w.units[ui].first;
        (f..f + crate::formation::UNIT_SIZE).filter(|&i| self.w.atk_done[i] > 0).count() as u32
    }
    // ----- 군단/그룹 단위 명령: 부대 a..b 를 한 무리로 (무리 중심이 (x, y) 로, 각 부대는 자기 위치를 유지한 채 같은 만큼 이동) -----
    /// 위계별 동시 명령: level 0=부대 1=천부장 그룹 2=만부장 그룹(군단). 단위마다 따로, 서로 다른 위치로 동시에 걸 수 있다.
    /// 부대의 이동은 자기·천부장·만부장 명령 방향의 가중 평균 (가중치는 set_intent_weights)
    pub fn order_move_node(&mut self, level: usize, idx: usize, x: f32, y: f32) { self.w.order_move_node(level, idx, x, y); }
    pub fn attack_move_node(&mut self, level: usize, idx: usize, x: f32, y: f32) { self.w.attack_move_node(level, idx, x, y); }
    pub fn clear_order(&mut self, level: usize, idx: usize) { self.w.clear_order(level, idx); }
    pub fn clear_all_orders(&mut self) { self.w.clear_all_orders(); }
    /// 명령 가중치 [백부장, 천부장, 만부장]
    pub fn set_intent_weights(&mut self, w0: f32, w1: f32, w2: f32) { self.w.intent_w = [w0, w1, w2]; }
    /// 명령 중인 단위: [level, 중심x, 중심y, 목적지x, 목적지y, 공격(1/0)] 반복
    pub fn order_lines(&self) -> Vec<f32> { self.w.order_lines() }
    // ----- 지형 (위계별 LOD): 종류 0 평지 1 진흙(×0.7) 2 늪(×0.4) 3 작은 장애물 4 중간 장애물 5 큰 장애물 -----
    /// 흐름장 길찾기 on/off (기본 켜짐). 끄면 이동 명령은 직선으로 가다 장애물에 막힘
    /// 부대 사이 국소 회피 on/off (기본 켜짐)
    // ----- 작전(교전 수칙): 군단 m 이 작전을 고르면 천부장 그룹들에게 역할과 단계별 명령을 낸다 -----
    /// 두 군단(0=왼쪽·진영0, 1=오른쪽·진영1)을 마주 보게 배치 (각 1만 명)
    pub fn setup_duel(&mut self, separation: f32) { self.w.setup_duel(separation); }
    /// 장애물 전장에서의 대결 배치: 가운데 능선(틈 둘)과 진흙·늪·바위가 있는 지형. 전장 중심은 (4000, 4000)
    pub fn setup_duel_obstacles(&mut self, separation: f32) { self.w.setup_duel_at(separation, false, (4000.0, 4000.0)); self.w.build_obstacle_field((4000.0, 4000.0)); }
    /// 작전 id: 0 없음 1 돌진 2 방어 후 반격 3 측면 기동 4 양익 포위 5 유인 후 역습
    pub fn set_plan(&mut self, corps: usize, id: u8) { self.w.set_plan(corps, crate::tactics::Plan::from_id(id)); }
    pub fn plan_id(&self, corps: usize) -> u8 { self.w.plan_of(corps).id() }
    pub fn plan_name(id: u8) -> String { crate::tactics::Plan::from_id(id).name().to_string() }
    /// 수칙: 천부장 그룹 생존 비율이 이 값 아래면 후퇴 (0 = 없음)
    pub fn set_retreat_ratio(&mut self, corps: usize, r: f32) { self.w.set_retreat_ratio(corps, r); }
    pub fn corps_alive(&self, corps: usize) -> u32 { self.w.corps_alive(corps) }
    /// 후퇴 중이라 싸우지 않는 병사 수 / 전투 가능한 병사 수
    pub fn corps_retired(&self, corps: usize) -> u32 { self.w.corps_retired(corps) }
    pub fn corps_active(&self, corps: usize) -> u32 { self.w.corps_active(corps) }
    /// 교전 수칙 세트를 군단 전체에 건다: 0 없음 1 부대 교대 2 후퇴(부대 25%·그룹 40%) 3 그룹 지원 4 접촉 시 방진 5 전부
    pub fn set_roe_preset(&mut self, corps: usize, id: u8) { self.w.set_roe_preset(corps, id); }
    /// 수칙 발동 횟수 [부대 후퇴, 그룹 후퇴, 교대, 지원, 부대 복귀, 그룹 복귀]
    pub fn roe_stats(&self) -> Vec<u32> { self.w.roe_stats.to_vec() }
    // ----- 원거리 공격 (궁병): 멀리서 쏘지만 느리고 약하다 (사거리 80 · 간격 1.8초 · 피해 0.4), 화살은 포물선으로 날아간다 -----
    pub fn set_unit_archers(&mut self, ui: usize) { self.w.set_unit_archers(ui); }
    /// 대결 배치 때 천부장 그룹마다 맨 뒤 n개 부대를 궁병으로 (0 = 없음)
    pub fn set_deploy_archers(&mut self, n: usize) { self.w.deploy_archers = n; }
    pub fn projectile_count(&self) -> usize { self.w.proj.len() }
    /// 화살 i 의 [바닥 x, 바닥 y, 높이] (없으면 빈 배열)
    pub fn projectile_pose(&self, i: usize) -> Vec<f32> { self.w.projectile_pose(i).map_or(vec![], |p| vec![p.0, p.1, p.2]) }
    pub fn arrows_fired(&self) -> f64 { self.w.stat_arrows as f64 }
    pub fn set_local_avoid(&mut self, v: bool) { self.w.local_avoid = v; }
    pub fn local_avoid(&self) -> bool { self.w.local_avoid }
    pub fn set_use_flow(&mut self, v: bool) { self.w.use_flow = v; }
    pub fn use_flow(&self) -> bool { self.w.use_flow }
    /// 지금까지 계산한 흐름장 수
    pub fn flows_computed(&self) -> f64 { self.w.pathing.computed as f64 }
    pub fn terrain_demo(&mut self, seed: u32) { self.w.terrain.demo(seed); }
    pub fn terrain_clear(&mut self) { self.w.terrain.clear(); }
    pub fn terrain_paint_rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, kind: u8) { self.w.terrain.paint_rect(x0, y0, x1, y1, kind); }
    pub fn terrain_paint_circle(&mut self, x: f32, y: f32, r: f32, kind: u8) { self.w.terrain.paint_circle(x, y, r, kind); }
    /// 칠한 뒤 한 번 호출 (위계별 통행 마스크 다시 만듦)
    pub fn terrain_rebuild(&mut self) { self.w.terrain.rebuild(); }
    pub fn terrain_version(&self) -> u32 { self.w.terrain.version }
    pub fn terrain_active(&self) -> bool { self.w.terrain.active }
    /// 렌더용 이미지 [너비, 높이, 칸 크기] / RGBA. level 0 = 전부(8px), 2 = 중간 이상(32px), 3 = 큰 것만(64px)
    pub fn terrain_image_info(&self, level: usize) -> Vec<f32> { let (w, h, cs, _) = self.w.terrain.image(level); vec![w as f32, h as f32, cs] }
    pub fn terrain_image(&self, level: usize) -> Vec<u8> { self.w.terrain.image(level).3 }
    pub fn order_move_group(&mut self, a: usize, b: usize, x: f32, y: f32) { self.w.order_move_group(a, b, x, y); }
    pub fn attack_move_group(&mut self, a: usize, b: usize, x: f32, y: f32) { self.w.attack_move_group(a, b, x, y); }
    /// 그룹 외곽 원 [x, y, r] (level 1=천부장 그룹, 2=군단). 없으면 빈 배열
    pub fn group_circle(&self, level: usize, idx: usize) -> Vec<f32> {
        let h = &self.w.collider.h[level.clamp(1, 2)];
        match h.get(idx) { Some(c) if c.2 >= 0.0 => vec![c.0, c.1, c.2], _ => vec![] }
    }
    /// 지휘관(부대·천부장·만부장) 단위 충돌을 적 부대끼리도 적용 (기본 꺼짐: 적끼리는 파고들어 교전)
    pub fn set_enemy_commander_collision(&mut self, v: bool) { self.w.enemy_commander_collision = v; }
    pub fn set_attack(&mut self, v: bool) { self.w.attack = v; }
    pub fn attack(&self) -> bool { self.w.attack }
    pub fn set_attack_range(&mut self, v: f32) { self.w.attack_range = v; }
    /// 전 병사의 공격속도(공격 간격, 초)
    pub fn set_attack_interval(&mut self, v: f32) { self.w.set_attack_interval_all(v); }
    /// 타겟 해제 범위 배수 (≤0 이면 유지 안 함), 갈아타기 여유 (범위 대비 비율)
    pub fn set_target_release(&mut self, v: f32) { self.w.release_factor = v; }
    pub fn set_switch_margin(&mut self, v: f32) { self.w.switch_margin = v; }
    /// 지금까지 일어난 공격 횟수
    pub fn attacks_total(&self) -> f64 { self.w.stat_attacks as f64 }
    pub fn set_targeting(&mut self, v: bool) { self.w.targeting = v; }
    pub fn set_range(&mut self, level: usize, idx: usize, r: f32) { self.w.set_range(level, idx, r); }
    pub fn set_default_range(&mut self, level: usize, r: f32) { self.w.set_default_range(level, r); }
    pub fn range_of(&self, level: usize, idx: usize) -> f32 { self.w.range_of(level, idx) }
    /// 타겟 번호, 없으면 -1
    pub fn target_of(&self, level: usize, idx: usize) -> i32 { self.w.target(level, idx).map(|t| t as i32).unwrap_or(-1) }
    /// 타겟이 있는 개체 수 [병사, 백부장, 천부장, 만부장]
    pub fn target_counts(&self) -> Vec<u32> {
        let c = |v: &Vec<i32>| v.iter().filter(|t| **t >= 0).count() as u32;
        let t = &self.w.targets;
        vec![c(&t.soldier), c(&t.unit), c(&t.g1), c(&t.g2)]
    }
    /// 디버그 선: level 1~3 의 [x0,y0,x1,y1,...] (자기 원 중심 → 타겟 원 중심)
    pub fn target_lines(&self, level: usize) -> Vec<f32> { self.w.target_lines(level) }
    pub fn set_noise(&mut self, v: f32) { self.w.noise = v; }
    pub fn noise(&self) -> f32 { self.w.noise }
    pub fn set_time_scale(&mut self, v: f32) { self.w.time_scale = v; }

    pub fn pick_unit(&self, wx: f32, wy: f32, zoom: f32) -> i32 {
        self.w.pick_unit(wx, wy, zoom).map(|i| i as i32).unwrap_or(-1)
    }
    pub fn order_move(&mut self, ui: usize, x: f32, y: f32) { if ui < self.w.units.len() { self.w.order_move(ui, x, y); } }
    pub fn apply_formation(&mut self, ui: usize, form: usize) {
        if ui < self.w.units.len() { let f = self.w.units[ui].face; self.w.apply_formation(ui, form, f); }
    }

    /// [cx, cy, 목적지x, 목적지y, form, face]
    pub fn unit_info(&self, ui: usize) -> Vec<f32> {
        let u = &self.w.units[ui];
        let (gx, gy) = self.w.goal(ui);
        vec![u.cx, u.cy, gx, gy, u.form as f32, u.face]
    }
    /// 부대 색 팔레트 (RGB 6색 = 18바이트)
    pub fn palette(&self) -> Vec<u8> { PALETTE.iter().flat_map(|c| *c).collect() }
    pub fn formation_count(&self) -> usize { FORM_COUNT }
    pub fn formation_radius(&self, k: usize) -> f32 { self.w.forms[k].radius }
    pub fn formation_slots(&self, k: usize) -> Vec<f32> { self.w.forms[k].slots.iter().flat_map(|s| *s).collect() }

    /// [x0, y0, x1, y1]
    pub fn bounds(&self) -> Vec<f32> { self.w.bounds().to_vec() }
    /// LOD 덩어리 (level 1=부대, 2=천부장 그룹): 6개씩 [x,y,r,부대수,색,선택]
    pub fn blobs(&self, level: u8, selected: i32) -> Vec<f32> { self.w.blobs(level, selected) }
    /// 충돌 범위 디버그 (li 0..3): 3개씩 [x,y,r]
    pub fn debug_groups(&self, li: usize) -> Vec<f32> {
        self.w.build_groups(li).iter().flat_map(|g| [g.x, g.y, g.r]).collect()
    }
}

/// 소프트웨어 래스터라이저 (배경·격자·병사). 결과 버퍼는 out_ptr()로 wasm 메모리에서 직접 읽는다.
#[wasm_bindgen]
pub struct Raster { r: Rast }

#[wasm_bindgen]
impl Raster {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Raster { Raster { r: Rast::new() } }
    pub fn resize(&mut self, w: usize, h: usize) { self.r.resize(w, h); }
    pub fn out_ptr(&self) -> *const u8 { self.r.out.as_ptr() as *const u8 }
    /// scale = 줌 × devicePixelRatio (월드 1단위당 기기 픽셀)
    pub fn render(&mut self, core: &Core, cam_x: f32, cam_y: f32, scale: f32, selected: i32, soldiers: bool) {
        self.r.render(&core.w, cam_x, cam_y, scale, selected, soldiers);
    }
}
