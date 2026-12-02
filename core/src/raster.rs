//! 소프트웨어 래스터라이저: 배경·격자·병사를 RGBA u32 버퍼에 그린다 (플랫폼 무관).
//! 병사는 정수 픽셀에 선명하게 찍는다 (한 변 = max(1, round(scale×1.2)) 기기 픽셀, 나중에 찍은 병사가 덮어씀).
use crate::formation::UNIT_SIZE;
use crate::world::World;

pub const PALETTE: [[u8; 3]; 6] = [
    [255, 160, 74], [232, 200, 90], [106, 208, 122], [74, 176, 208], [122, 122, 224], [232, 138, 200],
];
const BG: [u8; 3] = [0x12, 0x17, 0x1a];
const GRID: [u8; 3] = [0x19, 0x1f, 0x22];
const GRID_STEP: f32 = 500.0;
const WHITE: [u8; 3] = [255, 255, 255];
const STICK: [u8; 3] = [255, 236, 170];   // 공격 막대 색

fn pack(c: [u8; 3]) -> u32 { c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16 | 0xff00_0000 }

/// 화살 / 화살 그림자 색
const ARROW: [u8; 3] = [255, 238, 160];
const SHADOW: [u8; 3] = [52, 56, 64];

pub struct Raster {
    w: usize,
    h: usize,
    pub out: Vec<u32>, // RGBA (리틀엔디언 바이트 순서 R,G,B,A)
}

impl Default for Raster { fn default() -> Self { Self::new() } }

impl Raster {
    pub fn new() -> Self { Raster { w: 0, h: 0, out: Vec::new() } }

    pub fn resize(&mut self, w: usize, h: usize) {
        self.w = w; self.h = h;
        self.out = vec![0; w * h];
    }
    pub fn size(&self) -> (usize, usize) { (self.w, self.h) }

    /// 좌상단 (px, py)에 한 변 size 인 정사각형을 찍는다 (화면 밖은 잘라냄)
    fn stamp(&mut self, px: i32, py: i32, size: i32, color: u32) {
        let (w, h) = (self.w as i32, self.h as i32);
        if px >= w || py >= h || px + size <= 0 || py + size <= 0 { return; }
        let (x0, x1) = (px.max(0) as usize, (px + size).min(w) as usize);
        for y in py.max(0)..(py + size).min(h) {
            let row = y as usize * self.w;
            self.out[row + x0..row + x1].fill(color);
        }
    }

