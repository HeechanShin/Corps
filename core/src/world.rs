use crate::collide::SoldierCollider;
use crate::formation::{formations, Formation, FORM_COUNT, FORM_SQUARE, UNIT_SIZE};
use crate::rng::Rng;
use crate::target::{Targets, DEFAULT_RANGE};
use std::cmp::Ordering;
use std::f32::consts::{FRAC_PI_2, TAU};

/// 계층: 부대(백부장, 100명) → 천부장 그룹(10부대) → 만부장 그룹(100부대)
pub const G1: usize = 10;
pub const G2: usize = 100;
pub const CAP_SOLDIERS: usize = 400_000;

// 자유 이동 속도(px/초): 만부장 < 천부장 < 백부장 (병사는 슬롯을 쫓아가므로 가장 빠름)
pub const SPEED_G2: f32 = 25.0;
pub const SPEED_G1: f32 = 50.0;
pub const SPEED_UNIT: f32 = 80.0;
/// 수동 이동 명령 시 부대 행군 속도(px/초). 슬롯(대형)이 이 속도로 목적지를 향해 이동하고 병사는 슬롯을 따라간다.
pub const MARCH_SPEED: f32 = 100.0;
pub const ARENA: [f32; 4] = [0.0, 0.0, 6500.0, 5000.0];
const OFS_G1: f32 = 320.0;
const OFS_UNIT: f32 = 120.0;
// 응집력: 지휘관에서 leash보다 멀어진 하위 부대를 약하게 끌어당김
const UNIT_LEASH: f32 = 160.0;
const G1_LEASH: f32 = 450.0;
const COH_K: f32 = 0.02;
// 속도 노이즈: 대형이 칼같이 맞춰 움직이지 않도록 지휘관/병사 속도를 조금씩 흔든다.
// World::noise 로 전체 세기를 조절(0 = 끔, 1 = 기본)
const CMD_NOISE: f32 = 0.40;     // 지휘관 속도 배율 변동 ±40% (2~6초마다 새 목표, 부드럽게 보간)
pub const SOLDIER_NOISE: f32 = 0.50; // 병사별 슬롯 추종 속도 변동 (병사마다 고유 주기로 출렁임)
const TABLE_N: usize = 1024;

/// 충돌 레벨 설정.
/// 백부장: 고정 반지름, 겹침 허용 (rough)
/// 천부장: 반지름 = 백부장 위치 표준편차 × 0.5, 약하게 (soft)
/// 만부장: 반지름 = 천부장 위치 표준편차 × 1.0, 병사 위치까지 즉시 분리 (hard)
struct Level {
    size: usize,
    parent: usize,
    fixed: f32,
    std: f32,
    allow: f32,
    k: f32,
    hard: bool,
    iter: usize,
}
const LEVELS: [Level; 3] = [
    Level { size: 1, parent: G1, fixed: 26.0, std: 0.0, allow: 0.5, k: 0.10, hard: false, iter: 1 },
    Level { size: G1, parent: G2, fixed: 0.0, std: 0.5, allow: 0.0, k: 0.30, hard: false, iter: 1 },
    Level { size: G2, parent: usize::MAX, fixed: 0.0, std: 1.0, allow: 0.0, k: 1.00, hard: true, iter: 4 },
];

#[derive(Clone)]
pub struct Unit {
    pub first: usize,
    pub cx: f32,
    pub cy: f32,
    pub dx: f32,
    pub dy: f32,
    pub face: f32,
    pub form: usize,
    /// 진영 (병사 충돌은 서로 다른 진영 사이에서만). 기본: 만부장 단위로 번갈아 (군단 = 진영)
    pub faction: u8,
    /// 공격 명령(어택땅) 중: 목적지로 이동하다 적을 만나면 교전하고, 이 부대의 병사는 전원 교전에 동원된다
    pub attack_cmd: bool,
    /// (읽기용 미러, command.rs 가 갱신) 이 부대에 걸린 이동 명령 목적지 — 부대/천부장/만부장 단위 중 가장 낮은 단위의 것.
    /// 실제 명령은 `World::orders` 에 단위별로 따로 저장된다
    pub gx: f32,
    pub gy: f32,
    pub has_goal: bool,
    /// 직접 이동 명령을 받아 지휘관(천부장) 응집력에서 풀려난 부대. 자유 이동 모드에 들어가면 다시 합류한다
    pub detached: bool,
    // 자유 이동용 상태
    has_wo: bool,
    sm: f32, stm: f32, snt: f32, // 속도 노이즈 상태
    wo: [f32; 2],
    wt: f32,
    rt: f32,
    lx: f32,
    ly: f32,
}

/// 한 지휘 단위(부대/천부장 그룹/만부장 그룹)에 걸린 이동·공격 명령. 단위마다 따로, 동시에 걸 수 있다
#[derive(Clone, Copy)]
pub struct Order {
    pub active: bool,
    /// 공격 명령(어택땅): 이 단위와 그 하위 전체가 도중에 만나는 적과 교전한다
    pub attack: bool,
    /// 독립 행동: 이 명령을 받은 단위는 상위 단위(천부장·만부장)의 명령 의도를 따르지 않는다 (후퇴·교대처럼 상관의 공격 의도를 거슬러야 할 때)
    pub solo: bool,
    /// 정밀 배치: 이 명령을 수행하는 동안 국소 회피(옆걸음·감속)를 받지 않는다 (전열 배치·교대·후퇴처럼 정해진 자리에 정확히 서야 하는 기동)
    pub precise: bool,
    pub gx: f32,
    pub gy: f32,
    pub(crate) prev: f32,   // 직전 프레임의 목적지까지 거리 (진전 판정용)
    pub(crate) stuck: f32,  // 진전이 거의 없는 누적 시간
}
impl Default for Order { fn default() -> Self { Order { active: false, attack: false, solo: false, precise: false, gx: 0.0, gy: 0.0, prev: f32::MAX, stuck: 0.0 } } }

#[derive(Clone, Copy, Debug)]
pub struct Group {
    pub a: usize,
    pub b: usize,
    pub x: f32,
    pub y: f32,
    pub r: f32,
}

#[derive(Clone, Copy)]
struct St2 { wx: f32, wy: f32, t: f32, m: f32, tm: f32, nt: f32 }
#[derive(Clone, Copy)]
struct St1 { ox: f32, oy: f32, t: f32, m: f32, tm: f32, nt: f32 }
impl Default for St2 { fn default() -> Self { St2 { wx: 0.0, wy: 0.0, t: 0.0, m: 1.0, tm: 1.0, nt: 0.0 } } }
impl Default for St1 { fn default() -> Self { St1 { ox: 0.0, oy: 0.0, t: 0.0, m: 1.0, tm: 1.0, nt: 0.0 } } }

