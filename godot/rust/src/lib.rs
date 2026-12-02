//! Godot 4 셸. 시뮬레이션은 전부 corps-core 가 계산하고, 이 파일은
//! (1) 병사 위치를 GPU 텍스처로 올려 소수 좌표 그대로 그리고 (2) LOD 덩어리/격자/선택 표시를 그리고
//! (3) GDScript(UI·입력)에 필요한 얇은 API만 노출한다.
use corps_core::formation::UNIT_SIZE;
use corps_core::raster::PALETTE;
use corps_core::world::{World, CAP_SOLDIERS, G1};
use godot::classes::{RenderingServer, 
    image, multi_mesh, Image, ImageTexture, INode2D, MultiMesh, MultiMeshInstance2D, Node2D, QuadMesh, Shader,
    ShaderMaterial, ThemeDb,
};
use godot::global::HorizontalAlignment;
use godot::prelude::*;
use std::time::Instant;

struct CorpsExtension;

#[gdextension]
unsafe impl ExtensionLibrary for CorpsExtension {}

const TEX_W: usize = 1024;
const TEX_H: usize = CAP_SOLDIERS.div_ceil(TEX_W);
const LOD_AT: [f32; 2] = [0.3, 0.1]; // 이 배율 아래로 내려가면 한 단계씩 뭉침
const GRID_STEP: f32 = 500.0;
const LEVEL_COLORS: [Color; 3] = [
    Color::from_rgba(0.353, 0.784, 0.910, 1.0), // 백부장
    Color::from_rgba(0.478, 0.816, 0.416, 1.0), // 천부장
    Color::from_rgba(0.878, 0.478, 0.478, 1.0), // 만부장
];

fn pal(i: usize, a: f32) -> Color {
    let c = PALETTE[i % 6];
    Color::from_rgba(c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, a)
}

#[derive(GodotClass)]
#[class(base=Node2D)]
pub struct CorpsWorld {
    base: Base<Node2D>,
    w: World,
    selected: i32,
    show_debug: bool,
    // 카메라 (GDScript가 set_view 로 전달): cam = 화면 좌상단의 월드 좌표
    cam: Vector2,
    zoom: f32,
    view_size: Vector2,
    // GPU 렌더링 리소스
    inst: Option<Gd<MultiMeshInstance2D>>,
    mm: Option<Gd<MultiMesh>>,
    mat: Option<Gd<ShaderMaterial>>,
    img: Option<Gd<Image>>,
    tex: Option<Gd<ImageTexture>>,
    buf: Vec<f32>,
    sim_ms: f32,
    up_ms: f32,
}

#[godot_api]
impl INode2D for CorpsWorld {
    fn init(base: Base<Node2D>) -> Self {
        Self {
            base,
            w: World::new(1),
            selected: -1,
            show_debug: false,
            cam: Vector2::ZERO,
            zoom: 1.0,
            view_size: Vector2::new(1100.0, 700.0),
            inst: None,
            mm: None,
            mat: None,
            img: None,
            tex: None,
            buf: vec![0.0; TEX_W * TEX_H * 2],
            sim_ms: 0.0,
            up_ms: 0.0,
        }
    }