    /// 선분 (기기 픽셀 좌표). 굵기 thick 인 점을 선을 따라 찍는다
    fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, thick: i32, color: u32) {
        let len = (x1 - x0).hypot(y1 - y0);
        let steps = len.ceil().max(1.0) as i32;
        for s in 0..=steps {
            let t = s as f32 / steps as f32;
            self.stamp((x0 + (x1 - x0) * t) as i32 - thick / 2, (y0 + (y1 - y0) * t) as i32 - thick / 2, thick, color);
        }
    }

    /// 배경+격자+병사. scale = 월드 1단위당 기기 픽셀 수(줌 × devicePixelRatio)
    pub fn render(&mut self, world: &World, cam_x: f32, cam_y: f32, scale: f32, selected: i32, soldiers: bool) {
        let (w, h) = (self.w, self.h);
        if w == 0 || h == 0 { return; }
        self.out.fill(pack(BG));
        let grid = pack(GRID);
        let mut gx = (cam_x / GRID_STEP).ceil() * GRID_STEP;
        while (gx - cam_x) * scale < w as f32 {
            let px = ((gx - cam_x) * scale) as i32;
            if px >= 0 { for y in 0..h { self.out[y * w + px as usize] = grid; } }
            gx += GRID_STEP;
        }
        let mut gy = (cam_y / GRID_STEP).ceil() * GRID_STEP;
        while (gy - cam_y) * scale < h as f32 {
            let py = ((gy - cam_y) * scale) as i32;
            if py >= 0 { self.out[py as usize * w..py as usize * w + w].fill(grid); }
            gy += GRID_STEP;
        }
        if !soldiers { return; }

        let size = ((scale * 1.2).round() as i32).max(1);
        for (u, unit) in world.units.iter().enumerate() {
            let color = pack(if u as i32 == selected { WHITE } else { PALETTE[world.display_color(u)] });
            for i in unit.first..unit.first + UNIT_SIZE {
                if !world.alive(i) { continue; }   // 죽은 병사는 그리지 않음
                let (px, py) = world.render_pos(i);   // 시뮬레이션 위치 + 공격/피격 떨림
                // 병사 사각형은 위치를 '중심'으로 그린다 (이전에는 위치가 왼쪽 위 모서리라 검 위치와 어긋났음)
                let half = size as f32 * 0.5;
                self.stamp(((px - cam_x) * scale - half).round() as i32, ((py - cam_y) * scale - half).round() as i32, size, color);
            }
        }
        // 날아가는 화살: 바닥에 그림자(어두운 점)를 두고, 포물선 높이만큼 위로 띄운 밝은 점을 그린다
        let asize = ((scale * 0.9).round() as i32).max(1);
        for i in 0..world.proj.len() {
            let Some((x, y, h)) = world.projectile_pose(i) else { continue };
            let (sx, sy) = ((x - cam_x) * scale, (y - cam_y) * scale);
            self.stamp(sx.round() as i32, sy.round() as i32, asize, pack(SHADOW));
            self.stamp(sx.round() as i32, (sy - h * scale).round() as i32, asize, pack(ARROW));
        }
        // 공격 막대: 휘두르는 중인 병사의 선분을 그린다 (끝에서 배경색으로 흐려짐)
        let thick = ((scale * 0.15).round() as i32).max(1);   // 가는 검: 배율에 비례하되 최소 1픽셀
        for i in 0..world.soldier_count() {
            if !world.alive(i) { continue; }
            let Some((x0, y0, x1, y1, fade)) = world.swing_segment(i) else { continue };
            let blend = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * fade).round() as u8;
            let col = pack([blend(STICK[0], BG[0]), blend(STICK[1], BG[1]), blend(STICK[2], BG[2])]);
            self.line((x0 - cam_x) * scale, (y0 - cam_y) * scale, (x1 - cam_x) * scale, (y1 - cam_y) * scale, thick, col);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world_with_all_soldiers_at(x: f32, y: f32) -> World {
        let mut w = World::new(1); w.spawn(1);
        for i in 0..100 { w.sx[i] = x; w.sy[i] = y; }
        w
    }

    #[test]
    fn soldier_is_one_crisp_pixel_at_scale_one() {
        let w = world_with_all_soldiers_at(20.7, 30.2);
        let mut r = Raster::new(); r.resize(64, 64);
        r.render(&w, 0.0, 0.0, 1.0, -1, true);
        assert_eq!(r.out[30 * 64 + 20], pack(PALETTE[0]));          // 소수점은 버림 → (20, 30)
        assert_eq!(r.out[30 * 64 + 21], pack(BG));                  // 번짐 없음
        assert_eq!(r.out[31 * 64 + 20], pack(BG));
    }

    #[test]
    fn size_follows_scale_for_device_pixel_ratio() {
        let w = world_with_all_soldiers_at(10.0, 10.0);
        let mut r = Raster::new(); r.resize(64, 64);
        r.render(&w, 0.0, 0.0, 2.5, -1, true);   // size = round(3.0) = 3, 중심 (25, 25) → 좌상단 round(25 − 1.5) = 24
        for (x, y) in [(24, 24), (26, 26)] { assert_eq!(r.out[y * 64 + x], pack(PALETTE[0])); }
        assert_eq!(r.out[27 * 64 + 27], pack(BG));
        assert_eq!(r.out[23 * 64 + 23], pack(BG));
    }

    #[test]
    fn selected_unit_is_white_and_offscreen_is_clipped() {
        let mut w = world_with_all_soldiers_at(5.0, 5.0);
        let mut r = Raster::new(); r.resize(16, 16);
        r.render(&w, 0.0, 0.0, 1.0, 0, true);
        assert_eq!(r.out[5 * 16 + 5], pack(WHITE));
        for i in 0..100 { w.sx[i] = -50.0; w.sy[i] = 500.0; }
        r.render(&w, 0.0, 0.0, 1.0, -1, true);                       // 화면 밖: 패닉 없이 무시
        assert!(r.out.iter().all(|p| *p == pack(BG) || *p == pack(GRID)));
    }

    #[test]
    fn swinging_stick_is_drawn_toward_the_target_and_fades_out() {
        let mut w = world_with_all_soldiers_at(20.0, 20.0);
        for i in 1..100 { w.sx[i] = 500.0; w.sy[i] = 500.0; }     // 병사 0 만 화면 안
        w.swg_t[0] = crate::combat::SWING_T * 0.5; w.swg_a[0] = 0.0; // 휘두르기 한가운데: 타겟 방향(+x)
        let mut r = Raster::new(); r.resize(64, 64);
        r.render(&w, 0.0, 0.0, 1.0, -1, true);
        let stick = |r: &Raster, x: usize, y: usize| r.out[y * 64 + x];
        assert_eq!(stick(&r, 22, 20), pack(STICK), "막대가 +x 방향으로 그려짐 (병사 중심에서 1.0~3.0 떨어진 곳)");
        assert_eq!(stick(&r, 10, 20), pack(BG), "반대쪽에는 없음");
        // 끝(fade=1)에는 배경색과 같아져 사라짐
        w.swg_t[0] = crate::combat::SWING_T * 0.9999;
        r.render(&w, 0.0, 0.0, 1.0, -1, true);
        let c = stick(&r, 22, 20);
        assert!(c == pack(BG) || (c & 255) < 0x30 + 0x12, "끝에서는 배경에 가깝게 흐려짐 {c:#x}");
        // 휘두르지 않으면 안 그려짐
        w.swg_t[0] = f32::INFINITY;
        r.render(&w, 0.0, 0.0, 1.0, -1, true);
        assert_eq!(stick(&r, 22, 20), pack(BG));
    }

    /// 병사 사각형은 위치를 중심으로 그려지므로, 오른쪽/왼쪽 어느 쪽을 공격해도 검이 몸 가장자리에서 대칭으로 시작한다
    #[test]
    fn soldier_is_centered_on_its_position_and_the_stick_is_symmetric_left_and_right() {
        let scale = 16.0f32;
        let extent = |ang: f32, swing: bool| {
            let mut w = world_with_all_soldiers_at(500.0, 500.0);
            w.sx[0] = 20.0; w.sy[0] = 20.0;
            if swing { w.swg_t[0] = crate::combat::SWING_T * 0.5; w.swg_a[0] = ang; }
            let mut r = Raster::new(); r.resize(900, 700);
            r.render(&w, 5.0, 5.0, scale, -1, true);
            let row = ((20.0f32 - 5.0) * scale) as usize;                 // 병사 중심 높이의 화면 y
            let (mut body, mut stick) = ((i32::MAX, i32::MIN), (i32::MAX, i32::MIN));
            for x in 0..900i32 {
                let p = r.out[row * 900 + x as usize];
                if p == pack(STICK) { stick.0 = stick.0.min(x); stick.1 = stick.1.max(x); }
                else if p == pack(PALETTE[0]) { body.0 = body.0.min(x); body.1 = body.1.max(x); }
            }
            (body, stick)
        };
        let center = (20.0 - 5.0) * scale;                                // 병사 실제 위치의 화면 x = 240
        let (body, _) = extent(0.0, false);                               // 검 없이: 몸 사각형 자체의 범위
        let (_, stick_r) = extent(0.0, true);
        let (_, stick_l) = extent(std::f32::consts::PI, true);
        let (body_r, body_l) = (body, body);
        assert!(((body.0 + body.1) as f32 / 2.0 - center).abs() <= 1.0, "사각형 중심이 실제 위치와 같아야 함 {body:?} / {center}");
        // 검은 몸 가장자리에서 시작: 오른쪽은 몸 오른쪽 끝 근처에서, 왼쪽은 몸 왼쪽 끝 근처에서 바깥으로 뻗는다 (같은 거리만큼 대칭)
        let (gap_r, gap_l) = (stick_r.0 - body_r.1, body_l.0 - stick_l.1);
        assert!(gap_r.abs() <= 2 && gap_l.abs() <= 2 && (gap_r - gap_l).abs() <= 1, "검과 몸 사이 간격 오른쪽 {gap_r} / 왼쪽 {gap_l} (대칭, 몸에 붙어야 함)");
        assert!(stick_r.1 > body_r.1 + 20 && stick_l.0 < body_l.0 - 20, "검이 몸 밖으로 뻗음");
    }

    #[test]
    fn soldiers_hidden_when_lod_draws_blobs() {
        let w = world_with_all_soldiers_at(20.0, 20.0);
        let mut r = Raster::new(); r.resize(64, 64);
        r.render(&w, 0.0, 0.0, 1.0, -1, false);
        assert_eq!(r.out[20 * 64 + 20], pack(BG));
    }
}
