let wasm;

const cachedTextDecoder = (typeof TextDecoder !== 'undefined' ? new TextDecoder('utf-8', { ignoreBOM: true, fatal: true }) : { decode: () => { throw Error('TextDecoder not available') } } );

if (typeof TextDecoder !== 'undefined') { cachedTextDecoder.decode(); };

let cachedUint8ArrayMemory0 = null;

function getUint8ArrayMemory0() {
    if (cachedUint8ArrayMemory0 === null || cachedUint8ArrayMemory0.byteLength === 0) {
        cachedUint8ArrayMemory0 = new Uint8Array(wasm.memory.buffer);
    }
    return cachedUint8ArrayMemory0;
}

function getStringFromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return cachedTextDecoder.decode(getUint8ArrayMemory0().subarray(ptr, ptr + len));
}

let cachedFloat32ArrayMemory0 = null;

function getFloat32ArrayMemory0() {
    if (cachedFloat32ArrayMemory0 === null || cachedFloat32ArrayMemory0.byteLength === 0) {
        cachedFloat32ArrayMemory0 = new Float32Array(wasm.memory.buffer);
    }
    return cachedFloat32ArrayMemory0;
}

function getArrayF32FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getFloat32ArrayMemory0().subarray(ptr / 4, ptr / 4 + len);
}

let cachedUint32ArrayMemory0 = null;

function getUint32ArrayMemory0() {
    if (cachedUint32ArrayMemory0 === null || cachedUint32ArrayMemory0.byteLength === 0) {
        cachedUint32ArrayMemory0 = new Uint32Array(wasm.memory.buffer);
    }
    return cachedUint32ArrayMemory0;
}

function getArrayU32FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getUint32ArrayMemory0().subarray(ptr / 4, ptr / 4 + len);
}

function getArrayU8FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getUint8ArrayMemory0().subarray(ptr / 1, ptr / 1 + len);
}

function _assertClass(instance, klass) {
    if (!(instance instanceof klass)) {
        throw new Error(`expected instance of ${klass.name}`);
    }
}

const CoreFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_core_free(ptr >>> 0, 1));