    fn ready(&mut self) {
        let mut quad = QuadMesh::new_gd();
        quad.set_size(Vector2::new(1.0, 1.0));

        let mut mm = MultiMesh::new_gd();
        mm.set_transform_format(multi_mesh::TransformFormat::TRANSFORM_2D);
        mm.set_mesh(&quad);
        mm.set_instance_count(CAP_SOLDIERS as i32);
        // 인스턴스 변환은 전부 항등 (실제 위치는 셰이더가 텍스처에서 읽음). 2D 변환 = 인스턴스당 8 float.
        let mut ident = PackedFloat32Array::new();
        ident.resize(CAP_SOLDIERS * 8);
        for (i, v) in ident.as_mut_slice().iter_mut().enumerate() {
            *v = if i % 8 == 0 || i % 8 == 5 { 1.0 } else { 0.0 };
        }
        mm.set_buffer(&ident);
        mm.set_visible_instance_count(0);

        let img = Image::create_empty(TEX_W as i32, TEX_H as i32, false, image::Format::RGF).expect("image");
        let tex = ImageTexture::create_from_image(&img).expect("texture");

        let shader: Gd<Shader> = load("res://shaders/soldiers.gdshader");
        let mut mat = ShaderMaterial::new_gd();
        mat.set_shader(&shader);
        mat.set_shader_parameter("pos_tex", &tex.to_variant());
        mat.set_shader_parameter("tex_w", &(TEX_W as i32).to_variant());

        let mut inst = MultiMeshInstance2D::new_alloc();
        inst.set_multimesh(&mm);
        inst.set_material(&mat);
        self.base_mut().add_child(&inst);
        // 병사 위치는 셰이더가 정하므로 Godot이 아는 영역(원점의 점)은 무의미 → 화면 밖으로 오판해 컬링하지 않게 가시 영역을 크게 지정
        RenderingServer::singleton()
            .canvas_item_set_custom_rect_ex(inst.get_canvas_item(), true)
            .rect(Rect2::new(Vector2::new(-1.0e7, -1.0e7), Vector2::new(2.0e7, 2.0e7)))
            .done();

        self.inst = Some(inst);
        self.mm = Some(mm);
        self.mat = Some(mat);
        self.img = Some(img);
        self.tex = Some(tex);
    }

    fn process(&mut self, delta: f64) {
        let t0 = Instant::now();
        self.w.update((delta as f32).min(0.05));
        let t1 = Instant::now();
        self.upload();
        self.sim_ms += (t1 - t0).as_secs_f32() * 1000.0 * 0.1 - self.sim_ms * 0.1;
        self.up_ms += t1.elapsed().as_secs_f32() * 1000.0 * 0.1 - self.up_ms * 0.1;
        self.base_mut().queue_redraw();
    }

    fn draw(&mut self) {
        self.draw_grid();
        match self.lod() {
            0 => {}
            l => self.draw_blobs(l),
        }
        if self.show_debug { self.draw_debug(); }
        if self.selected >= 0 { self.draw_selection(); }
    }
}

impl CorpsWorld {
    fn lod(&self) -> i32 {
        if self.zoom >= LOD_AT[0] { 0 } else if self.zoom >= LOD_AT[1] { 1 } else { 2 }
    }

    /// 병사 위치(소수 그대로)를 RGF 텍스처로 업로드. 덩어리(LOD) 보기에서는 병사를 숨기고 업로드도 생략.
    fn upload(&mut self) {
        let show = self.lod() == 0;
        let n = self.w.soldier_count();
        if let Some(inst) = self.inst.as_mut() { inst.set_visible(show); }
        if !show { return; }
        for i in 0..n {
            let (px, py) = if self.w.alive(i) { self.w.render_pos(i) } else { (1.0e9, 1.0e9) };   // 죽은 병사는 화면 밖으로
            self.buf[2 * i] = px;
            self.buf[2 * i + 1] = py;
        }
        let bytes: &[u8] = unsafe { std::slice::from_raw_parts(self.buf.as_ptr() as *const u8, self.buf.len() * 4) };
        let data = PackedByteArray::from(bytes);
        if let (Some(img), Some(tex), Some(mm), Some(mat)) =
            (self.img.as_mut(), self.tex.as_mut(), self.mm.as_mut(), self.mat.as_mut())
        {
            img.set_data(TEX_W as i32, TEX_H as i32, false, image::Format::RGF, &data);
            tex.update(&*img);
            mm.set_visible_instance_count(n as i32);
            // 병사 한 변 = 최소 1 화면 픽셀 (줌×1.2), 월드 단위로 환산
            let size_px = (self.zoom * 1.2).max(1.0);
            mat.set_shader_parameter("size_world", &(size_px / self.zoom).to_variant());
            mat.set_shader_parameter("sel_unit", &self.selected.to_variant());
        }
    }

