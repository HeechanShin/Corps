/* tslint:disable */
/* eslint-disable */
export class Core {
  free(): void;
  /**
   * [평균 체력, 최소 체력, 체력 0 병사 수]
   */
  hp_summary(): Float32Array;
  order_move(ui: number, x: number, y: number): void;
  set_attack(v: boolean): void;
  /**
   * 흐름장 길찾기 on/off (기본 켜짐). 끄면 이동 명령은 직선으로 가다 장애물에 막힘
   * 부대 사이 국소 회피 on/off (기본 켜짐)
   * 두 군단(0=왼쪽·진영0, 1=오른쪽·진영1)을 마주 보게 배치 (각 1만 명)
   */
  setup_duel(separation: number): void;
  unit_alive(ui: number): number;
  unit_count(): number;
  alive_count(): number;
  /**
   * 공격 명령: 목적지로 이동하다 적을 만나면 교전(병사 전원 동원), 적이 없어지면 다시 이동
   */
  attack_move(ui: number, x: number, y: number): void;
  clear_order(level: number, idx: number): void;
  corps_alive(corps: number): number;
  follow_step(dt: number): void;
  local_avoid(): boolean;
  /**
   * 명령 중인 단위: [level, 중심x, 중심y, 목적지x, 목적지y, 공격(1/0)] 반복
   */
  order_lines(): Float32Array;
  set_faction(ui: number, f: number): void;
  /**
   * 부대 a..b 를 즉시 (dx, dy) 만큼 옮긴다 (병사 위치 포함). 시나리오 배치용
   */
  shift_units(a: number, b: number, dx: number, dy: number): void;
  soldier_run(): boolean;
  arrows_fired(): number;
  corps_active(corps: number): number;
  /**
   * 지금까지 입힌 피해 합계
   */
  damage_total(): number;
  deaths_total(): number;
  /**
   * 충돌 범위 디버그 (li 0..3): 3개씩 [x,y,r]
   */
  debug_groups(li: number): Float32Array;
  /**
   * 그룹 외곽 원 [x, y, r] (level 1=천부장 그룹, 2=군단). 없으면 빈 배열
   */
  group_circle(level: number, idx: number): Float32Array;
  set_cohesion(v: boolean): void;
  set_use_flow(v: boolean): void;
  /**
   * 디버그 선: level 1~3 의 [x0,y0,x1,y1,...] (자기 원 중심 → 타겟 원 중심)
   */
  target_lines(level: number): Float32Array;
  terrain_demo(seed: number): void;
  /**
   * 지금까지 일어난 공격 횟수
   */
  attacks_total(): number;
  auto_approach(): boolean;
  /**
   * 후퇴 중이라 싸우지 않는 병사 수 / 전투 가능한 병사 수
   */
  corps_retired(corps: number): number;
  set_cmd_leash(v: number): void;
  /**
   * 공격 명령 중인 부대의 병사가 타겟을 찾는 범위 / 슬롯에서 벗어날 수 있는 최대 거리
   */
  set_cmd_range(v: number): void;
  set_targeting(v: boolean): void;
  soldier_count(): number;
  /**
   * [현재 체력, 최대 체력, 공격력, 공격 간격]
   */
  soldier_stats(i: number): Float32Array;
  /**
   * 타겟이 있는 개체 수 [병사, 백부장, 천부장, 만부장]
   */
  target_counts(): Uint32Array;
  terrain_clear(): void;
  terrain_image(level: number): Uint8Array;
  /**
   * 지금까지 계산한 흐름장 수
   */
  flows_computed(): number;
  /**
   * 교전 수칙 세트를 군단 전체에 건다: 0 없음 1 부대 교대 2 후퇴(부대 25%·그룹 40%) 3 그룹 지원 4 접촉 시 방진 5 전부
   */
  set_roe_preset(corps: number, id: number): void;
  set_time_scale(v: number): void;
  /**
   * 부대(100명) 전체 업그레이드
   */
  set_unit_stats(unit: number, hp: number, attack: number, interval: number): void;
  terrain_active(): boolean;
  apply_formation(ui: number, form: number): void;
  formation_count(): number;
  formation_slots(k: number): Float32Array;
  noise_table_ptr(): number;
  /**
   * 위계별 동시 명령: level 0=부대 1=천부장 그룹 2=만부장 그룹(군단). 단위마다 따로, 서로 다른 위치로 동시에 걸 수 있다.
   * 부대의 이동은 자기·천부장·만부장 명령 방향의 가중 평균 (가중치는 set_intent_weights)
   */
  order_move_node(level: number, idx: number, x: number, y: number): void;
  /**
   * 화살 i 의 [바닥 x, 바닥 y, 높이] (없으면 빈 배열)
   */
  projectile_pose(i: number): Float32Array;
  set_local_avoid(v: boolean): void;
  /**
   * 접근 시 걷는 대신 달려감 (기본 꺼짐)
   */
  set_soldier_run(v: boolean): void;
  /**
   * 칠한 뒤 한 번 호출 (위계별 통행 마스크 다시 만듦)
   */
  terrain_rebuild(): void;
  terrain_version(): number;
  unit_attack_cmd(ui: number): boolean;
  attack_move_node(level: number, idx: number, x: number, y: number): void;
  clear_all_orders(): void;
  color_by_faction(): boolean;
  formation_radius(k: number): number;
  order_move_group(a: number, b: number, x: number, y: number): void;
  projectile_count(): number;
  set_attack_range(v: number): void;
  set_unit_archers(ui: number): void;
  soldier_approach(): boolean;
  attack_move_group(a: number, b: number, x: number, y: number): void;
  set_auto_approach(v: boolean): void;
  set_default_range(level: number, r: number): void;
  /**
   * 전 병사 + 앞으로 생길 병사의 능력치를 통일 (체력은 가득 채움)
   */
  set_default_stats(hp: number, attack: number, interval: number): void;
  /**
   * 수칙: 천부장 그룹 생존 비율이 이 값 아래면 후퇴 (0 = 없음)
   */
  set_retreat_ratio(corps: number, r: number): void;
  set_soldier_stats(i: number, hp: number, attack: number, interval: number): void;
  set_switch_margin(v: number): void;
  soldier_collision(): boolean;
  /**
   * 병사 속도 노이즈 진폭 (SOLDIER_NOISE × noise)
   */
  soldier_noise_amp(): number;
  /**
   * 대결 배치 때 천부장 그룹마다 맨 뒤 n개 부대를 궁병으로 (0 = 없음)
   */
  set_deploy_archers(n: number): void;
  /**
   * 명령 가중치 [백부장, 천부장, 만부장]
   */
  set_intent_weights(w0: number, w1: number, w2: number): void;
  /**
   * 타겟 해제 범위 배수 (≤0 이면 유지 안 함), 갈아타기 여유 (범위 대비 비율)
   */
  set_target_release(v: number): void;
  /**
   * 렌더용 이미지 [너비, 높이, 칸 크기] / RGBA. level 0 = 전부(8px), 2 = 중간 이상(32px), 3 = 큰 것만(64px)
   */
  terrain_image_info(level: number): Float32Array;
  terrain_paint_rect(x0: number, y0: number, x1: number, y1: number, kind: number): void;
  /**
   * 부대에서 지금까지 한 번이라도 공격에 성공한 병사 수
   */
  attack_participants(ui: number): number;
  /**
   * 전 병사의 공격속도(공격 간격, 초)
   */
  set_attack_interval(v: number): void;
  /**
   * 진영별 색 구분 (표시 전용)
   */
  set_color_by_faction(v: boolean): void;
  /**
   * 타겟이 있는 개체가 타겟 쪽으로 자동 접근 (공격은 아직 없음)
   * 타겟이 있는 병사가 타겟 병사 쪽으로 걸어감 (슬롯에서 일정 거리까지). 기본 꺼짐
   */
  set_soldier_approach(v: boolean): void;
  /**
   * 장애물 전장에서의 대결 배치: 가운데 능선(틈 둘)과 진흙·늪·바위가 있는 지형. 전장 중심은 (4000, 4000)
   */
  setup_duel_obstacles(separation: number): void;
  terrain_paint_circle(x: number, y: number, r: number, kind: number): void;
  /**
   * 적군 병사끼리 충돌 on/off, 진영 지정, 직전 프레임의 겹친 적군 병사 쌍 수
   */
  set_soldier_collision(v: boolean): void;
  set_apply_formation_all(form: number): void;
  /**
   * 지휘관(부대·천부장·만부장) 단위 충돌을 적 부대끼리도 적용 (기본 꺼짐: 적끼리는 파고들어 교전)
   */
  set_enemy_commander_collision(v: boolean): void;
  constructor(seed: number);
  roam(): boolean;
  /**
   * LOD 덩어리 (level 1=부대, 2=천부장 그룹): 6개씩 [x,y,r,부대수,색,선택]
   */
  blobs(level: number, selected: number): Float32Array;
  death(): boolean;
  noise(): number;
  reset(): void;
  spawn(count: number): void;
  attack(): boolean;
  /**
   * [x0, y0, x1, y1]
   */
  bounds(): Float32Array;
  ph_ptr(): number;
  sx_ptr(): number;
  sy_ptr(): number;
  tx_ptr(): number;
  ty_ptr(): number;
  update(dt: number): void;
  /**
   * 부대 색 팔레트 (RGB 6색 = 18바이트)
   */
  palette(): Uint8Array;
  plan_id(corps: number): number;
  sph_ptr(): number;
  cohesion(): boolean;
  contacts(): bigint;
  /**
   * 외곽 원 사이 간격 (level 0=부대 1=천부장 2=만부장). 직전 프레임의 원 기준
   */
  hull_gap(level: number, a: number, b: number): number;
  range_of(level: number, idx: number): number;
  /**
   * 작전 id: 0 없음 1 돌진 2 방어 후 반격 3 측면 기동 4 양익 포위 5 유인 후 역습
   */
  set_plan(corps: number, id: number): void;
  set_roam(v: boolean): void;
  sim_time(): number;
  use_flow(): boolean;
  pick_unit(wx: number, wy: number, zoom: number): number;
  static plan_name(id: number): string;
  /**
   * 수칙 발동 횟수 [부대 후퇴, 그룹 후퇴, 교대, 지원, 부대 복귀, 그룹 복귀]
   */
  roe_stats(): Uint32Array;
  /**
   * 사망 처리 on/off (체력 0 이면 전투에서 빠지고 사라짐). 기본 켜짐
   */
  set_death(v: boolean): void;
  set_noise(v: number): void;
  set_range(level: number, idx: number, r: number): void;
  /**
   * 타겟 번호, 없으면 -1
   */
  target_of(level: number, idx: number): number;
  /**
   * [cx, cy, 목적지x, 목적지y, form, face]
   */
  unit_info(ui: number): Float32Array;
  unit_size(): number;
}
/**
 * 소프트웨어 래스터라이저 (배경·격자·병사). 결과 버퍼는 out_ptr()로 wasm 메모리에서 직접 읽는다.
 */