/// 속도 배율 m이 2~6초마다 새 목표 tm(1±CMD_NOISE×noise)을 향해 부드럽게 변함
fn noise_step(rng: &mut Rng, noise: f32, m: &mut f32, tm: &mut f32, nt: &mut f32, dt: f32) {
    *nt -= dt;
    if *nt <= 0.0 {
        *tm = 1.0 + rng.range(-1.0, 1.0) * CMD_NOISE * noise;
        *nt = rng.range(2.0, 6.0);
    }
    *m += (*tm - *m) * dt.min(1.0);
}

pub struct World {
    // 병사 한 명당 데이터 (SoA). 30만 명 전부 개별 보관.
    pub sx: Vec<f32>,
    pub sy: Vec<f32>,
    pub tx: Vec<f32>,
    pub ty: Vec<f32>,
    pub sph: Vec<f32>,
    pub ph: Vec<f32>, // 병사별 노이즈 위상 [0,1)
    pub units: Vec<Unit>,
    /// 단위별 명령: [0]=부대(백부장) [1]=천부장 그룹 [2]=만부장 그룹. 동시에 여러 단위·여러 위치에 걸 수 있다
    pub orders: [Vec<Order>; 3],
    /// 명령 가중치 [백부장, 천부장, 만부장]: 부대의 이동 = 세 단위 명령의 의도 방향의 가중 평균
    pub intent_w: [f32; 3],
    /// 천부장 단위 명령을 받아 만부장 응집력에서 풀려난 천부장 그룹
    pub g1_detached: Vec<bool>,
    /// 위계별 지형 (장애물·속도 지형)
    pub terrain: crate::terrain::Terrain,
    /// 흐름장 길찾기 (지형이 있을 때 이동 명령이 장애물을 돌아가게). 끄면 직선
    pub pathing: crate::path::Pather,
    pub use_flow: bool,
    /// 부대 사이 국소 회피 (아군끼리 예측 충돌 시 비켜 가고, 앞 부대가 막히면 속도를 맞춰 줄을 섬). 기본 켜짐
    pub local_avoid: bool,
    /// 군단별 작전 상태 (작전 없음이면 기존대로 직접 명령만)
    pub tac: Vec<crate::tactics::TacState>,
    pub(crate) tac_clock: f32,
    pub(crate) attack_buf: Vec<(u32, u32)>,
    /// 수칙(교전 규칙): 부대(백부장) 단위 / 천부장 그룹 단위. 기본은 전부 꺼짐
    pub roe0: Vec<crate::roe::Roe0>,
    pub roe1: Vec<crate::roe::Roe1>,
    /// 후퇴해서 더는 싸우지 않는 부대 / 천부장 그룹 (상위 명령을 따르지 않음)
    pub retired_u: Vec<bool>,
    pub retired_g1: Vec<bool>,
    pub(crate) roe_clock: f32,
    /// 수칙 발동 횟수: [부대 후퇴, 그룹 후퇴, 교대, 지원, 부대 복귀, 그룹 복귀]
    pub roe_stats: [u32; 6],
    pub(crate) yielded: Vec<bool>,
    pub forms: Vec<Formation>,
    rng: Rng,
    pub roam: bool,
    pub cohesion: bool,
    pub time_scale: f32,
    pub noise: f32,
    /// 적군 병사끼리 충돌 (끄면 병사 충돌 계산을 건너뜀)
    pub soldier_collision: bool,
    pub collider: SoldierCollider,
    /// 자동공격 타겟 설정 on/off (공격·접근 이동은 아직 없음), 타겟 결과, 개체별 범위
    pub targeting: bool,
    /// 타겟을 몇 프레임마다 다시 정할지 (60Hz 로 매 프레임 정할 필요 없음. 기본 6 = 초당 10회)
    pub target_interval: u32,
    /// 타겟이 있는 개체가 타겟 쪽으로 자동 접근 (기본 꺼짐: 직접 명령과 섞이지 않게)
    pub auto_approach: bool,
    /// 타겟이 있는 병사가 타겟 병사 쪽으로 **걸어감** (슬롯 목표를 앞쪽으로 SOLDIER_LEASH 까지만 옮김). 기본 켜짐
    pub soldier_approach: bool,
    /// 걷는 대신 **달려감** (접근 속도가 SOLDIER_RUN_SPEED). 기본 꺼짐
    pub soldier_run: bool,
    /// 병사별 접근 오프셋 (슬롯에서 타겟 쪽으로 옮긴 만큼). follow 가 슬롯+오프셋을 쫓는다
    pub apx: Vec<f32>,
    pub apy: Vec<f32>,
    // 병사별 능력치 (전부 소수). 업그레이드는 이 값을 바꾸면 된다
    pub hp: Vec<f32>,
    pub hp_max: Vec<f32>,
    pub atk_power: Vec<f32>,
    pub atk_int: Vec<f32>,
    /// 새 병사의 기본 능력치: 체력 / 공격력 / 공격 간격(초, 공격속도)
    pub default_hp: f32,
    pub default_attack: f32,
    /// 지금까지 입힌 피해 합계
    pub stat_damage: f64,
    /// 사망 처리: 체력이 0 이 되면 전투에서 빠지고 화면에서 사라진다 (끄면 체력 0 이어도 계속 싸움). 기본 켜짐
    pub death: bool,
    /// 지휘관(부대·천부장·만부장) 단위 충돌을 적 부대끼리도 적용할지. 기본 꺼짐: 아군끼리만 밀어내고, 적끼리는 파고들어 교전한다
    /// (적 병사끼리의 겹침은 병사 단위 충돌이 막는다). 켜면 적 군단은 서로의 원을 뚫지 못한다.
    pub enemy_commander_collision: bool,
    /// 부대별 생존 병사 수 / 누적 사망 / 병사별 공격 성공 횟수
    pub unit_alive: Vec<u32>,
    /// 부대별: 죽은 병사가 생겨 재배치가 필요한가 / 재배치 쿨다운(초)
    pub pack_dirty: Vec<bool>,
    pub pack_cd: Vec<f32>,
    pub stat_deaths: u64,
    pub atk_done: Vec<u32>,
    /// 공격 명령 중인 부대의 병사: 타겟을 찾는 범위(병사 원 간격)와 슬롯에서 벗어날 수 있는 최대 거리
    pub cmd_range: f32,
    pub cmd_leash: f32,
    /// 공격(떨림 연출) on/off, 접촉 거리(병사 원 사이 간격), 공격 간격(초)
    /// 표시: 진영별로 색을 구분 (기본은 천부장 그룹별 색)
    pub color_by_faction: bool,
    pub attack: bool,
    pub attack_range: f32,
    /// 병사별 공격 거리 (병사 원 사이 간격). 0 이하면 전역 `attack_range`(근접). 원거리 병사는 이 값이 크고, 쏜 화살은 포물선으로 날아가 도착해야 피해를 준다
    pub atk_rng: Vec<f32>,
    pub proj: Vec<crate::combat::Projectile>,
    /// 화살 속도 (px/초)
    pub proj_speed: f32,
    pub stat_arrows: u64,
    /// 배치할 때 천부장 그룹마다 맨 뒤 몇 개 부대를 궁병으로 편성할지 (0 = 없음)
    pub deploy_archers: usize,
    pub attack_interval: f32,
    /// 타겟 유지: 해제 범위 = 범위 × release_factor (≤0 이면 유지 안 함 = 매번 가장 가까운 적),
    /// 새로 찾은 적이 현재 타겟보다 (범위 × switch_margin) 넘게 가까워야 갈아탐
    pub release_factor: f32,
    pub switch_margin: f32,
    // 병사별 공격 쿨다운 / 떨림 상태 / 렌더 오프셋
    pub atk_cd: Vec<f32>,
    pub shk_t: Vec<f32>,
    pub shk_x: Vec<f32>,
    pub shk_y: Vec<f32>,
    /// 공격 모션(막대 휘두르기): 공격 시작 후 경과 시간(없으면 INFINITY)과 타겟 방향 각도
    pub swg_t: Vec<f32>,
    pub swg_a: Vec<f32>,
    pub ox: Vec<f32>,
    pub oy: Vec<f32>,
    pub stat_attacks: u64,
    frame: u64,
    pub targets: Targets,
    pub soldier_range: Vec<f32>,
    pub unit_range: Vec<f32>,
    pub g1_range: Vec<f32>,
    pub g2_range: Vec<f32>,
    pub default_range: [f32; 4],
    pub soldier_range_max: f32,
    time: f32,
    table: Vec<f32>,
    st2: Vec<St2>,
    st1: Vec<St1>,
}

