# Corps — 병력 운용 (파일럿)

수십만 병사를 100명(백부장) / 1000명(천부장) / 1만 명(만부장) 계층으로 운용하는 게임 프로토타입.

## 구조
```
core/   Rust 시뮬레이션 코어 (플랫폼 무관: 병사 SoA 데이터, 진형, 계층 충돌, 응집력, 자유 이동, LOD 요약)
  src/world.rs      핵심 로직 + 테스트
  src/raster.rs     소프트웨어 래스터라이저 (배경·격자·병사 그리기, 플랫폼 무관)
  src/wasm.rs       웹용 wasm-bindgen 셸 (로직 없음, 코어/래스터 노출만)
  examples/bench.rs 네이티브 벤치
godot/  Godot 4 셸 (gdext): 병사 GPU 렌더링(소수 좌표 그대로) + UI·입력(GDScript)
  rust/src/lib.rs   CorpsWorld 노드: corps-core 호출, 병사 위치를 텍스처로 올려 MultiMesh로 그림
  shaders/          병사 셰이더 (위치 텍스처 읽기)
  main.gd           UI(Pixellab 패널)·카메라·입력
web/    웹 셸 (렌더링/입력/UI만)
  index.html        Rust 코어(wasm)를 호출하는 화면  ← 현재 버전
  index_js.html     이전 JS 단독 구현 (성능 비교용)
  pkg/              wasm 빌드 결과 (build.sh 로 생성, 커밋해 둠)
  assets/           Pixellab으로 만든 UI 이미지
```

## 실행
```
cd web && python3 -m http.server 8000     # → http://localhost:8000/index.html  (file:// 로는 wasm이 안 열림)
```

## 빌드 / 테스트
```
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.100
./build.sh                                          # core → web/pkg
cd core && cargo test --release                     # 코어 테스트
cd core && cargo run --release --example bench      # 병사 30만 명 네이티브 벤치
```

## GPU 프로토타입
`web/gpu_proto.html` : 병사 이동 계산을 WebGPU 컴퓨트로 옮긴 프로토타입. CPU(Rust→wasm) 결과와 비교하고 ms/스텝을 잰다 (PC·폰에서 열어 실제 GPU 속도 확인용).

## 조작
부대 클릭 → 진형 선택 · 선택 후 빈 땅 클릭 → 이동 · 드래그 이동 · 휠 줌 · Space 자유 이동 · G 충돌 범위 · C 응집력

## Godot 실행
```
./build_godot.sh                      # Rust 확장 빌드 → godot/bin
godot --path godot                    # Godot 4.4 (처음 한 번은 에디터로 열어 임포트하거나 `godot --headless --path godot --import`)
godot --path godot -- --selftest=/tmp/out   # 자동 점검: 스크린샷 + 로그
```
- 렌더러는 GL Compatibility (웹/모바일 호환). 한글은 시스템 글꼴을 쓰므로 모바일 배포 시 한글 글꼴 파일을 프로젝트에 포함할 것.
