//! 소프트웨어 래스터라이저: 병사를 밀도 누적(면적 커버리지) 방식으로 안티앨리어싱해 그린다.
//! 플랫폼 무관(출력은 RGBA u32 버퍼). 웹은 이 버퍼를 캔버스에 올리기만 하면 된다.
//! - 병사 = 한 변 s(기기 픽셀, 최소 1)의 사각형. 겹치는 픽셀마다 겹친 면적만큼 가중치를 누적.
//! - 서브픽셀로 움직여도 밝기가 연속적으로 변해 깜빡임/계단이 없고, 축소해도 밀집도가 밝기로 남음.
use crate::formation::UNIT_SIZE;
use crate::world::World;

pub const PALETTE: [[u8; 3]; 6] = [
    [255, 160, 74], [232, 200, 90], [106, 208, 122], [74, 176, 208], [122, 122, 224], [232, 138, 200],
];
const BG: [u8; 3] = [0x12, 0x17, 0x1a];
const GRID: [u8; 3] = [0x19, 0x1f, 0x22];
const GRID_STEP: f32 = 500.0;
const WHITE: [u8; 3] = [255, 255, 255];
/// 병사 간격이 픽셀 격자와 비슷해질 때(≈2px) 규칙적인 대형이 만드는 모아레 줄무늬를 깨기 위한
/// 병사별 '고정' 서브픽셀 오차(기기 픽셀 단위). 병사마다 값이 고정이라 움직여도 반짝이지 않고,
/// 확대할수록(scale↑) 서서히 0으로 줄어 대형이 그대로 정돈돼 보인다.
const JITTER_PX: f32 = 0.6;
/// 병사 한 변의 최소 크기(기기 픽셀). 1보다 크게 잡아 필터를 넓혀 줄무늬를 더 누그러뜨림
const MIN_SIZE: f32 = 1.25;

fn pack(c: [u8; 3]) -> u32 { c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16 | 0xff00_0000 }

pub struct Raster {
    w: usize,
    h: usize,
    acc: Vec<f32>,      // 픽셀당 [r*w, g*w, b*w, w] 누적
    pub out: Vec<u32>,  // RGBA (리틀엔디언 바이트 순서 R,G,B,A)
    ymin: usize,
    ymax: usize,
}

impl Default for Raster { fn default() -> Self { Self::new() } }

impl Raster {
    pub fn new() -> Self { Raster { w: 0, h: 0, acc: Vec::new(), out: Vec::new(), ymin: usize::MAX, ymax: 0 } }

    pub fn resize(&mut self, w: usize, h: usize) {
        self.w = w; self.h = h;
        self.acc = vec![0.0; w * h * 4];
        self.out = vec![0; w * h];
        self.ymin = usize::MAX; self.ymax = 0;
    }
    pub fn size(&self) -> (usize, usize) { (self.w, self.h) }

    /// 중심 (x, y), 한 변 s 인 사각형을 면적 커버리지로 누적 (기기 픽셀 좌표)
    pub fn splat(&mut self, x: f32, y: f32, s: f32, c: [u8; 3]) {
        let (w, h) = (self.w as i32, self.h as i32);
        let (x0, x1, y0, y1) = (x - s * 0.5, x + s * 0.5, y - s * 0.5, y + s * 0.5);
        if x1 <= 0.0 || y1 <= 0.0 || x0 >= w as f32 || y0 >= h as f32 { return; }
        let (ix0, ix1) = ((x0.floor() as i32).max(0), ((x1.ceil() as i32) - 1).min(w - 1));
        let (iy0, iy1) = ((y0.floor() as i32).max(0), ((y1.ceil() as i32) - 1).min(h - 1));
        let (cr, cg, cb) = (c[0] as f32, c[1] as f32, c[2] as f32);
        self.ymin = self.ymin.min(iy0 as usize);
        self.ymax = self.ymax.max(iy1 as usize);
        for iy in iy0..=iy1 {
            let cy = ((y1.min(iy as f32 + 1.0)) - y0.max(iy as f32)).max(0.0);
            let row = iy as usize * self.w;
            for ix in ix0..=ix1 {
                let cx = ((x1.min(ix as f32 + 1.0)) - x0.max(ix as f32)).max(0.0);
                let wgt = cx * cy;
                let i = (row + ix as usize) * 4;
                self.acc[i] += cr * wgt; self.acc[i + 1] += cg * wgt; self.acc[i + 2] += cb * wgt; self.acc[i + 3] += wgt;
            }
        }
    }