fn center(pts: &[[f32; 2]]) -> [f32; 2] {
    let (mut x, mut y) = (0.0, 0.0);
    for p in pts { x += p[0]; y += p[1]; }
    [x / pts.len() as f32, y / pts.len() as f32]
}
fn std_dev(pts: &[[f32; 2]], c: [f32; 2]) -> f32 {
    let mut v = 0.0;
    for p in pts { v += (p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2); }
    (v / pts.len() as f32).sqrt()
}
fn step_vec(x: f32, y: f32, wx: f32, wy: f32, v: f32) -> (f32, f32) {
    let (dx, dy) = (wx - x, wy - y);
    let d = dx.hypot(dy);
    if d < 1.0 { return (0.0, 0.0); }
    let m = d.min(v) / d;
    (dx * m, dy * m)
}

impl World {
    pub fn new(seed: u32) -> Self {
        World {
            sx: Vec::with_capacity(CAP_SOLDIERS),
            sy: Vec::with_capacity(CAP_SOLDIERS),
            tx: Vec::with_capacity(CAP_SOLDIERS),
            ty: Vec::with_capacity(CAP_SOLDIERS),
            sph: Vec::with_capacity(CAP_SOLDIERS),
            ph: Vec::with_capacity(CAP_SOLDIERS),
            units: Vec::new(),
            orders: [Vec::new(), Vec::new(), Vec::new()],
            intent_w: [0.4, 0.6, 1.0],
            g1_detached: Vec::new(),
            terrain: crate::terrain::Terrain::new(1024, 1024),
            pathing: crate::path::Pather::default(),
            use_flow: true,
            local_avoid: true,
            tac: Vec::new(),
            tac_clock: 0.0,
            attack_buf: Vec::new(),
            roe0: Vec::new(), roe1: Vec::new(), retired_u: Vec::new(), retired_g1: Vec::new(), roe_clock: 0.0, roe_stats: [0; 6],
            yielded: Vec::new(),
            forms: formations(),
            rng: Rng::new(seed),
            roam: true,
            cohesion: true,
            time_scale: 1.0,
            noise: 1.0,
            soldier_collision: true,
            collider: SoldierCollider::default(),
            targeting: true,
            target_interval: 6,
            auto_approach: false,
            soldier_approach: true,
            soldier_run: false,
            apx: Vec::with_capacity(CAP_SOLDIERS),
            apy: Vec::with_capacity(CAP_SOLDIERS),
            hp: Vec::with_capacity(CAP_SOLDIERS),
            hp_max: Vec::with_capacity(CAP_SOLDIERS),
            atk_power: Vec::with_capacity(CAP_SOLDIERS),
            atk_int: Vec::with_capacity(CAP_SOLDIERS),
            default_hp: 10.0,
            default_attack: 1.0,
            stat_damage: 0.0,
            death: true,
            enemy_commander_collision: false,
            unit_alive: Vec::new(),
            pack_dirty: Vec::new(),
            pack_cd: Vec::new(),
            stat_deaths: 0,
            atk_done: Vec::with_capacity(CAP_SOLDIERS),
            cmd_range: 60.0,
            cmd_leash: 60.0,
            color_by_faction: false,
            attack: true,
            attack_range: 2.0,
            atk_rng: Vec::new(), proj: Vec::new(), proj_speed: 240.0, stat_arrows: 0, deploy_archers: 0,
            attack_interval: 0.6,
            release_factor: 1.5,
            switch_margin: 0.25,
            atk_cd: Vec::with_capacity(CAP_SOLDIERS),
            shk_t: Vec::with_capacity(CAP_SOLDIERS),
            shk_x: Vec::with_capacity(CAP_SOLDIERS),
            shk_y: Vec::with_capacity(CAP_SOLDIERS),
            swg_t: Vec::with_capacity(CAP_SOLDIERS),
            swg_a: Vec::with_capacity(CAP_SOLDIERS),
            ox: Vec::with_capacity(CAP_SOLDIERS),
            oy: Vec::with_capacity(CAP_SOLDIERS),
            stat_attacks: 0,
            frame: 0,
            targets: Targets::default(),
            soldier_range: Vec::with_capacity(CAP_SOLDIERS),
            unit_range: Vec::new(),
            g1_range: Vec::new(),
            g2_range: Vec::new(),
            default_range: DEFAULT_RANGE,
            soldier_range_max: DEFAULT_RANGE[0],
            time: 0.0,
            table: (0..TABLE_N).map(|i| (i as f32 / TABLE_N as f32 * TAU).sin()).collect(),
            st2: Vec::new(),
            st1: Vec::new(),
        }
    }

    pub fn set_faction(&mut self, ui: usize, f: u8) { if let Some(u) = self.units.get_mut(ui) { u.faction = f; } }

    pub fn soldier_count(&self) -> usize { self.sx.len() }

    /// 전투에 참여 중인가 (사망 처리가 꺼져 있으면 체력 0 이어도 살아 있음)
    #[inline] pub fn alive(&self, i: usize) -> bool { !self.death || self.hp[i] > 0.0 }
    /// 생존 병사 수
    pub fn alive_count(&self) -> usize { self.unit_alive.iter().map(|v| *v as usize).sum() }

