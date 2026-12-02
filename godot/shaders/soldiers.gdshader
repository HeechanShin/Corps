shader_type canvas_item;
// 병사 30만 명을 MultiMesh 인스턴스 하나씩으로 그린다.
// 위치는 코어(Rust)가 매 프레임 올려 주는 RGF 텍스처(texel = 병사 1명의 x,y)에서 읽으므로
// 소수 좌표가 그대로 GPU에 전달된다 (정수로 버리지 않음).
uniform sampler2D pos_tex : filter_nearest;
uniform int tex_w = 1024;
uniform float size_world = 1.0;   // 병사 한 변 길이(월드 단위) = 화면 픽셀 수 / 줌
uniform int sel_unit = -1;
const vec3 PAL[6] = vec3[6](
	vec3(255.0, 160.0, 74.0) / 255.0, vec3(232.0, 200.0, 90.0) / 255.0, vec3(106.0, 208.0, 122.0) / 255.0,
	vec3(74.0, 176.0, 208.0) / 255.0, vec3(122.0, 122.0, 224.0) / 255.0, vec3(232.0, 138.0, 200.0) / 255.0);
varying flat vec3 c;

void vertex() {
	int id = INSTANCE_ID;
	vec2 p = texelFetch(pos_tex, ivec2(id % tex_w, id / tex_w), 0).rg;
	VERTEX = p + VERTEX * size_world;
	int unit = id / 100;
	c = (unit == sel_unit) ? vec3(1.0) : PAL[(unit / 10) % 6];
}

void fragment() {
	COLOR = vec4(c, 1.0);
}
