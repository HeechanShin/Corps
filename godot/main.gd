extends Node
## 얇은 셸: UI·입력만 담당한다. 시뮬레이션/렌더링은 전부 Rust(CorpsWorld, corps-core)에 있다.
## 실행 인자: -- --selftest=<출력폴더>  (자동 점검: 스크린샷 + 로그 후 종료)

const FORM_NAMES := ["횡대", "종대", "방진", "쐐기", "원진", "산개"]
const LOD_NAMES := ["백 단위 보기: 병사 개별 표시", "천 단위 보기: 백명 부대 단위", "만 단위 보기: 천명 그룹 단위"]
const GOLD := Color("8a6a32")
const TEXT := Color("e8d9a8")

var world
var cam := Vector2.ZERO
var zoom := 1.0
var selected := -1
var drag := {}
var time_scale := 1.0
var hud: Label
var menu: PanelContainer
var menu_buttons: Array = []
var roam_btn: Button
var speed_btn: Button
var hud_t := 0.0

func _ready() -> void:
	RenderingServer.set_default_clear_color(Color8(0x12, 0x17, 0x1a))
	world = ClassDB.instantiate("CorpsWorld")
	add_child(world)
	world.spawn(40)
	_build_ui()
	_fit_camera()
	var args := _user_args()
	if args.has("selftest"):
		_selftest(args["selftest"])

func _user_args() -> Dictionary:
	var d := {}
	for a in OS.get_cmdline_user_args():
		if a.begins_with("--"):
			var kv := a.substr(2).split("=", true, 1)
			d[kv[0]] = kv[1] if kv.size() > 1 else true
	return d

# ---------- 카메라 ----------
func _screen_size() -> Vector2:
	return get_viewport().get_visible_rect().size