    pub fn reset(&mut self) {
        self.sx.clear(); self.sy.clear(); self.tx.clear(); self.ty.clear(); self.sph.clear(); self.ph.clear();
        self.unit_alive.clear(); self.pack_dirty.clear(); self.pack_cd.clear(); self.atk_done.clear();
        self.atk_rng.clear(); self.proj.clear();
        self.apx.clear(); self.apy.clear(); self.hp.clear(); self.hp_max.clear(); self.atk_power.clear(); self.atk_int.clear();
        self.atk_cd.clear(); self.shk_t.clear(); self.shk_x.clear(); self.shk_y.clear(); self.swg_t.clear(); self.swg_a.clear(); self.ox.clear(); self.oy.clear();
        self.soldier_range.clear(); self.unit_range.clear(); self.g1_range.clear(); self.g2_range.clear();
        self.targets = Targets::default();
        self.units.clear(); self.st1.clear(); self.st2.clear();
        self.tac.clear(); self.tac_clock = 0.0;
        self.roe0.clear(); self.roe1.clear(); self.retired_u.clear(); self.retired_g1.clear(); self.roe_clock = 0.0; self.roe_stats = [0; 6];
        for o in &mut self.orders { o.clear(); }
        self.g1_detached.clear();
    }

    pub fn make_unit(&mut self, cx: f32, cy: f32, form: usize) -> usize {
        let first = self.sx.len();
        let units_len = self.units.len();
        for i in 0..UNIT_SIZE {
            let s = self.forms[form].slots[i];
            self.sx.push(cx + s[0]); self.sy.push(cy + s[1]);
            self.tx.push(cx + s[0]); self.ty.push(cy + s[1]);
            let p = 0.85 + self.rng.f32() * 0.3;
            self.sph.push(p);
            let ph = self.rng.f32();
            self.ph.push(ph);
            self.soldier_range.push(self.default_range[0]);
            let cd = self.rng.f32() * self.attack_interval;
            self.apx.push(0.0); self.apy.push(0.0); self.atk_done.push(0); self.atk_rng.push(0.0);
            self.hp.push(self.default_hp); self.hp_max.push(self.default_hp); self.atk_power.push(self.default_attack); self.atk_int.push(self.attack_interval);
            self.atk_cd.push(cd); self.shk_t.push(f32::INFINITY); self.shk_x.push(0.0); self.shk_y.push(0.0); self.swg_t.push(f32::INFINITY); self.swg_a.push(0.0); self.ox.push(0.0); self.oy.push(0.0);
        }
        self.unit_range.push(self.default_range[1]);
        self.unit_alive.push(UNIT_SIZE as u32);
        self.pack_dirty.push(false); self.pack_cd.push(0.0);
        self.orders[0].push(Order::default());
        if units_len % G1 == 0 { self.orders[1].push(Order::default()); self.g1_detached.push(false); }
        if units_len % G2 == 0 { self.orders[2].push(Order::default()); }
        self.units.push(Unit {
            first, cx, cy, dx: cx, dy: cy, face: 0.0, form, faction: ((units_len / G2) % 2) as u8, attack_cmd: false, gx: cx, gy: cy, has_goal: false, detached: false,
            has_wo: false, sm: 1.0, stm: 1.0, snt: 0.0, wo: [0.0; 2], wt: 0.0, rt: 0.0, lx: cx, ly: cy,
        });
        self.units.len() - 1
    }

    /// 계층 구조에 맞춰 배치: 천부장 블록(5×2부대) → 만부장 블록(2×5 천부장 블록)
    pub fn spawn_pos(i: usize) -> (f32, f32) {
        let (g2, r) = (i / G2, i % G2);
        let (g1, k) = (r / G1, r % G1);
        let bx = (g2 % 7) as f32 * 1000.0;
        let by = (g2 / 7) as f32 * 1000.0;
        let gx = (g1 % 2) as f32 * 340.0;
        let gy = (g1 / 2) as f32 * 170.0;
        (200.0 + bx + gx + (k % 5) as f32 * 64.0, 200.0 + by + gy + (k / 5) as f32 * 64.0)
    }

    pub fn spawn(&mut self, count: usize) {
        for _ in 0..count {
            if self.sx.len() + UNIT_SIZE > CAP_SOLDIERS { break; }
            let (x, y) = Self::spawn_pos(self.units.len());
            self.make_unit(x, y, FORM_SQUARE);
        }
    }

    // ---------- 진형 / 명령 ----------

    /// 슬롯 월드 좌표를 계산하고, 병사와 슬롯을 같은 축으로 정렬해 짝지음(이동 시 교차 최소화)
    pub fn apply_formation(&mut self, ui: usize, form: usize, face: f32) {
        let form = form.min(FORM_COUNT - 1);
        let (first, dx, dy) = { let u = &mut self.units[ui]; u.form = form; u.face = face; (u.first, u.dx, u.dy) };
        let mut wx = [0f32; UNIT_SIZE];
        let mut wy = [0f32; UNIT_SIZE];
        let (rs, rc) = (face + FRAC_PI_2).sin_cos();
        for (i, s) in self.forms[form].slots.iter().enumerate() {
            wx[i] = dx + s[0] * rc - s[1] * rs;
            wy[i] = dy + s[0] * rs + s[1] * rc;
        }
        let (ay, ax) = face.sin_cos();
        let (bx, by) = (-ay, ax);
        let key = |x: f32, y: f32| (x * ax + y * ay) * 1000.0 + (x * bx + y * by);
        let mut sold: [usize; UNIT_SIZE] = std::array::from_fn(|i| first + i);
        sold.sort_by(|&a, &b| key(self.sx[a], self.sy[a]).partial_cmp(&key(self.sx[b], self.sy[b])).unwrap_or(Ordering::Equal));
        let mut slot: [usize; UNIT_SIZE] = std::array::from_fn(|i| i);
        slot.sort_by(|&a, &b| key(wx[a], wy[a]).partial_cmp(&key(wx[b], wy[b])).unwrap_or(Ordering::Equal));
        for i in 0..UNIT_SIZE {
            self.tx[sold[i]] = wx[slot[i]];
            self.ty[sold[i]] = wy[slot[i]];
        }
        if self.unit_alive[ui] < UNIT_SIZE as u32 { self.pack_unit(ui); }   // 죽은 병사가 있으면 남은 병사를 대형 앞쪽 슬롯에 다시 채움
    }

    /// 화면 좌표에서 선택 가능한 부대. 없으면 None
    pub fn pick_unit(&self, wx: f32, wy: f32, zoom: f32) -> Option<usize> {
        let mut best = None;
        let mut bd = f32::MAX;
        for (i, u) in self.units.iter().enumerate() {
            let d = (wx - u.cx).hypot(wy - u.cy);
            let r = self.forms[u.form].radius + 6.0 / zoom;
            if d < r && d < bd { bd = d; best = Some(i); }
        }
        best
    }

    // ---------- 그룹/지휘관 ----------

    pub fn shift_units(&mut self, a: usize, b: usize, ddx: f32, ddy: f32, hard: bool) {
        for ui in a..b {
            let u = &mut self.units[ui];
            u.cx += ddx; u.cy += ddy; u.dx += ddx; u.dy += ddy;
            let first = u.first;
            for i in first..first + UNIT_SIZE {
                self.tx[i] += ddx; self.ty[i] += ddy;
                if hard { self.sx[i] += ddx; self.sy[i] += ddy; }
            }
        }
    }