    /// 배경+격자를 그린 뒤, 누적된 병사를 합성한다.
    /// scale = 월드 1단위당 기기 픽셀 수(줌 × devicePixelRatio)
    pub fn render(&mut self, world: &World, cam_x: f32, cam_y: f32, scale: f32, selected: i32, soldiers: bool) {
        let (w, h) = (self.w, self.h);
        if w == 0 || h == 0 { return; }
        self.out.fill(pack(BG));
        let grid = pack(GRID);
        let mut gx = (cam_x / GRID_STEP).ceil() * GRID_STEP;
        while (gx - cam_x) * scale < w as f32 {
            let px = ((gx - cam_x) * scale).round();
            if px >= 0.0 { for y in 0..h { self.out[y * w + px as usize] = grid; } }
            gx += GRID_STEP;
        }
        let mut gy = (cam_y / GRID_STEP).ceil() * GRID_STEP;
        while (gy - cam_y) * scale < h as f32 {
            let py = ((gy - cam_y) * scale).round();
            if py >= 0.0 { self.out[py as usize * w..py as usize * w + w].fill(grid); }
            gy += GRID_STEP;
        }
        if !soldiers { return; }

        let s = scale.max(MIN_SIZE);
        let jit = JITTER_PX * (1.0 - ((scale - 1.0) / 1.5).clamp(0.0, 1.0));
        for (u, unit) in world.units.iter().enumerate() {
            let c = if u as i32 == selected { WHITE } else { PALETTE[(u / 10) % 6] };
            for i in unit.first..unit.first + UNIT_SIZE {
                let (ph, sp) = (world.ph[i], world.sph[i]);
                let (jx, jy) = ((ph - 0.5) * jit, ((ph * 91.7 + sp * 13.1).fract() - 0.5) * jit);
                self.splat((world.sx[i] - cam_x) * scale + jx, (world.sy[i] - cam_y) * scale + jy, s, c);
            }
        }
        if self.ymin == usize::MAX { return; }
        for y in self.ymin..=self.ymax.min(h - 1) {
            for x in 0..w {
                let i = (y * w + x) * 4;
                let a = self.acc[i + 3];
                if a <= 0.0 { continue; }
                let al = a.min(1.0);
                let bg = self.out[y * w + x];
                let (br, bgc, bb) = ((bg & 255) as f32, ((bg >> 8) & 255) as f32, ((bg >> 16) & 255) as f32);
                let r = br + (self.acc[i] / a - br) * al;
                let g = bgc + (self.acc[i + 1] / a - bgc) * al;
                let b = bb + (self.acc[i + 2] / a - bb) * al;
                self.out[y * w + x] = pack([(r + 0.5) as u8, (g + 0.5) as u8, (b + 0.5) as u8]); // 반올림(255가 254로 내려가지 않게)
                self.acc[i] = 0.0; self.acc[i + 1] = 0.0; self.acc[i + 2] = 0.0; self.acc[i + 3] = 0.0;
            }
        }
        self.ymin = usize::MAX; self.ymax = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn total_weight(r: &Raster) -> f32 { r.acc.chunks(4).map(|p| p[3]).sum() }
    fn touched(r: &Raster) -> usize { r.acc.chunks(4).filter(|p| p[3] > 0.0).count() }

    #[test]
    fn subpixel_soldier_spreads_over_four_pixels_and_keeps_total_energy() {
        let mut r = Raster::new(); r.resize(40, 40);
        r.splat(10.25, 10.75, 1.0, PALETTE[0]);
        assert!((total_weight(&r) - 1.0).abs() < 1e-5);
        assert_eq!(touched(&r), 4);
    }

    #[test]
    fn large_soldier_covers_its_area_with_fractional_edges() {
        let mut r = Raster::new(); r.resize(40, 40);
        r.splat(20.5, 20.5, 3.0, PALETTE[0]);
        assert!((total_weight(&r) - 9.0).abs() < 1e-4);
        r.acc.fill(0.0);
        r.splat(20.0, 20.0, 3.0, PALETTE[0]); // 경계가 픽셀 경계에 걸리지 않음 → 4x4 픽셀에 분산
        assert!((total_weight(&r) - 9.0).abs() < 1e-4);
    }

    #[test]
    fn brightness_is_continuous_under_subpixel_motion() {
        // 픽셀 (10,10)의 가중치가 x를 0.05씩 움직여도 크게 튀지 않아야 함 (정수 반올림 방식이면 0↔1로 점프)
        let mut prev = None; let mut worst: f32 = 0.0;
        for k in 0..40 {
            let mut r = Raster::new(); r.resize(30, 30);
            r.splat(9.5 + k as f32 * 0.05, 10.5, 1.0, PALETTE[0]);
            let v = r.acc[(10 * 30 + 10) * 4 + 3];
            if let Some(p) = prev { worst = worst.max((v - p as f32).abs()); }
            prev = Some(v);
        }
        assert!(worst <= 0.051, "worst step {worst}");
    }

    #[test]
    fn dense_overlap_saturates_to_exact_color() {
        let mut w = World::new(1); w.spawn(1);
        for i in 0..100 { w.sx[i] = 20.5; w.sy[i] = 20.5; }
        let mut r = Raster::new(); r.resize(64, 64);
        r.render(&w, 0.0, 0.0, 1.0, -1, true);
        assert_eq!(r.out[20 * 64 + 20], pack(PALETTE[0]));          // 100명이 겹쳐도 색이 넘치지 않음
        assert_eq!(r.out[5 * 64 + 5], pack(BG));
        assert!(r.acc.iter().all(|v| *v == 0.0), "합성 후 누적 버퍼가 비워져야 함");
    }

    #[test]
    fn selected_unit_is_white_and_scale_two_gives_two_pixel_soldiers() {
        let mut w = World::new(1); w.spawn(1);
        for i in 0..100 { w.sx[i] = 10.0; w.sy[i] = 10.0; }
        let mut r = Raster::new(); r.resize(64, 64);
        r.render(&w, 0.0, 0.0, 2.0, 0, true);  // scale 2 → 한 변 2px: 중심 (20,20) → 픽셀 19..20
        // 지터로 가장자리 커버리지가 100%에 못 미칠 수 있어 거의 흰색(≥240)이면 통과
        for (x, y) in [(19, 19), (20, 20)] {
            let px = r.out[y * 64 + x];
            assert!((0..3).all(|k| (px >> (8 * k)) & 255 >= 240), "({x},{y}) = {px:#x}");
        }
        assert_eq!(r.out[23 * 64 + 23], pack(BG));   // 지터(≤0.33px)로 가장자리가 살짝 번져도 두 칸 밖은 배경
    }
}