export class Core {

    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        CoreFinalization.unregister(this);
        return ptr;
    }

    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_core_free(ptr, 0);
    }
    /**
     * [평균 체력, 최소 체력, 체력 0 병사 수]
     * @returns {Float32Array}
     */
    hp_summary() {
        const ret = wasm.core_hp_summary(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * @param {number} ui
     * @param {number} x
     * @param {number} y
     */
    order_move(ui, x, y) {
        wasm.core_order_move(this.__wbg_ptr, ui, x, y);
    }
    /**
     * @param {boolean} v
     */
    set_attack(v) {
        wasm.core_set_attack(this.__wbg_ptr, v);
    }
    /**
     * 흐름장 길찾기 on/off (기본 켜짐). 끄면 이동 명령은 직선으로 가다 장애물에 막힘
     * 부대 사이 국소 회피 on/off (기본 켜짐)
     * 두 군단(0=왼쪽·진영0, 1=오른쪽·진영1)을 마주 보게 배치 (각 1만 명)
     * @param {number} separation
     */
    setup_duel(separation) {
        wasm.core_setup_duel(this.__wbg_ptr, separation);
    }
    /**
     * @param {number} ui
     * @returns {number}
     */
    unit_alive(ui) {
        const ret = wasm.core_unit_alive(this.__wbg_ptr, ui);
        return ret >>> 0;
    }
    /**
     * @returns {number}
     */
    unit_count() {
        const ret = wasm.core_unit_count(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @returns {number}
     */
    alive_count() {
        const ret = wasm.core_alive_count(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * 공격 명령: 목적지로 이동하다 적을 만나면 교전(병사 전원 동원), 적이 없어지면 다시 이동
     * @param {number} ui
     * @param {number} x
     * @param {number} y
     */
    attack_move(ui, x, y) {
        wasm.core_attack_move(this.__wbg_ptr, ui, x, y);
    }
    /**
     * @param {number} level
     * @param {number} idx
     */
    clear_order(level, idx) {
        wasm.core_clear_order(this.__wbg_ptr, level, idx);
    }
    /**
     * @param {number} corps
     * @returns {number}
     */
    corps_alive(corps) {
        const ret = wasm.core_corps_alive(this.__wbg_ptr, corps);
        return ret >>> 0;
    }
    /**
     * @param {number} dt
     */
    follow_step(dt) {
        wasm.core_follow_step(this.__wbg_ptr, dt);
    }
    /**
     * @returns {boolean}
     */
    local_avoid() {
        const ret = wasm.core_local_avoid(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * 명령 중인 단위: [level, 중심x, 중심y, 목적지x, 목적지y, 공격(1/0)] 반복
     * @returns {Float32Array}
     */
    order_lines() {
        const ret = wasm.core_order_lines(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * @param {number} ui
     * @param {number} f
     */
    set_faction(ui, f) {
        wasm.core_set_faction(this.__wbg_ptr, ui, f);
    }
    /**
     * 부대 a..b 를 즉시 (dx, dy) 만큼 옮긴다 (병사 위치 포함). 시나리오 배치용
     * @param {number} a
     * @param {number} b
     * @param {number} dx
     * @param {number} dy
     */
    shift_units(a, b, dx, dy) {
        wasm.core_shift_units(this.__wbg_ptr, a, b, dx, dy);
    }
    /**
     * @returns {boolean}
     */
    soldier_run() {
        const ret = wasm.core_soldier_run(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * @returns {number}
     */
    arrows_fired() {
        const ret = wasm.core_arrows_fired(this.__wbg_ptr);
        return ret;
    }
    /**
     * @param {number} corps
     * @returns {number}
     */
    corps_active(corps) {
        const ret = wasm.core_corps_active(this.__wbg_ptr, corps);
        return ret >>> 0;
    }
    /**
     * 지금까지 입힌 피해 합계
     * @returns {number}
     */
    damage_total() {
        const ret = wasm.core_damage_total(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {number}
     */
    deaths_total() {
        const ret = wasm.core_deaths_total(this.__wbg_ptr);
        return ret;
    }
    /**
     * 충돌 범위 디버그 (li 0..3): 3개씩 [x,y,r]
     * @param {number} li
     * @returns {Float32Array}
     */
    debug_groups(li) {
        const ret = wasm.core_debug_groups(this.__wbg_ptr, li);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * 그룹 외곽 원 [x, y, r] (level 1=천부장 그룹, 2=군단). 없으면 빈 배열
     * @param {number} level
     * @param {number} idx
     * @returns {Float32Array}
     */
    group_circle(level, idx) {
        const ret = wasm.core_group_circle(this.__wbg_ptr, level, idx);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * @param {boolean} v
     */
    set_cohesion(v) {
        wasm.core_set_cohesion(this.__wbg_ptr, v);
    }
    /**
     * @param {boolean} v
     */
    set_use_flow(v) {
        wasm.core_set_use_flow(this.__wbg_ptr, v);
    }
    /**
     * 디버그 선: level 1~3 의 [x0,y0,x1,y1,...] (자기 원 중심 → 타겟 원 중심)
     * @param {number} level
     * @returns {Float32Array}
     */
    target_lines(level) {
        const ret = wasm.core_target_lines(this.__wbg_ptr, level);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * @param {number} seed
     */
    terrain_demo(seed) {
        wasm.core_terrain_demo(this.__wbg_ptr, seed);
    }
    /**
     * 지금까지 일어난 공격 횟수
     * @returns {number}
     */
    attacks_total() {
        const ret = wasm.core_attacks_total(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {boolean}
     */
    auto_approach() {
        const ret = wasm.core_auto_approach(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * 후퇴 중이라 싸우지 않는 병사 수 / 전투 가능한 병사 수
     * @param {number} corps
     * @returns {number}
     */
    corps_retired(corps) {
        const ret = wasm.core_corps_retired(this.__wbg_ptr, corps);
        return ret >>> 0;
    }
    /**
     * @param {number} v
     */
    set_cmd_leash(v) {
        wasm.core_set_cmd_leash(this.__wbg_ptr, v);
    }
    /**
     * 공격 명령 중인 부대의 병사가 타겟을 찾는 범위 / 슬롯에서 벗어날 수 있는 최대 거리
     * @param {number} v
     */
    set_cmd_range(v) {
        wasm.core_set_cmd_range(this.__wbg_ptr, v);
    }
    /**
     * @param {boolean} v
     */
    set_targeting(v) {
        wasm.core_set_targeting(this.__wbg_ptr, v);
    }
    /**
     * @returns {number}
     */
    soldier_count() {
        const ret = wasm.core_soldier_count(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * [현재 체력, 최대 체력, 공격력, 공격 간격]
     * @param {number} i
     * @returns {Float32Array}
     */
    soldier_stats(i) {
        const ret = wasm.core_soldier_stats(this.__wbg_ptr, i);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * 타겟이 있는 개체 수 [병사, 백부장, 천부장, 만부장]
     * @returns {Uint32Array}
     */
    target_counts() {
        const ret = wasm.core_target_counts(this.__wbg_ptr);
        var v1 = getArrayU32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    terrain_clear() {
        wasm.core_terrain_clear(this.__wbg_ptr);
    }
    /**
     * @param {number} level
     * @returns {Uint8Array}
     */
    terrain_image(level) {
        const ret = wasm.core_terrain_image(this.__wbg_ptr, level);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * 지금까지 계산한 흐름장 수
     * @returns {number}
     */
    flows_computed() {
        const ret = wasm.core_flows_computed(this.__wbg_ptr);
        return ret;
    }
    /**
     * 교전 수칙 세트를 군단 전체에 건다: 0 없음 1 부대 교대 2 후퇴(부대 25%·그룹 40%) 3 그룹 지원 4 접촉 시 방진 5 전부
     * @param {number} corps
     * @param {number} id
     */
    set_roe_preset(corps, id) {
        wasm.core_set_roe_preset(this.__wbg_ptr, corps, id);
    }
    /**
     * @param {number} v
     */
    set_time_scale(v) {
        wasm.core_set_time_scale(this.__wbg_ptr, v);
    }
    /**
     * 부대(100명) 전체 업그레이드
     * @param {number} unit
     * @param {number} hp
     * @param {number} attack
     * @param {number} interval
     */
    set_unit_stats(unit, hp, attack, interval) {
        wasm.core_set_unit_stats(this.__wbg_ptr, unit, hp, attack, interval);
    }
    /**
     * @returns {boolean}
     */
    terrain_active() {
        const ret = wasm.core_terrain_active(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * @param {number} ui
     * @param {number} form
     */
    apply_formation(ui, form) {
        wasm.core_apply_formation(this.__wbg_ptr, ui, form);
    }
    /**
     * @returns {number}
     */
    formation_count() {
        const ret = wasm.core_formation_count(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @param {number} k
     * @returns {Float32Array}
     */
    formation_slots(k) {
        const ret = wasm.core_formation_slots(this.__wbg_ptr, k);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * @returns {number}
     */
    noise_table_ptr() {
        const ret = wasm.core_noise_table_ptr(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * 위계별 동시 명령: level 0=부대 1=천부장 그룹 2=만부장 그룹(군단). 단위마다 따로, 서로 다른 위치로 동시에 걸 수 있다.
     * 부대의 이동은 자기·천부장·만부장 명령 방향의 가중 평균 (가중치는 set_intent_weights)
     * @param {number} level
     * @param {number} idx
     * @param {number} x
     * @param {number} y
     */
    order_move_node(level, idx, x, y) {
        wasm.core_order_move_node(this.__wbg_ptr, level, idx, x, y);
    }
    /**
     * 화살 i 의 [바닥 x, 바닥 y, 높이] (없으면 빈 배열)
     * @param {number} i
     * @returns {Float32Array}
     */
    projectile_pose(i) {
        const ret = wasm.core_projectile_pose(this.__wbg_ptr, i);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * @param {boolean} v
     */
    set_local_avoid(v) {
        wasm.core_set_local_avoid(this.__wbg_ptr, v);
    }
    /**
     * 접근 시 걷는 대신 달려감 (기본 꺼짐)
     * @param {boolean} v
     */
    set_soldier_run(v) {
        wasm.core_set_soldier_run(this.__wbg_ptr, v);
    }
    /**
     * 칠한 뒤 한 번 호출 (위계별 통행 마스크 다시 만듦)
     */
    terrain_rebuild() {
        wasm.core_terrain_rebuild(this.__wbg_ptr);
    }
    /**
     * @returns {number}
     */
    terrain_version() {
        const ret = wasm.core_terrain_version(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @param {number} ui
     * @returns {boolean}
     */
    unit_attack_cmd(ui) {
        const ret = wasm.core_unit_attack_cmd(this.__wbg_ptr, ui);
        return ret !== 0;
    }
    /**
     * @param {number} level
     * @param {number} idx
     * @param {number} x
     * @param {number} y
     */
    attack_move_node(level, idx, x, y) {
        wasm.core_attack_move_node(this.__wbg_ptr, level, idx, x, y);
    }
    clear_all_orders() {
        wasm.core_clear_all_orders(this.__wbg_ptr);
    }
    /**
     * @returns {boolean}
     */
    color_by_faction() {
        const ret = wasm.core_color_by_faction(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * @param {number} k
     * @returns {number}
     */
    formation_radius(k) {
        const ret = wasm.core_formation_radius(this.__wbg_ptr, k);
        return ret;
    }
    /**
     * @param {number} a
     * @param {number} b
     * @param {number} x
     * @param {number} y
     */
    order_move_group(a, b, x, y) {
        wasm.core_order_move_group(this.__wbg_ptr, a, b, x, y);
    }
    /**
     * @returns {number}
     */
    projectile_count() {
        const ret = wasm.core_projectile_count(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @param {number} v
     */
    set_attack_range(v) {
        wasm.core_set_attack_range(this.__wbg_ptr, v);
    }
    /**
     * @param {number} ui
     */
    set_unit_archers(ui) {
        wasm.core_set_unit_archers(this.__wbg_ptr, ui);
    }
    /**
     * @returns {boolean}
     */
    soldier_approach() {
        const ret = wasm.core_soldier_approach(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * @param {number} a
     * @param {number} b
     * @param {number} x
     * @param {number} y
     */
    attack_move_group(a, b, x, y) {
        wasm.core_attack_move_group(this.__wbg_ptr, a, b, x, y);
    }
    /**
     * @param {boolean} v
     */
    set_auto_approach(v) {
        wasm.core_set_auto_approach(this.__wbg_ptr, v);
    }
    /**
     * @param {number} level
     * @param {number} r
     */
    set_default_range(level, r) {
        wasm.core_set_default_range(this.__wbg_ptr, level, r);
    }
    /**
     * 전 병사 + 앞으로 생길 병사의 능력치를 통일 (체력은 가득 채움)
     * @param {number} hp
     * @param {number} attack
     * @param {number} interval
     */
    set_default_stats(hp, attack, interval) {
        wasm.core_set_default_stats(this.__wbg_ptr, hp, attack, interval);
    }
    /**
     * 수칙: 천부장 그룹 생존 비율이 이 값 아래면 후퇴 (0 = 없음)
     * @param {number} corps
     * @param {number} r
     */
    set_retreat_ratio(corps, r) {
        wasm.core_set_retreat_ratio(this.__wbg_ptr, corps, r);
    }
    /**
     * @param {number} i
     * @param {number} hp
     * @param {number} attack
     * @param {number} interval
     */
    set_soldier_stats(i, hp, attack, interval) {
        wasm.core_set_soldier_stats(this.__wbg_ptr, i, hp, attack, interval);
    }
    /**
     * @param {number} v
     */
    set_switch_margin(v) {
        wasm.core_set_switch_margin(this.__wbg_ptr, v);
    }
    /**
     * @returns {boolean}
     */
    soldier_collision() {
        const ret = wasm.core_soldier_collision(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * 병사 속도 노이즈 진폭 (SOLDIER_NOISE × noise)
     * @returns {number}
     */
    soldier_noise_amp() {
        const ret = wasm.core_soldier_noise_amp(this.__wbg_ptr);
        return ret;
    }
    /**
     * 대결 배치 때 천부장 그룹마다 맨 뒤 n개 부대를 궁병으로 (0 = 없음)
     * @param {number} n
     */
    set_deploy_archers(n) {
        wasm.core_set_deploy_archers(this.__wbg_ptr, n);
    }
    /**
     * 명령 가중치 [백부장, 천부장, 만부장]
     * @param {number} w0
     * @param {number} w1
     * @param {number} w2
     */
    set_intent_weights(w0, w1, w2) {
        wasm.core_set_intent_weights(this.__wbg_ptr, w0, w1, w2);
    }
    /**
     * 타겟 해제 범위 배수 (≤0 이면 유지 안 함), 갈아타기 여유 (범위 대비 비율)
     * @param {number} v
     */
    set_target_release(v) {
        wasm.core_set_target_release(this.__wbg_ptr, v);
    }
    /**
     * 렌더용 이미지 [너비, 높이, 칸 크기] / RGBA. level 0 = 전부(8px), 2 = 중간 이상(32px), 3 = 큰 것만(64px)
     * @param {number} level
     * @returns {Float32Array}
     */
    terrain_image_info(level) {
        const ret = wasm.core_terrain_image_info(this.__wbg_ptr, level);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * @param {number} x0
     * @param {number} y0
     * @param {number} x1
     * @param {number} y1
     * @param {number} kind
     */
    terrain_paint_rect(x0, y0, x1, y1, kind) {
        wasm.core_terrain_paint_rect(this.__wbg_ptr, x0, y0, x1, y1, kind);
    }
    /**
     * 부대에서 지금까지 한 번이라도 공격에 성공한 병사 수
     * @param {number} ui
     * @returns {number}
     */
    attack_participants(ui) {
        const ret = wasm.core_attack_participants(this.__wbg_ptr, ui);
        return ret >>> 0;
    }
    /**
     * 전 병사의 공격속도(공격 간격, 초)
     * @param {number} v
     */
    set_attack_interval(v) {
        wasm.core_set_attack_interval(this.__wbg_ptr, v);
    }
    /**
     * 진영별 색 구분 (표시 전용)
     * @param {boolean} v
     */
    set_color_by_faction(v) {
        wasm.core_set_color_by_faction(this.__wbg_ptr, v);
    }
    /**
     * 타겟이 있는 개체가 타겟 쪽으로 자동 접근 (공격은 아직 없음)
     * 타겟이 있는 병사가 타겟 병사 쪽으로 걸어감 (슬롯에서 일정 거리까지). 기본 꺼짐
     * @param {boolean} v
     */
    set_soldier_approach(v) {
        wasm.core_set_soldier_approach(this.__wbg_ptr, v);
    }
    /**
     * 장애물 전장에서의 대결 배치: 가운데 능선(틈 둘)과 진흙·늪·바위가 있는 지형. 전장 중심은 (4000, 4000)
     * @param {number} separation
     */
    setup_duel_obstacles(separation) {
        wasm.core_setup_duel_obstacles(this.__wbg_ptr, separation);
    }
    /**
     * @param {number} x
     * @param {number} y
     * @param {number} r
     * @param {number} kind
     */
    terrain_paint_circle(x, y, r, kind) {
        wasm.core_terrain_paint_circle(this.__wbg_ptr, x, y, r, kind);
    }
    /**
     * 적군 병사끼리 충돌 on/off, 진영 지정, 직전 프레임의 겹친 적군 병사 쌍 수
     * @param {boolean} v
     */
    set_soldier_collision(v) {
        wasm.core_set_soldier_collision(this.__wbg_ptr, v);
    }
    /**
     * @param {number} form
     */
    set_apply_formation_all(form) {
        wasm.core_set_apply_formation_all(this.__wbg_ptr, form);
    }
    /**
     * 지휘관(부대·천부장·만부장) 단위 충돌을 적 부대끼리도 적용 (기본 꺼짐: 적끼리는 파고들어 교전)
     * @param {boolean} v
     */
    set_enemy_commander_collision(v) {
        wasm.core_set_enemy_commander_collision(this.__wbg_ptr, v);
    }
    /**
     * @param {number} seed
     */
    constructor(seed) {
        const ret = wasm.core_new(seed);
        this.__wbg_ptr = ret >>> 0;
        CoreFinalization.register(this, this.__wbg_ptr, this);
        return this;
    }
    /**
     * @returns {boolean}
     */
    roam() {
        const ret = wasm.core_roam(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * LOD 덩어리 (level 1=부대, 2=천부장 그룹): 6개씩 [x,y,r,부대수,색,선택]
     * @param {number} level
     * @param {number} selected
     * @returns {Float32Array}
     */
    blobs(level, selected) {
        const ret = wasm.core_blobs(this.__wbg_ptr, level, selected);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * @returns {boolean}
     */
    death() {
        const ret = wasm.core_death(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * @returns {number}
     */
    noise() {
        const ret = wasm.core_noise(this.__wbg_ptr);
        return ret;
    }
    reset() {
        wasm.core_reset(this.__wbg_ptr);
    }
    /**
     * @param {number} count
     */
    spawn(count) {
        wasm.core_spawn(this.__wbg_ptr, count);
    }
    /**
     * @returns {boolean}
     */
    attack() {
        const ret = wasm.core_attack(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * [x0, y0, x1, y1]
     * @returns {Float32Array}
     */
    bounds() {
        const ret = wasm.core_bounds(this.__wbg_ptr);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * @returns {number}
     */
    ph_ptr() {
        const ret = wasm.core_ph_ptr(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @returns {number}
     */
    sx_ptr() {
        const ret = wasm.core_sx_ptr(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @returns {number}
     */
    sy_ptr() {
        const ret = wasm.core_sy_ptr(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @returns {number}
     */
    tx_ptr() {
        const ret = wasm.core_tx_ptr(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @returns {number}
     */
    ty_ptr() {
        const ret = wasm.core_ty_ptr(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @param {number} dt
     */
    update(dt) {
        wasm.core_update(this.__wbg_ptr, dt);
    }
    /**
     * 부대 색 팔레트 (RGB 6색 = 18바이트)
     * @returns {Uint8Array}
     */
    palette() {
        const ret = wasm.core_palette(this.__wbg_ptr);
        var v1 = getArrayU8FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 1, 1);
        return v1;
    }
    /**
     * @param {number} corps
     * @returns {number}
     */
    plan_id(corps) {
        const ret = wasm.core_plan_id(this.__wbg_ptr, corps);
        return ret;
    }
    /**
     * @returns {number}
     */
    sph_ptr() {
        const ret = wasm.core_sph_ptr(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @returns {boolean}
     */
    cohesion() {
        const ret = wasm.core_cohesion(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * @returns {bigint}
     */
    contacts() {
        const ret = wasm.core_contacts(this.__wbg_ptr);
        return BigInt.asUintN(64, ret);
    }
    /**
     * 외곽 원 사이 간격 (level 0=부대 1=천부장 2=만부장). 직전 프레임의 원 기준
     * @param {number} level
     * @param {number} a
     * @param {number} b
     * @returns {number}
     */
    hull_gap(level, a, b) {
        const ret = wasm.core_hull_gap(this.__wbg_ptr, level, a, b);
        return ret;
    }
    /**
     * @param {number} level
     * @param {number} idx
     * @returns {number}
     */
    range_of(level, idx) {
        const ret = wasm.core_range_of(this.__wbg_ptr, level, idx);
        return ret;
    }
    /**
     * 작전 id: 0 없음 1 돌진 2 방어 후 반격 3 측면 기동 4 양익 포위 5 유인 후 역습
     * @param {number} corps
     * @param {number} id
     */
    set_plan(corps, id) {
        wasm.core_set_plan(this.__wbg_ptr, corps, id);
    }
    /**
     * @param {boolean} v
     */
    set_roam(v) {
        wasm.core_set_roam(this.__wbg_ptr, v);
    }
    /**
     * @returns {number}
     */
    sim_time() {
        const ret = wasm.core_sim_time(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {boolean}
     */
    use_flow() {
        const ret = wasm.core_use_flow(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * @param {number} wx
     * @param {number} wy
     * @param {number} zoom
     * @returns {number}
     */
    pick_unit(wx, wy, zoom) {
        const ret = wasm.core_pick_unit(this.__wbg_ptr, wx, wy, zoom);
        return ret;
    }
    /**
     * @param {number} id
     * @returns {string}
     */
    static plan_name(id) {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.core_plan_name(id);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * 수칙 발동 횟수 [부대 후퇴, 그룹 후퇴, 교대, 지원, 부대 복귀, 그룹 복귀]
     * @returns {Uint32Array}
     */
    roe_stats() {
        const ret = wasm.core_roe_stats(this.__wbg_ptr);
        var v1 = getArrayU32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * 사망 처리 on/off (체력 0 이면 전투에서 빠지고 사라짐). 기본 켜짐
     * @param {boolean} v
     */
    set_death(v) {
        wasm.core_set_death(this.__wbg_ptr, v);
    }
    /**
     * @param {number} v
     */
    set_noise(v) {
        wasm.core_set_noise(this.__wbg_ptr, v);
    }
    /**
     * @param {number} level
     * @param {number} idx
     * @param {number} r
     */
    set_range(level, idx, r) {
        wasm.core_set_range(this.__wbg_ptr, level, idx, r);
    }
    /**
     * 타겟 번호, 없으면 -1
     * @param {number} level
     * @param {number} idx
     * @returns {number}
     */
    target_of(level, idx) {
        const ret = wasm.core_target_of(this.__wbg_ptr, level, idx);
        return ret;
    }
    /**
     * [cx, cy, 목적지x, 목적지y, form, face]
     * @param {number} ui
     * @returns {Float32Array}
     */
    unit_info(ui) {
        const ret = wasm.core_unit_info(this.__wbg_ptr, ui);
        var v1 = getArrayF32FromWasm0(ret[0], ret[1]).slice();
        wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
        return v1;
    }
    /**
     * @returns {number}
     */
    unit_size() {
        const ret = wasm.core_unit_size(this.__wbg_ptr);
        return ret >>> 0;
    }
}

const RasterFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_raster_free(ptr >>> 0, 1));
/**
 * 소프트웨어 래스터라이저 (배경·격자·병사). 결과 버퍼는 out_ptr()로 wasm 메모리에서 직접 읽는다.
 */
export class Raster {

    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        RasterFinalization.unregister(this);
        return ptr;
    }

    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_raster_free(ptr, 0);
    }
    constructor() {
        const ret = wasm.raster_new();
        this.__wbg_ptr = ret >>> 0;
        RasterFinalization.register(this, this.__wbg_ptr, this);
        return this;
    }
    /**
     * scale = 줌 × devicePixelRatio (월드 1단위당 기기 픽셀)
     * @param {Core} core
     * @param {number} cam_x
     * @param {number} cam_y
     * @param {number} scale
     * @param {number} selected
     * @param {boolean} soldiers
     */
    render(core, cam_x, cam_y, scale, selected, soldiers) {
        _assertClass(core, Core);
        wasm.raster_render(this.__wbg_ptr, core.__wbg_ptr, cam_x, cam_y, scale, selected, soldiers);
    }
    /**
     * @param {number} w
     * @param {number} h
     */
    resize(w, h) {
        wasm.raster_resize(this.__wbg_ptr, w, h);
    }
    /**
     * @returns {number}
     */
    out_ptr() {
        const ret = wasm.raster_out_ptr(this.__wbg_ptr);
        return ret >>> 0;
    }
}

async function __wbg_load(module, imports) {
    if (typeof Response === 'function' && module instanceof Response) {
        if (typeof WebAssembly.instantiateStreaming === 'function') {
            try {
                return await WebAssembly.instantiateStreaming(module, imports);

            } catch (e) {
                if (module.headers.get('Content-Type') != 'application/wasm') {
                    console.warn("`WebAssembly.instantiateStreaming` failed because your server does not serve Wasm with `application/wasm` MIME type. Falling back to `WebAssembly.instantiate` which is slower. Original error:\n", e);

                } else {
                    throw e;
                }
            }
        }

        const bytes = await module.arrayBuffer();
        return await WebAssembly.instantiate(bytes, imports);

    } else {
        const instance = await WebAssembly.instantiate(module, imports);

        if (instance instanceof WebAssembly.Instance) {
            return { instance, module };

        } else {
            return instance;
        }
    }
}

function __wbg_get_imports() {
    const imports = {};
    imports.wbg = {};
    imports.wbg.__wbindgen_init_externref_table = function() {
        const table = wasm.__wbindgen_export_0;
        const offset = table.grow(4);
        table.set(0, undefined);
        table.set(offset + 0, undefined);
        table.set(offset + 1, null);
        table.set(offset + 2, true);
        table.set(offset + 3, false);
        ;
    };
    imports.wbg.__wbindgen_throw = function(arg0, arg1) {
        throw new Error(getStringFromWasm0(arg0, arg1));
    };

    return imports;
}

function __wbg_init_memory(imports, memory) {

}

function __wbg_finalize_init(instance, module) {
    wasm = instance.exports;
    __wbg_init.__wbindgen_wasm_module = module;
    cachedFloat32ArrayMemory0 = null;
    cachedUint32ArrayMemory0 = null;
    cachedUint8ArrayMemory0 = null;


    wasm.__wbindgen_start();
    return wasm;
}

function initSync(module) {
    if (wasm !== undefined) return wasm;


    if (typeof module !== 'undefined') {
        if (Object.getPrototypeOf(module) === Object.prototype) {
            ({module} = module)
        } else {
            console.warn('using deprecated parameters for `initSync()`; pass a single object instead')
        }
    }

    const imports = __wbg_get_imports();

    __wbg_init_memory(imports);

    if (!(module instanceof WebAssembly.Module)) {
        module = new WebAssembly.Module(module);
    }

    const instance = new WebAssembly.Instance(module, imports);

    return __wbg_finalize_init(instance, module);
}

async function __wbg_init(module_or_path) {
    if (wasm !== undefined) return wasm;


    if (typeof module_or_path !== 'undefined') {
        if (Object.getPrototypeOf(module_or_path) === Object.prototype) {
            ({module_or_path} = module_or_path)
        } else {
            console.warn('using deprecated parameters for the initialization function; pass a single object instead')
        }
    }

    if (typeof module_or_path === 'undefined') {
        module_or_path = new URL('corps_core_bg.wasm', import.meta.url);
    }
    const imports = __wbg_get_imports();

    if (typeof module_or_path === 'string' || (typeof Request === 'function' && module_or_path instanceof Request) || (typeof URL === 'function' && module_or_path instanceof URL)) {
        module_or_path = fetch(module_or_path);
    }

    __wbg_init_memory(imports);

    const { instance, module } = await __wbg_load(await module_or_path, imports);

    return __wbg_finalize_init(instance, module);
}

export { initSync };
export default __wbg_init;
