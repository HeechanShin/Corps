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

fn pack(c: [u8; 3]) -> u32 { c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16 | 0xff00_0000 }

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
                let (px, py) = world.render_pos(i);   // 시뮬레이션 위치 + 공격/피격 떨림
                self.stamp(((px - cam_x) * scale) as i32, ((py - cam_y) * scale) as i32, size, color);
            }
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
        r.render(&w, 0.0, 0.0, 2.5, -1, true);   // size = round(3.0) = 3, 좌상단 (25, 25)
        for (x, y) in [(25, 25), (27, 27)] { assert_eq!(r.out[y * 64 + x], pack(PALETTE[0])); }
        assert_eq!(r.out[28 * 64 + 28], pack(BG));
        assert_eq!(r.out[24 * 64 + 24], pack(BG));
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
    fn soldiers_hidden_when_lod_draws_blobs() {
        let w = world_with_all_soldiers_at(20.0, 20.0);
        let mut r = Raster::new(); r.resize(64, 64);
        r.render(&w, 0.0, 0.0, 1.0, -1, false);
        assert_eq!(r.out[20 * 64 + 20], pack(BG));
    }
}