    /// level 0=백부장(부대), 1=천부장, 2=만부장 의 충돌용 그룹(중심, 반지름)
    pub fn build_groups(&self, li: usize) -> Vec<Group> {
        let l = &LEVELS[li];
        let n = self.units.len();
        let mut gs = Vec::with_capacity(n / l.size + 1);
        let mut a = 0;
        while a < n {
            let b = (a + l.size).min(n);
            if l.size == 1 {
                let u = &self.units[a];
                let dead = self.unit_alive[a] == 0;          // 전멸한 부대는 충돌·응집에서 제외 (r<0)
                gs.push(Group { a, b, x: u.cx, y: u.cy, r: if dead { -1.0 } else { l.fixed } });
                a = b;
                continue;
            }
            let mut children: Vec<[f32; 2]> = Vec::with_capacity(G1);
            if l.size == G1 {
                // 직접 명령으로 따로 떨어져 나간 부대(detached)는 그룹 중심·크기에서 뺀다 (전부 떨어져 나갔으면 모두 포함)
                for (k, u) in self.units[a..b].iter().enumerate() { if self.unit_alive[a + k] > 0 && !u.detached { children.push([u.cx, u.cy]); } }
                if children.is_empty() { for (k, u) in self.units[a..b].iter().enumerate() { if self.unit_alive[a + k] > 0 { children.push([u.cx, u.cy]); } } }
            } else {
                let mut t = a;
                while t < b {
                    let tb = (t + G1).min(b);
                    let mut pts: Vec<[f32; 2]> = (t..tb).filter(|&k| self.unit_alive[k] > 0 && !self.units[k].detached).map(|k| [self.units[k].cx, self.units[k].cy]).collect();
                    if pts.is_empty() { pts = (t..tb).filter(|&k| self.unit_alive[k] > 0).map(|k| [self.units[k].cx, self.units[k].cy]).collect(); }
                    if !pts.is_empty() { children.push(center(&pts)); }
                    t = tb;
                }
            }
            if children.is_empty() { gs.push(Group { a, b, x: 0.0, y: 0.0, r: -1.0 }); a = b; continue; }   // 전멸한 그룹
            let c = center(&children);
            gs.push(Group { a, b, x: c[0], y: c[1], r: (std_dev(&children, c) * l.std).max(20.0) });
            a = b;
        }
        gs
    }

    /// 표시용: 부대 외곽까지 포함한 경계 원 (size 단위 부대 묶음)
    pub fn bound_groups(&self, size: usize) -> Vec<Group> {
        let n = self.units.len();
        let mut gs = Vec::new();
        let mut a = 0;
        while a < n {
            let b = (a + size).min(n);
            let m = (b - a) as f32;
            let (mut mx, mut my) = (0.0, 0.0);
            for u in &self.units[a..b] { mx += u.cx; my += u.cy; }
            mx /= m; my /= m;
            let mut r: f32 = 0.0;
            for u in &self.units[a..b] { r = r.max((u.cx - mx).hypot(u.cy - my) + self.forms[u.form].radius); }
            gs.push(Group { a, b, x: mx, y: my, r });
            a = b;
        }
        gs
    }

    pub fn bounds(&self) -> [f32; 4] {
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for u in &self.units { b[0] = b[0].min(u.cx); b[1] = b[1].min(u.cy); b[2] = b[2].max(u.cx); b[3] = b[3].max(u.cy); }
        if self.units.is_empty() { [0.0, 0.0, 1.0, 1.0] } else { b }
    }

    // ---------- 응집력 / 충돌 ----------

    fn cohere(&mut self, f: f32) {
        let g1 = self.build_groups(1);
        let g2 = self.build_groups(2);
        for g in &g1 {
            for i in g.a..g.b {
                if g.r < 0.0 || self.unit_alive[i] == 0 { continue; }
                let u = &self.units[i];
                if u.detached { continue; }   // 직접 명령한 부대는 지휘관 쪽으로 끌어당기지 않음
                let (dx, dy) = (g.x - u.cx, g.y - u.cy);
                let d = dx.hypot(dy);
                if d > UNIT_LEASH {
                    let m = (d - UNIT_LEASH) * COH_K * f / d;
                    self.shift_units(i, i + 1, dx * m, dy * m, false);
                }
            }
        }
        for g in &g1 {
            let p = g2[g.a / G2];
            if g.r < 0.0 || p.r < 0.0 || self.g1_detached.get(g.a / G1).copied().unwrap_or(false) { continue; }
            let (dx, dy) = (p.x - g.x, p.y - g.y);
            let d = dx.hypot(dy);
            if d > G1_LEASH {
                let m = (d - G1_LEASH) * COH_K * f / d;
                for i in g.a..g.b { if !self.units[i].detached { self.shift_units(i, i + 1, dx * m, dy * m, false); } }   // 따로 움직이는 부대는 끌고 가지 않음
            }
        }
    }

    fn collide(&mut self, dt: f32) {
        let f = (dt * 60.0).min(1.0);
        if self.cohesion { self.cohere(f); }
        for li in 0..LEVELS.len() {
            let l = &LEVELS[li];
            for _ in 0..l.iter {
                let gs = self.build_groups(li);
                // 그룹의 진영 (소속 부대가 전부 같은 진영일 때만)
                let gf: Vec<Option<u8>> = gs.iter().map(|g| { let f = self.units[g.a].faction; if self.units[g.a..g.b].iter().all(|u| u.faction == f) { Some(f) } else { None } }).collect();
                // 같은 상위 그룹 안의 형제끼리만 비교 (블록 단위 → O(n·블록크기))
                let per_block = if l.parent == usize::MAX { gs.len().max(1) } else { l.parent / l.size };
                for (bi, block) in gs.chunks(per_block).enumerate() {
                    for i in 0..block.len() {
                        for j in i + 1..block.len() {
                            let (ga, gb) = (block[i], block[j]);
                            if ga.r < 0.0 || gb.r < 0.0 { continue; }   // 전멸한 부대/그룹은 충돌하지 않음
                            if !self.enemy_commander_collision {
                                if let (Some(fa), Some(fb)) = (gf[bi * per_block + i], gf[bi * per_block + j]) { if fa != fb { continue; } }   // 적 부대끼리는 밀어내지 않음
                            }
                            let (mut dx, mut dy) = (gb.x - ga.x, gb.y - ga.y);
                            let mut d = dx.hypot(dy);
                            let pen = ga.r + gb.r - d - l.allow * ga.r.min(gb.r);
                            if pen <= 0.0 { continue; }
                            if d < 1e-3 { dx = 1.0; dy = 0.0; d = 1.0; }
                            let (nx, ny) = (dx / d, dy / d);
                            let (wa, wb) = ((ga.b - ga.a) as f32, (gb.b - gb.a) as f32);
                            let push = pen * (l.k * f).min(1.0);
                            let (pa, pb) = (push * wb / (wa + wb), push * wa / (wa + wb)); // 큰 쪽이 덜 밀림
                            self.shift_units(ga.a, ga.b, -nx * pa, -ny * pa, l.hard);
                            self.shift_units(gb.a, gb.b, nx * pb, ny * pb, l.hard);
                        }
                    }
                }
            }
        }
    }