func _fit_camera() -> void:
	var b: PackedFloat32Array = world.bounds()
	var w := b[2] - b[0] + 200.0
	var h := b[3] - b[1] + 200.0
	var s := _screen_size()
	zoom = clampf(minf(s.x / w, s.y / h), 0.02, 3.0)
	cam = Vector2((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0) - s / 2.0 / zoom

func _to_world(p: Vector2) -> Vector2:
	return p / zoom + cam

func _zoom_at(p: Vector2, f: float) -> void:
	var wp := _to_world(p)
	zoom = clampf(zoom * f, 0.02, 16.0)
	cam = wp - p / zoom

func _process(delta: float) -> void:
	world.set_view(cam, _screen_size(), zoom)
	hud_t += delta
	if hud_t > 0.25:
		hud_t = 0.0
		_update_hud()

# ---------- 입력 ----------
func _unhandled_input(e: InputEvent) -> void:
	if e is InputEventMouseButton:
		match e.button_index:
			MOUSE_BUTTON_LEFT:
				if e.pressed:
					drag = {"pos": e.position, "cam": cam, "moved": false}
				elif not drag.is_empty():
					if not drag["moved"]:
						_click(e.position)
					drag = {}
			MOUSE_BUTTON_WHEEL_UP:
				if e.pressed: _zoom_at(e.position, 1.15)
			MOUSE_BUTTON_WHEEL_DOWN:
				if e.pressed: _zoom_at(e.position, 1.0 / 1.15)
	elif e is InputEventMouseMotion and not drag.is_empty():
		var d: Vector2 = e.position - drag["pos"]
		if d.length() > 5.0: drag["moved"] = true
		if drag["moved"]: cam = drag["cam"] - d / zoom
	elif e is InputEventKey and e.pressed and not e.echo:
		match e.keycode:
			KEY_SPACE: _toggle_roam()
			KEY_C: world.set_cohesion(not world.cohesion())
			KEY_G: world.set_show_debug(not world.show_debug())
			KEY_N: world.set_noise(0.0 if world.noise() > 0.0 else 1.0)
			KEY_ESCAPE: _select(-1)

func _click(p: Vector2) -> void:
	var wp := _to_world(p)
	var hit: int = world.pick_unit(wp.x, wp.y)
	if hit >= 0:
		_select(hit)
		_show_menu(p)
	elif selected >= 0 and not menu.visible:
		world.order_move(selected, wp.x, wp.y)
	else:
		menu.hide()

func _select(i: int) -> void:
	selected = i
	world.set_selected(i)
	if i < 0: menu.hide()

func _toggle_roam() -> void:
	world.set_roam(not world.roam())
	roam_btn.text = "자유 이동: " + ("ON" if world.roam() else "OFF")

# ---------- UI ----------
func _style(bg: Color, border: Color, bw := 2) -> StyleBoxFlat:
	var s := StyleBoxFlat.new()
	s.bg_color = bg
	s.border_color = border
	s.set_border_width_all(bw)
	s.set_content_margin_all(6)
	return s

func _make_button(text: String) -> Button:
	var b := Button.new()
	b.text = text
	b.add_theme_stylebox_override("normal", _style(Color("2a3038"), GOLD))
	b.add_theme_stylebox_override("hover", _style(Color("3a4350"), GOLD))
	b.add_theme_stylebox_override("pressed", _style(Color("1b2027"), Color("f0d98a")))
	b.add_theme_color_override("font_color", TEXT)
	b.add_theme_color_override("font_hover_color", Color.WHITE)
	b.focus_mode = Control.FOCUS_NONE
	return b

func _build_ui() -> void:
	var layer := CanvasLayer.new()
	add_child(layer)
	var root := Control.new()
	root.set_anchors_preset(Control.PRESET_FULL_RECT)
	root.mouse_filter = Control.MOUSE_FILTER_IGNORE
	# 한글 글꼴: 시스템 글꼴 목록 (모바일/배포 시에는 한글 글꼴 파일을 프로젝트에 포함할 것)
	var font := SystemFont.new()
	font.font_names = PackedStringArray(["Noto Sans CJK KR", "Malgun Gothic", "Apple SD Gothic Neo", "NanumGothic", "WenQuanYi Zen Hei", "Noto Sans KR"])
	var theme := Theme.new()
	theme.default_font = font
	theme.default_font_size = 14
	root.theme = theme
	layer.add_child(root)

	hud = Label.new()
	hud.position = Vector2(8, 8)
	hud.mouse_filter = Control.MOUSE_FILTER_IGNORE
	hud.add_theme_color_override("font_color", TEXT)
	hud.add_theme_stylebox_override("normal", _style(Color(0.07, 0.08, 0.1, 0.8), GOLD))
	root.add_child(hud)

	var tools := HBoxContainer.new()
	tools.set_anchors_preset(Control.PRESET_TOP_RIGHT)
	tools.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	tools.position = Vector2(-8, 8)
	tools.add_theme_constant_override("separation", 6)
	root.add_child(tools)
	roam_btn = _make_button("자유 이동: ON")
	roam_btn.pressed.connect(_toggle_roam)
	speed_btn = _make_button("배속 ×1")
	speed_btn.pressed.connect(func():
		time_scale = 1.0 if time_scale >= 8.0 else time_scale * 2.0
		world.set_time_scale(time_scale)
		speed_btn.text = "배속 ×%d" % int(time_scale))
	var fit_btn := _make_button("전체 보기")
	fit_btn.pressed.connect(_fit_camera)
	var add_btn := _make_button("+ 1000명 (10부대)")
	add_btn.pressed.connect(func(): world.spawn(10))
	var add10_btn := _make_button("+ 1만 명")
	add10_btn.pressed.connect(func(): world.spawn(100))
	var reset_btn := _make_button("초기화")
	reset_btn.pressed.connect(func():
		world.reset()
		world.spawn(40)
		_select(-1)
		_fit_camera())
	for b in [roam_btn, speed_btn, fit_btn, add_btn, add10_btn, reset_btn]:
		tools.add_child(b)

	var help := Label.new()
	help.text = "부대(100명) 클릭 → 진형 선택 · 선택 후 빈 땅 클릭 → 이동 · 드래그: 화면 이동 · 스페이스: 자유 이동 · 휠: 줌 · G: 충돌 범위 · C: 응집력 · N: 속도 노이즈"
	help.add_theme_color_override("font_color", Color("b9a972"))
	help.add_theme_font_size_override("font_size", 12)
	help.set_anchors_preset(Control.PRESET_BOTTOM_LEFT)
	help.grow_vertical = Control.GROW_DIRECTION_BEGIN
	help.position = Vector2(8, -8)
	help.mouse_filter = Control.MOUSE_FILTER_IGNORE
	root.add_child(help)

	_build_menu(root)

func _preview_texture(k: int) -> ImageTexture:
	var img := Image.create_empty(24, 24, false, Image.FORMAT_RGBA8)
	var slots: PackedFloat32Array = world.formation_slots(k)
	var sc: float = 10.0 / world.formation_radius(k)
	for i in range(0, slots.size(), 2):
		var x := int(round(12.0 + slots[i] * sc))
		var y := int(round(12.0 + slots[i + 1] * sc))
		if x >= 0 and x < 24 and y >= 0 and y < 24:
			img.set_pixel(x, y, TEXT)
	img.resize(48, 48, Image.INTERPOLATE_NEAREST)
	return ImageTexture.create_from_image(img)

func _build_menu(root: Control) -> void:
	menu = PanelContainer.new()
	menu.visible = false
	menu.custom_minimum_size = Vector2(236, 0)
	menu.mouse_filter = Control.MOUSE_FILTER_STOP
	# Pixellab으로 만든 철제 프레임 패널을 9-slice 로 사용
	var sb := StyleBoxTexture.new()
	sb.texture = load("res://assets/panel.png")
	sb.set_texture_margin_all(40)
	sb.content_margin_left = 30
	sb.content_margin_right = 30
	sb.content_margin_top = 34
	sb.content_margin_bottom = 30
	menu.add_theme_stylebox_override("panel", sb)
	root.add_child(menu)
	var box := VBoxContainer.new()
	menu.add_child(box)
	var title := Label.new()
	title.text = "진형 선택"
	title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	title.add_theme_color_override("font_color", Color("f0d98a"))
	box.add_child(title)
	var grid := GridContainer.new()
	grid.columns = 2
	grid.add_theme_constant_override("h_separation", 6)
	grid.add_theme_constant_override("v_separation", 6)
	box.add_child(grid)
	for k in range(world.formation_count()):
		var b := _make_button(FORM_NAMES[k])
		b.icon = _preview_texture(k)
		b.icon_alignment = HORIZONTAL_ALIGNMENT_CENTER
		b.vertical_icon_alignment = VERTICAL_ALIGNMENT_TOP
		b.custom_minimum_size = Vector2(80, 84)
		b.pressed.connect(func():
			if selected >= 0:
				world.apply_formation(selected, k)
			menu.hide())
		grid.add_child(b)
		menu_buttons.append(b)

func _show_menu(p: Vector2) -> void:
	var form: int = world.unit_form(selected)
	for i in range(menu_buttons.size()):
		var b: Button = menu_buttons[i]
		b.add_theme_stylebox_override("normal", _style(Color("3a4350") if i == form else Color("2a3038"), Color("f0d98a") if i == form else GOLD))
	menu.show()
	var s := _screen_size()
	menu.reset_size()
	menu.position = Vector2(clampf(p.x + 24.0, 8.0, s.x - menu.size.x - 8.0), clampf(p.y - 60.0, 8.0, s.y - menu.size.y - 8.0))

func _update_hud() -> void:
	var t := "병력 %s명 · %d부대\nFPS %d · 배율 %.2fx · %s\n계산(Rust) %.1fms · 업로드 %.1fms\n응집력 %s (C) · 속도 노이즈 %s (N)" % [
		_commas(world.soldier_count()), world.unit_count(), Engine.get_frames_per_second(), zoom, LOD_NAMES[world.lod_level()],
		world.sim_ms(), world.upload_ms(), "ON" if world.cohesion() else "OFF", "ON" if world.noise() > 0.0 else "OFF"]
	if selected >= 0:
		t += "\n선택: %d번 부대 (%s)" % [selected + 1, FORM_NAMES[world.unit_form(selected)]]
	hud.text = t

func _commas(n: int) -> String:
	var s := str(n)
	var out := ""
	for i in range(s.length()):
		if i > 0 and (s.length() - i) % 3 == 0: out += ","
		out += s[i]
	return out

# ---------- 자동 점검 (--selftest=<폴더>) ----------
func _frames(n: int) -> void:
	for i in range(n): await get_tree().process_frame

func _shot(dir: String, name: String) -> void:
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png("%s/%s.png" % [dir, name])

func _selftest(dir: String) -> void:
	DirAccess.make_dir_recursive_absolute(dir)
	await _frames(20)
	world.set_roam(false)
	print("[selftest] soldiers=", world.soldier_count(), " units=", world.unit_count())
	await _shot(dir, "1_soldiers")
	# 클릭 → 메뉴 → 진형 → 이동 (실제 입력 경로와 같은 함수 사용)
	var info: PackedFloat32Array = world.unit_info(5)
	var sp := (Vector2(info[0], info[1]) - cam) * zoom
	_click(sp)
	await _frames(3)
	print("[selftest] selected=", selected, " menu_visible=", menu.visible)
	await _shot(dir, "2_menu")
	menu_buttons[3].pressed.emit()
	_click(sp + Vector2(250, 150))
	await _frames(240)
	print("[selftest] form=", FORM_NAMES[world.unit_form(selected)], " unit=", world.unit_info(selected))
	await _shot(dir, "3_moved")
	# 30만 명
	world.spawn(2960)
	world.set_roam(true)
	zoom = 0.5
	await _frames(90)
	print("[selftest] 300k: soldiers=", world.soldier_count(), " fps=", Engine.get_frames_per_second(), " sim=", world.sim_ms(), "ms upload=", world.upload_ms(), "ms")
	await _shot(dir, "4_300k")
	_fit_camera()
	zoom = 0.2
	await _frames(10)
	await _shot(dir, "5_lod_unit")
	zoom = 0.05
	await _frames(10)
	await _shot(dir, "6_lod_group")
	print("[selftest] done")
	get_tree().quit()