    fn draw_grid(&mut self) {
        let col = Color::from_rgba8(0x19, 0x1f, 0x22, 255);
        let (x0, y0) = (self.cam.x, self.cam.y);
        let (x1, y1) = (x0 + self.view_size.x / self.zoom, y0 + self.view_size.y / self.zoom);
        let mut gx = (x0 / GRID_STEP).ceil() * GRID_STEP;
        while gx < x1 {
            self.base_mut().draw_line(Vector2::new(gx, y0), Vector2::new(gx, y1), col);
            gx += GRID_STEP;
        }
        let mut gy = (y0 / GRID_STEP).ceil() * GRID_STEP;
        while gy < y1 {
            self.base_mut().draw_line(Vector2::new(x0, gy), Vector2::new(x1, gy), col);
            gy += GRID_STEP;
        }
    }

    fn in_view(&self, x: f32, y: f32, r: f32) -> bool {
        x + r >= self.cam.x
            && y + r >= self.cam.y
            && x - r <= self.cam.x + self.view_size.x / self.zoom
            && y - r <= self.cam.y + self.view_size.y / self.zoom
    }

    /// LOD 덩어리: level 1 = 백부장 부대 단위, level 2 = 천부장 그룹 단위
    fn draw_blobs(&mut self, level: i32) {
        let b = self.w.blobs(level as u8, self.selected);
        let font = ThemeDb::singleton().get_fallback_font();
        let z = self.zoom;
        for k in b.chunks_exact(6) {
            let (x, y, r) = (k[0], k[1], k[2].max(2.0 / z));
            if !self.in_view(x, y, r) { continue; }
            let c = Vector2::new(x, y);
            let fill = pal(k[4] as usize, if level == 1 { 0.75 } else { 0.6 });
            let edge = if k[5] > 0.5 { Color::WHITE } else { Color::from_rgba(0.0, 0.0, 0.0, 0.55) };
            self.base_mut().draw_circle(c, r, fill);
            self.base_mut().draw_arc(c, r, 0.0, std::f32::consts::TAU, 32, edge);
            let px = r * z;
            if level == 2 && px > 16.0 {
                // 글자는 줌과 무관한 화면 크기로 (월드 변환을 1/zoom 으로 상쇄)
                let size = (px / 3.0).clamp(10.0, 26.0) as i32;
                let text = GString::from(format!("{}", (k[3] as usize) * UNIT_SIZE).as_str());
                self.base_mut().draw_set_transform_ex(c).rotation(0.0).scale(Vector2::splat(1.0 / z)).done();
                self.base_mut()
                    .draw_string_ex(font.as_ref(), Vector2::new(-60.0, size as f32 * 0.35), &text)
                    .alignment(HorizontalAlignment::CENTER)
                    .width(120.0)
                    .font_size(size)
                    .modulate(Color::from_rgba8(0x10, 0x14, 0x1a, 255))
                    .done();
                self.base_mut().draw_set_transform_ex(Vector2::ZERO).rotation(0.0).scale(Vector2::ONE).done();
            }
        }
    }

    /// 충돌 범위 (G 키): 청록=백부장 / 녹색=천부장 / 적색=만부장
    fn draw_debug(&mut self) {
        for li in 0..3 {
            for g in self.w.build_groups(li) {
                if !self.in_view(g.x, g.y, g.r) { continue; }
                self.base_mut().draw_arc(Vector2::new(g.x, g.y), g.r, 0.0, std::f32::consts::TAU, 48, LEVEL_COLORS[li]);
            }
        }
    }

    fn draw_selection(&mut self) {
        let u = &self.w.units[self.selected as usize];
        let (gx, gy) = self.w.goal(self.selected as usize);
        let u = &self.w.units[self.selected as usize];
        let (cx, cy, dx, dy, form) = (u.cx, u.cy, gx, gy, u.form);
        let r = self.w.forms[form].radius + 4.0;
        let col = Color::from_rgba8(0xf0, 0xd9, 0x8a, 255);
        self.base_mut().draw_rect_ex(Rect2::new(Vector2::new(cx - r, cy - r), Vector2::new(r * 2.0, r * 2.0)), col)
            .filled(false)
            .done();
        if (dx - cx).hypot(dy - cy) > 6.0 {
            self.base_mut().draw_line(Vector2::new(cx, cy), Vector2::new(dx, dy), col);
            let s = 3.0 / self.zoom;
            self.base_mut().draw_rect_ex(Rect2::new(Vector2::new(dx - s, dy - s), Vector2::new(s * 2.0, s * 2.0)), col)
                .filled(false)
                .done();
        }
    }
}