export class Raster {
  free(): void;
  constructor();
  /**
   * scale = 줌 × devicePixelRatio (월드 1단위당 기기 픽셀)
   */
  render(core: Core, cam_x: number, cam_y: number, scale: number, selected: number, soldiers: boolean): void;
  resize(w: number, h: number): void;
  out_ptr(): number;
}

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
  readonly memory: WebAssembly.Memory;
  readonly __wbg_core_free: (a: number, b: number) => void;
  readonly __wbg_raster_free: (a: number, b: number) => void;
  readonly core_alive_count: (a: number) => number;
  readonly core_apply_formation: (a: number, b: number, c: number) => void;
  readonly core_arrows_fired: (a: number) => number;
  readonly core_attack: (a: number) => number;
  readonly core_attack_move: (a: number, b: number, c: number, d: number) => void;
  readonly core_attack_move_group: (a: number, b: number, c: number, d: number, e: number) => void;
  readonly core_attack_move_node: (a: number, b: number, c: number, d: number, e: number) => void;
  readonly core_attack_participants: (a: number, b: number) => number;
  readonly core_attacks_total: (a: number) => number;
  readonly core_auto_approach: (a: number) => number;
  readonly core_blobs: (a: number, b: number, c: number) => [number, number];
  readonly core_bounds: (a: number) => [number, number];
  readonly core_clear_all_orders: (a: number) => void;
  readonly core_clear_order: (a: number, b: number, c: number) => void;
  readonly core_cohesion: (a: number) => number;
  readonly core_color_by_faction: (a: number) => number;
  readonly core_contacts: (a: number) => bigint;
  readonly core_corps_active: (a: number, b: number) => number;
  readonly core_corps_alive: (a: number, b: number) => number;
  readonly core_corps_retired: (a: number, b: number) => number;
  readonly core_damage_total: (a: number) => number;
  readonly core_death: (a: number) => number;
  readonly core_deaths_total: (a: number) => number;
  readonly core_debug_groups: (a: number, b: number) => [number, number];
  readonly core_flows_computed: (a: number) => number;
  readonly core_follow_step: (a: number, b: number) => void;
  readonly core_formation_count: (a: number) => number;
  readonly core_formation_radius: (a: number, b: number) => number;
  readonly core_formation_slots: (a: number, b: number) => [number, number];
  readonly core_group_circle: (a: number, b: number, c: number) => [number, number];
  readonly core_hp_summary: (a: number) => [number, number];
  readonly core_hull_gap: (a: number, b: number, c: number, d: number) => number;
  readonly core_local_avoid: (a: number) => number;
  readonly core_new: (a: number) => number;
  readonly core_noise: (a: number) => number;
  readonly core_noise_table_ptr: (a: number) => number;
  readonly core_order_lines: (a: number) => [number, number];
  readonly core_order_move: (a: number, b: number, c: number, d: number) => void;
  readonly core_order_move_group: (a: number, b: number, c: number, d: number, e: number) => void;
  readonly core_order_move_node: (a: number, b: number, c: number, d: number, e: number) => void;
  readonly core_palette: (a: number) => [number, number];
  readonly core_ph_ptr: (a: number) => number;
  readonly core_pick_unit: (a: number, b: number, c: number, d: number) => number;
  readonly core_plan_id: (a: number, b: number) => number;
  readonly core_plan_name: (a: number) => [number, number];
  readonly core_projectile_count: (a: number) => number;
  readonly core_projectile_pose: (a: number, b: number) => [number, number];
  readonly core_range_of: (a: number, b: number, c: number) => number;
  readonly core_reset: (a: number) => void;
  readonly core_roam: (a: number) => number;
  readonly core_roe_stats: (a: number) => [number, number];
  readonly core_set_apply_formation_all: (a: number, b: number) => void;
  readonly core_set_attack: (a: number, b: number) => void;
  readonly core_set_attack_interval: (a: number, b: number) => void;
  readonly core_set_attack_range: (a: number, b: number) => void;
  readonly core_set_auto_approach: (a: number, b: number) => void;
  readonly core_set_cmd_leash: (a: number, b: number) => void;
  readonly core_set_cmd_range: (a: number, b: number) => void;
  readonly core_set_cohesion: (a: number, b: number) => void;
  readonly core_set_color_by_faction: (a: number, b: number) => void;
  readonly core_set_death: (a: number, b: number) => void;
  readonly core_set_default_range: (a: number, b: number, c: number) => void;
  readonly core_set_default_stats: (a: number, b: number, c: number, d: number) => void;
  readonly core_set_deploy_archers: (a: number, b: number) => void;
  readonly core_set_enemy_commander_collision: (a: number, b: number) => void;
  readonly core_set_faction: (a: number, b: number, c: number) => void;
  readonly core_set_intent_weights: (a: number, b: number, c: number, d: number) => void;
  readonly core_set_local_avoid: (a: number, b: number) => void;
  readonly core_set_noise: (a: number, b: number) => void;
  readonly core_set_plan: (a: number, b: number, c: number) => void;
  readonly core_set_range: (a: number, b: number, c: number, d: number) => void;
  readonly core_set_retreat_ratio: (a: number, b: number, c: number) => void;
  readonly core_set_roam: (a: number, b: number) => void;
  readonly core_set_roe_preset: (a: number, b: number, c: number) => void;
  readonly core_set_soldier_approach: (a: number, b: number) => void;
  readonly core_set_soldier_collision: (a: number, b: number) => void;
  readonly core_set_soldier_run: (a: number, b: number) => void;
  readonly core_set_soldier_stats: (a: number, b: number, c: number, d: number, e: number) => void;
  readonly core_set_switch_margin: (a: number, b: number) => void;
  readonly core_set_target_release: (a: number, b: number) => void;
  readonly core_set_targeting: (a: number, b: number) => void;
  readonly core_set_time_scale: (a: number, b: number) => void;
  readonly core_set_unit_archers: (a: number, b: number) => void;
  readonly core_set_unit_stats: (a: number, b: number, c: number, d: number, e: number) => void;
  readonly core_set_use_flow: (a: number, b: number) => void;
  readonly core_setup_duel: (a: number, b: number) => void;
  readonly core_setup_duel_obstacles: (a: number, b: number) => void;
  readonly core_shift_units: (a: number, b: number, c: number, d: number, e: number) => void;
  readonly core_sim_time: (a: number) => number;
  readonly core_soldier_approach: (a: number) => number;
  readonly core_soldier_collision: (a: number) => number;
  readonly core_soldier_count: (a: number) => number;
  readonly core_soldier_noise_amp: (a: number) => number;
  readonly core_soldier_run: (a: number) => number;
  readonly core_soldier_stats: (a: number, b: number) => [number, number];
  readonly core_spawn: (a: number, b: number) => void;
  readonly core_sph_ptr: (a: number) => number;
  readonly core_sx_ptr: (a: number) => number;
  readonly core_sy_ptr: (a: number) => number;
  readonly core_target_counts: (a: number) => [number, number];
  readonly core_target_lines: (a: number, b: number) => [number, number];
  readonly core_target_of: (a: number, b: number, c: number) => number;
  readonly core_terrain_active: (a: number) => number;
  readonly core_terrain_clear: (a: number) => void;
  readonly core_terrain_demo: (a: number, b: number) => void;
  readonly core_terrain_image: (a: number, b: number) => [number, number];
  readonly core_terrain_image_info: (a: number, b: number) => [number, number];
  readonly core_terrain_paint_circle: (a: number, b: number, c: number, d: number, e: number) => void;
  readonly core_terrain_paint_rect: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
  readonly core_terrain_rebuild: (a: number) => void;
  readonly core_terrain_version: (a: number) => number;
  readonly core_tx_ptr: (a: number) => number;
  readonly core_ty_ptr: (a: number) => number;
  readonly core_unit_alive: (a: number, b: number) => number;
  readonly core_unit_attack_cmd: (a: number, b: number) => number;
  readonly core_unit_count: (a: number) => number;
  readonly core_unit_info: (a: number, b: number) => [number, number];
  readonly core_unit_size: (a: number) => number;
  readonly core_update: (a: number, b: number) => void;
  readonly core_use_flow: (a: number) => number;
  readonly raster_new: () => number;
  readonly raster_out_ptr: (a: number) => number;
  readonly raster_render: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
  readonly raster_resize: (a: number, b: number, c: number) => void;
  readonly __wbindgen_export_0: WebAssembly.Table;
  readonly __wbindgen_free: (a: number, b: number, c: number) => void;
  readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;
/**
* Instantiates the given `module`, which can either be bytes or
* a precompiled `WebAssembly.Module`.
*
* @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
*
* @returns {InitOutput}
*/
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
* If `module_or_path` is {RequestInfo} or {URL}, makes a request and
* for everything else, calls `WebAssembly.instantiate` directly.
*
* @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
*
* @returns {Promise<InitOutput>}
*/
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