    // ---------- 자유 이동 ----------

    fn rand_ofs(&mut self, r: f32) -> [f32; 2] {
        let a = self.rng.range(0.0, TAU);
        let d = self.rng.f32().sqrt() * r;
        [a.cos() * d, a.sin() * d]
    }

    fn wander(&mut self, dt: f32) {
        for d in &mut self.g1_detached { *d = false; }   // 자유 이동에 들어가면 천부장 그룹도 다시 만부장 휘하로 합류
        let mut g2 = self.build_groups(2);
        for k in 0..g2.len() {
            if self.st2.len() <= k { self.st2.push(St2::default()); }
            let g = g2[k];
            if g.r < 0.0 { continue; }
            let mut s = self.st2[k];
            s.t -= dt;
            if s.t <= 0.0 || (s.wx - g.x).hypot(s.wy - g.y) < 60.0 {
                s.wx = self.rng.range(ARENA[0], ARENA[2]);
                s.wy = self.rng.range(ARENA[1], ARENA[3]);
                s.t = self.rng.range(40.0, 90.0);
            }
            let nz = self.noise;
            noise_step(&mut self.rng, nz, &mut s.m, &mut s.tm, &mut s.nt, dt);
            self.st2[k] = s;
            let (vx, vy) = step_vec(g.x, g.y, s.wx, s.wy, SPEED_G2 * s.m * dt);
            self.shift_units(g.a, g.b, vx, vy, false);
            g2[k].x += vx; g2[k].y += vy;
        }
        let mut g1 = self.build_groups(1);
        for k in 0..g1.len() {
            if self.st1.len() <= k { self.st1.push(St1::default()); }
            let g = g1[k];
            let p = g2[g.a / G2];
            if g.r < 0.0 || p.r < 0.0 { continue; }
            let mut s = self.st1[k];
            s.t -= dt;
            if s.t <= 0.0 {
                let o = self.rand_ofs(OFS_G1);
                s.ox = o[0]; s.oy = o[1];
                s.t = self.rng.range(8.0, 20.0);
            }
            let nz = self.noise;
            noise_step(&mut self.rng, nz, &mut s.m, &mut s.tm, &mut s.nt, dt);
            self.st1[k] = s;
            let (vx, vy) = step_vec(g.x, g.y, p.x + s.ox, p.y + s.oy, SPEED_G1 * s.m * dt);
            self.shift_units(g.a, g.b, vx, vy, false);
            g1[k].x += vx; g1[k].y += vy;
        }
        for g in &g1 {
            if g.r < 0.0 { continue; }
            for i in g.a..g.b {
                if self.unit_alive[i] == 0 { continue; }
                self.units[i].detached = false;   // 자유 이동에 들어가면 다시 지휘관 휘하로 합류
                if !self.units[i].has_wo {
                    let wo = self.rand_ofs(OFS_UNIT);
                    let (wt, rt) = (self.rng.range(4.0, 10.0), self.rng.range(3.0, 8.0));
                    let u = &mut self.units[i];
                    u.has_wo = true; u.wo = wo; u.wt = wt; u.rt = rt; u.lx = u.cx; u.ly = u.cy;
                }
                self.units[i].wt -= dt;
                if self.units[i].wt <= 0.0 {
                    let wo = self.rand_ofs(OFS_UNIT);
                    let wt = self.rng.range(4.0, 10.0);
                    let u = &mut self.units[i];
                    u.wo = wo; u.wt = wt;
                }
                let nz = self.noise;
                let (cx, cy, wo, mut m, mut tm, mut nt) = { let u = &self.units[i]; (u.cx, u.cy, u.wo, u.sm, u.stm, u.snt) };
                noise_step(&mut self.rng, nz, &mut m, &mut tm, &mut nt, dt);
                { let u = &mut self.units[i]; u.sm = m; u.stm = tm; u.snt = nt; }
                let (vx, vy) = step_vec(cx, cy, g.x + wo[0], g.y + wo[1], SPEED_UNIT * m * dt);
                self.shift_units(i, i + 1, vx, vy, false);
                self.units[i].rt -= dt;
                if self.units[i].rt <= 0.0 {
                    // 이동 방향으로 정렬, 가끔 진형 변경
                    self.units[i].rt = self.rng.range(5.0, 12.0);
                    let u = &self.units[i];
                    let moved = (u.cx - u.lx).hypot(u.cy - u.ly);
                    let face = if moved > 15.0 { (u.cy - u.ly).atan2(u.cx - u.lx) } else { u.face };
                    let cur = u.form;
                    let form = if self.rng.f32() < 0.3 { self.rng.below(FORM_COUNT) } else { cur };
                    let u = &mut self.units[i];
                    u.lx = u.cx; u.ly = u.cy;
                    self.apply_formation(i, form, face);
                }
            }
        }
    }

    // ---------- 한 프레임 ----------

    /// 병사 이동: 각 병사가 자기 슬롯(tx,ty)을 쫓아간다. 병사끼리 완전히 독립이라 GPU 병렬화에 적합한 루프.
    pub fn follow_soldiers(&mut self, dt: f32) {
        self.time += dt;
        let step = 60.0 * dt;
        let n = self.sx.len();
        let (time, amp) = (self.time, SOLDIER_NOISE * self.noise);
        let table = &self.table[..];
        let (sx, sy, tx, ty, sph, ph) = (&mut self.sx[..n], &mut self.sy[..n], &self.tx[..n], &self.ty[..n], &self.sph[..n], &self.ph[..n]);
        let (apx, apy) = (&self.apx[..n], &self.apy[..n]);   // 접근 오프셋: 슬롯 + 오프셋을 쫓는다 (오프셋 0 이면 슬롯)
        let (hp, dead_on) = (&self.hp[..n], self.death);
        for i in 0..n {
            if dead_on && hp[i] <= 0.0 { continue; }   // 죽은 병사는 움직이지 않음
            let (ddx, ddy) = (tx[i] + apx[i] - sx[i], ty[i] + apy[i] - sy[i]);
            let d2 = ddx * ddx + ddy * ddy;
            if d2 < 0.0004 { continue; }
            let d = d2.sqrt();
            // 병사마다 고유한 주기(0.25~1.75회/초)와 위상으로 추종 속도가 출렁임 → 이동 중 대형이 느슨하게 흐트러짐
            let w = 0.25 + 5.0 * (sph[i] - 0.85);
            let m = 1.0 + amp * table[(((time * w + ph[i]) * TABLE_N as f32) as usize) & (TABLE_N - 1)];
            let v = d.min(step * sph[i] * 0.6 * m + d * (2.4 * dt * m).min(1.0));
            sx[i] += ddx / d * v;
            sy[i] += ddy / d * v;
        }
    }

    pub fn sim_time(&self) -> f32 { self.time }
    pub fn noise_table(&self) -> &[f32] { &self.table }

