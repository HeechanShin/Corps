//! Corps 시뮬레이션 코어. 렌더링/입력/UI를 전혀 모르는 순수 로직.
//! 플랫폼(웹 wasm, 네이티브, Godot gdext)은 이 크레이트 위에 얇은 셸만 얹는다.
pub mod collide;
pub mod command;
pub mod combat;
pub mod formation;
pub mod raster;
pub mod pack;
pub mod path;
pub mod rng;
pub mod roe;
pub mod tactics;
pub mod target;
pub mod terrain;
pub mod world;

#[cfg(feature = "wasm")]
pub mod wasm;
