#!/usr/bin/env bash
# Godot 확장(Rust)을 빌드해 godot/bin 에 복사한다. (리눅스 기준. 다른 플랫폼은 해당 타깃으로 빌드)
set -euo pipefail
cd "$(dirname "$0")/godot/rust"
cargo build --release
mkdir -p ../bin
cp target/release/libcorps_godot.so ../bin/ 2>/dev/null || true
cp target/release/libcorps_godot.dylib ../bin/ 2>/dev/null || true
cp target/release/corps_godot.dll ../bin/ 2>/dev/null || true
echo "built: godot/bin  (실행: godot --path godot  /  처음엔 에디터에서 한 번 열어 임포트)"