    pub fn update(&mut self, dt: f32) {
        let dt = dt * self.time_scale;
        if self.roam { self.wander(dt); } else {
            self.update_tactics(dt);
            self.update_roe(dt);
            self.update_commands(dt);
            if self.auto_approach { self.approach(dt); }
        }
        let k = (dt * 3.0).min(1.0);
        for u in &mut self.units {
            u.cx += (u.dx - u.cx) * k;
            u.cy += (u.dy - u.cy) * k;
        }
        self.collide(dt);
        self.terrain_units();
        self.follow_soldiers(dt);
        if self.soldier_approach { self.approach_soldiers(dt); }
        // 적군 병사끼리 충돌 (병사가 슬롯을 쫓아 움직인 뒤 겹친 적군 쌍을 밀어냄)
        if self.soldier_collision {
            let mut c = std::mem::take(&mut self.collider);
            c.run(self, true);
            self.collider = c;
        }
        self.terrain_soldiers();
        // 자동공격 타겟 설정 (충돌 단계에서 계산한 외곽 원을 재사용)
        self.frame += 1;
        if self.targeting && self.frame % self.target_interval.max(1) as u64 == 0 { self.update_targets_with(self.soldier_collision); }
        if self.attack { self.update_attacks(dt); }
        self.update_projectiles(dt);
        self.update_shake(dt);
        self.update_swing(dt);
        self.update_packing(dt);
    }

    // ---------- 렌더러용 요약 (LOD) ----------

    pub fn color_index(unit: usize) -> f32 { ((unit / G1) % 6) as f32 }

    /// 부대의 표시 색 번호 (진영별 색 구분이 켜져 있으면 진영 0 = 주황(0), 진영 1 = 파랑(3), 그 외 = 보라(4))
    pub fn display_color(&self, unit: usize) -> usize {
        if self.color_by_faction { match self.units[unit].faction { 0 => 0, 1 => 3, _ => 4 } } else { (unit / G1) % 6 }
    }