#[godot_api]
impl CorpsWorld {
    // ----- 카메라 (GDScript에서 매 프레임 호출) -----
    /// cam = 화면 좌상단의 월드 좌표, size = 화면 크기(px), zoom = 월드→화면 배율
    #[func]
    fn set_view(&mut self, cam: Vector2, size: Vector2, zoom: f32) {
        self.cam = cam;
        self.view_size = size;
        self.zoom = zoom;
        self.base_mut().set_position(-cam * zoom);
        self.base_mut().set_scale(Vector2::splat(zoom));
    }

    // ----- 병력 / 명령 -----
    #[func] fn spawn(&mut self, count: i64) { self.w.spawn(count.max(0) as usize); }
    #[func] fn reset(&mut self) { self.w.reset(); self.selected = -1; }
    #[func] fn soldier_count(&self) -> i64 { self.w.soldier_count() as i64 }
    #[func] fn unit_count(&self) -> i64 { self.w.units.len() as i64 }

    #[func]
    fn pick_unit(&self, x: f32, y: f32) -> i32 {
        self.w.pick_unit(x, y, self.zoom).map(|i| i as i32).unwrap_or(-1)
    }
    #[func]
    fn order_move(&mut self, ui: i64, x: f32, y: f32) {
        if (ui as usize) < self.w.units.len() { self.w.order_move(ui as usize, x, y); }
    }
    #[func]
    fn apply_formation(&mut self, ui: i64, form: i64) {
        if (ui as usize) < self.w.units.len() {
            let face = self.w.units[ui as usize].face;
            self.w.apply_formation(ui as usize, form.max(0) as usize, face);
        }
    }
    #[func] fn set_selected(&mut self, ui: i64) { self.selected = ui as i32; }
    #[func] fn unit_form(&self, ui: i64) -> i64 { self.w.units.get(ui as usize).map(|u| u.form as i64).unwrap_or(-1) }

    // ----- 토글 -----
    #[func] fn set_roam(&mut self, v: bool) { self.w.roam = v; }
    #[func] fn roam(&self) -> bool { self.w.roam }
    #[func] fn set_cohesion(&mut self, v: bool) { self.w.cohesion = v; }
    #[func] fn cohesion(&self) -> bool { self.w.cohesion }
    #[func] fn set_noise(&mut self, v: f32) { self.w.noise = v; }
    #[func] fn noise(&self) -> f32 { self.w.noise }
    #[func] fn set_time_scale(&mut self, v: f32) { self.w.time_scale = v; }
    #[func] fn set_show_debug(&mut self, v: bool) { self.show_debug = v; }
    #[func] fn show_debug(&self) -> bool { self.show_debug }

    // ----- 조회 -----
    #[func] fn lod_level(&self) -> i32 { self.lod() }
    #[func] fn sim_ms(&self) -> f32 { self.sim_ms }
    #[func] fn upload_ms(&self) -> f32 { self.up_ms }
    #[func] fn formation_count(&self) -> i64 { self.w.forms.len() as i64 }
    #[func] fn formation_radius(&self, k: i64) -> f32 { self.w.forms[k as usize].radius }
    #[func]
    fn formation_slots(&self, k: i64) -> PackedFloat32Array {
        self.w.forms[k as usize].slots.iter().flat_map(|s| *s).collect()
    }
    /// [cx, cy, dx, dy, form, face]
    #[func]
    fn unit_info(&self, ui: i64) -> PackedFloat32Array {
        match self.w.units.get(ui as usize) {
            Some(u) => { let (gx, gy) = self.w.goal(ui as usize); PackedFloat32Array::from(&[u.cx, u.cy, gx, gy, u.form as f32, u.face][..]) }
            None => PackedFloat32Array::new(),
        }
    }
    /// [x0, y0, x1, y1]
    #[func] fn bounds(&self) -> PackedFloat32Array { PackedFloat32Array::from(&self.w.bounds()[..]) }
    #[func] fn group_size(&self) -> i64 { G1 as i64 }
}