    /// level 1: 부대(백부장) 단위 덩어리, level 2: 천부장 그룹 단위 덩어리.
    /// 각 덩어리 = [x, y, 반지름, 포함 부대 수, 색 인덱스, 선택 포함 여부]
    pub fn blobs(&self, level: u8, selected: i32) -> Vec<f32> {
        let mut out = Vec::new();
        let mut push = |g: &Group, r: f32| {
            let sel = selected >= g.a as i32 && selected < g.b as i32;
            out.extend_from_slice(&[g.x, g.y, r, (g.b - g.a) as f32, if self.color_by_faction { self.display_color(g.a) as f32 } else { Self::color_index(g.a) }, sel as u8 as f32]);
        };
        match level {
            1 => for (i, u) in self.units.iter().enumerate() {
                push(&Group { a: i, b: i + 1, x: u.cx, y: u.cy, r: 0.0 }, self.forms[u.form].radius);
            },
            _ => for g in self.bound_groups(G1) { push(&g, g.r); },
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(units: usize) -> World { let mut w = World::new(1); w.spawn(units); w }

    #[test]
    fn every_soldier_is_stored_individually() {
        let w = world(3000);
        assert_eq!(w.soldier_count(), 300_000);
        assert_eq!(w.tx.len(), 300_000);
        assert!(w.sx.iter().chain(&w.sy).all(|v| v.is_finite()));
    }

    #[test]
    fn formations_have_100_slots() {
        for f in formations() { assert_eq!(f.slots.len(), UNIT_SIZE); }
    }

    #[test]
    fn formation_change_moves_soldiers_to_new_slots() {
        let mut w = world(1);
        w.roam = false;
        w.apply_formation(0, 0, 0.0); // 횡대
        for _ in 0..600 { w.update(1.0 / 60.0); }
        let xs: Vec<f32> = w.sx[..100].to_vec();
        let (mn, mx) = (xs.iter().cloned().fold(f32::MAX, f32::min), xs.iter().cloned().fold(f32::MIN, f32::max));
        let ys: Vec<f32> = w.sy[..100].to_vec();
        let (ymn, ymx) = (ys.iter().cloned().fold(f32::MAX, f32::min), ys.iter().cloned().fold(f32::MIN, f32::max));
        // 횡대(face=0 → 진행방향이 +x, 대열은 y로 펼쳐짐): 폭 약 108, 깊이 약 4
        assert!((ymx - ymn) > 100.0 && (mx - mn) < 10.0, "x:{} y:{}", mx - mn, ymx - ymn);
    }

    fn max_overlap(w: &World, li: usize) -> f32 {
        let l = &LEVELS[li];
        let gs = w.build_groups(li);
        let per = if l.parent == usize::MAX { gs.len() } else { l.parent / l.size };
        let mut m: f32 = 0.0;
        for blk in gs.chunks(per) {
            for i in 0..blk.len() { for j in i + 1..blk.len() {
                let (a, b) = (blk[i], blk[j]);
                m = m.max((a.r + b.r - (a.x - b.x).hypot(a.y - b.y)) / a.r.min(b.r));
            } }
        }
        m
    }

    #[test]
    fn hierarchical_collision_strengths() {
        let mut w = world(200);
        w.roam = false;
        for i in 0..200 { w.set_faction(i, 0); }   // 계층 충돌은 아군끼리의 규칙 (적끼리는 enemy_commander_collision 이 꺼져 있으면 밀어내지 않음)
        // 천부장 그룹 하나를 다른 만부장 그룹 한가운데로, 같은 만부장 안의 천부장 그룹끼리도 겹치게 보냄
        let (tx, ty) = (w.units[150].cx, w.units[150].cy);
        for i in 0..10 { w.order_move(i, tx, ty); }
        let (ax, ay) = (w.units[0].dx + 20.0, w.units[0].dy + 20.0);
        for i in 10..20 { w.order_move(i, ax, ay); }
        for _ in 0..1800 { w.update(1.0 / 30.0); }   // 행군(100px/s)으로 도착해 충돌이 정리될 때까지 60초
        let (rough, soft, hard) = (max_overlap(&w, 0), max_overlap(&w, 1), max_overlap(&w, 2));
        assert!(hard < 0.02, "만부장은 겹치면 안 됨: {hard}");
        assert!(soft < 0.3, "천부장은 약간만: {soft}");
        assert!(rough < 0.6, "백부장은 허용 범위: {rough}");
    }

    #[test]
    fn roaming_moves_commanders_at_hierarchical_speeds() {
        let mut w = world(100);
        let a2 = w.build_groups(2)[0];
        let a1 = w.build_groups(1)[0];
        for _ in 0..600 { w.update(1.0 / 60.0); } // 10초
        let b2 = w.build_groups(2)[0];
        let b1 = w.build_groups(1)[0];
        let d2 = (a2.x - b2.x).hypot(a2.y - b2.y);
        let d1 = (a1.x - b1.x).hypot(a1.y - b1.y);
        // 만부장 중심은 천부장 중심들의 평균이므로, 자체 이동(25px/s)에 하위 오프셋 변동(최대 OFS_G1)이 더해질 수 있음
        assert!(d2 > 100.0 && d2 <= SPEED_G2 * 10.0 + OFS_G1 + 1.0, "만부장 10초 이동 {d2}");
        assert!(d1 > 0.0 && d1 <= (SPEED_G2 + SPEED_G1) * 10.0 + OFS_UNIT + 1.0, "천부장 이동 {d1}");
    }

    /// 부대가 일정 속도(80px/s)로 이동하는 동안 병사들이 슬롯에서 떨어진 거리의 퍼짐(표준편차).
    /// 자유 이동과 같이 목표(슬롯)가 조금씩 이동하는 상황을 재현한다.
    fn lag_spread(noise: f32) -> f32 {
        let mut w = world(1);
        w.roam = false; w.noise = noise;
        for _ in 0..240 {
            w.shift_units(0, 1, 80.0 / 60.0, 0.0, false);
            w.update(1.0 / 60.0);
        }
        let lag: Vec<f32> = (0..100).map(|i| (w.tx[i] - w.sx[i]).hypot(w.ty[i] - w.sy[i])).collect();
        let m = lag.iter().sum::<f32>() / 100.0;
        (lag.iter().map(|l| (l - m).powi(2)).sum::<f32>() / 100.0).sqrt()
    }

    #[test]
    fn noise_loosens_formation_while_moving_and_it_settles_at_rest() {
        let (off, on) = (lag_spread(0.0), lag_spread(1.0));
        assert!(on > off * 1.3 && on > 1.0, "노이즈로 대형이 흐트러져야 함: off {off} on {on}");
        // 멈추면 모두 슬롯에 정착
        let mut w = world(1);
        w.roam = false;
        let (x, y) = (w.units[0].dx + 300.0, w.units[0].dy);
        w.order_move(0, x, y);
        for _ in 0..1800 { w.update(1.0 / 60.0); }
        let worst = (0..100).map(|i| (w.tx[i] - w.sx[i]).hypot(w.ty[i] - w.sy[i])).fold(0.0, f32::max);
        assert!(worst < 0.5, "정지 후 슬롯 정착 실패: {worst}");
    }

    #[test]
    fn long_march_keeps_the_unit_compact_and_arrives() {
        let mut w = world(1);
        w.roam = false;
        let (x, y) = (w.units[0].dx + 3000.0, w.units[0].dy);   // 100px/s → 30초 거리
        w.order_move(0, x, y);
        let spread = |w: &World| {
            let (mut mx, mut my) = (0.0, 0.0);
            for i in 0..100 { mx += w.sx[i]; my += w.sy[i]; }
            let (mx, my) = (mx / 100.0, my / 100.0);
            (0..100).map(|i| (w.sx[i] - mx).hypot(w.sy[i] - my)).fold(0.0, f32::max)
        };
        let radius = w.forms[w.units[0].form].radius;
        let mut worst: f32 = 0.0;
        for _ in 0..(60 * 20) { w.update(1.0 / 60.0); worst = worst.max(spread(&w)); }
        // 먼 곳으로 행군하는 동안에도 부대가 대형 반지름의 3배 안에 머문다 (병사가 슬롯을 따라가며 생기는 자연스러운 뒤처짐만 허용.
        // 이전 방식은 병사 목표를 목적지로 한 번에 옮겨 수백 단위로 늘어났다)
        assert!(worst < radius * 3.0, "행군 중 최대 퍼짐 {worst} (대형 반지름 {radius})");
        assert!(w.units[0].has_goal, "20초 시점(2000px)에는 3000px 목적지에 아직 도착 전이어야 함 — 행군 속도 100px/s");
        for _ in 0..(60 * 20) { w.update(1.0 / 60.0); }
        assert!(!w.units[0].has_goal && (w.units[0].dx - x).abs() < 1.0, "도착 실패: {}", w.units[0].dx);
        let off = (0..100).map(|i| (w.tx[i] - w.sx[i]).hypot(w.ty[i] - w.sy[i])).fold(0.0, f32::max);
        assert!(off < 0.5, "도착 후 슬롯 정착 {off}");
    }

    #[test]
    fn ordered_unit_marches_beyond_the_leash_and_stays_there() {
        let mut w = world(20);   // 천부장 그룹 2개
        w.roam = false;
        let (x, y) = (w.units[3].dx + 100.0, w.units[3].dy + 380.0);   // 응집 한계(160)를 훌쩍 넘는 거리
        w.order_move(3, x, y);
        for _ in 0..(60 * 10) { w.update(1.0 / 60.0); }
        let u = &w.units[3];
        assert!((u.dx - x).hypot(u.dy - y) < 2.0 && !u.has_goal, "도착 실패: ({}, {}) goal=({x}, {y})", u.dx, u.dy);
        for _ in 0..(60 * 10) { w.update(1.0 / 60.0); }   // 도착 후에도 응집력이 되돌려 끌고 가면 안 됨
        let u = &w.units[3];
        assert!((u.dx - x).hypot(u.dy - y) < 2.0, "응집력에 끌려감: ({}, {})", u.dx, u.dy);
        w.roam = true;                                    // 자유 이동에 들어가면 다시 합류
        for _ in 0..60 { w.update(1.0 / 60.0); }
        assert!(!w.units[3].detached);
    }

    #[test]
    fn commander_collision_applies_to_allies_only_unless_the_flag_is_on() {
        // 같은 천부장 그룹의 두 부대를 거의 같은 자리에 둔다: 아군이면 백부장 충돌이 밀어내 최소 간격(≈39)을 지키고,
        // 적이면(기본) 밀어내지 않아 파고들 수 있다. enemy_commander_collision 을 켜면 적도 밀어낸다.
        let dist_after = |f1: u8, enemy_flag: bool| {
            let mut w = world(2);
            w.roam = false; w.soldier_collision = false; w.attack = false; w.soldier_approach = false;
            w.set_faction(0, 0); w.set_faction(1, f1);
            w.enemy_commander_collision = enemy_flag;
            w.shift_units(1, 2, -50.0, 0.0, true);          // 중심 간격 64 → 14
            for _ in 0..300 { w.update(1.0 / 60.0); }
            (w.units[0].cx - w.units[1].cx).hypot(w.units[0].cy - w.units[1].cy)
        };
        let (ally, enemy, enemy_flag) = (dist_after(0, false), dist_after(1, false), dist_after(1, true));
        assert!(ally > 30.0, "아군은 서로 밀어냄 ({ally})");
        assert!(enemy < 20.0, "적 부대끼리는 지휘관 단위로 밀어내지 않음 ({enemy})");
        assert!(enemy_flag > 30.0, "플래그를 켜면 적도 밀어냄 ({enemy_flag})");
    }

    #[test]
    fn deterministic_for_same_seed() {
        let run = || { let mut w = world(50); for _ in 0..300 { w.update(1.0 / 60.0); } w.sx.clone() };
        assert_eq!(run(), run());
    }
}
