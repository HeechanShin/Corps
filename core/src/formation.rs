use crate::rng::Rng;
use std::f32::consts::TAU;

pub const UNIT_SIZE: usize = 100;
pub const FORM_COUNT: usize = 6;
pub const FORM_NAMES: [&str; FORM_COUNT] = ["횡대", "종대", "방진", "쐐기", "원진", "산개"];
pub const FORM_SQUARE: usize = 2;
const SP: f32 = 2.2; // 병사 간격

pub struct Formation {
    /// 로컬 좌표 (앞쪽 = -y), 정확히 UNIT_SIZE개
    pub slots: Vec<[f32; 2]>,
    pub radius: f32,
}

fn line() -> Vec<[f32; 2]> {
    let mut o = Vec::new();
    for r in 0..2 { for i in 0..50 { o.push([(i as f32 - 24.5) * SP, r as f32 * SP]); } }
    o
}
fn column() -> Vec<[f32; 2]> {
    let mut o = Vec::new();
    for r in 0..25 { for i in 0..4 { o.push([(i as f32 - 1.5) * SP, r as f32 * SP]); } }
    o
}
fn square() -> Vec<[f32; 2]> {
    let mut o = Vec::new();
    for r in 0..10 { for i in 0..10 { o.push([(i as f32 - 4.5) * SP, (r as f32 - 4.5) * SP]); } }
    o
}
fn wedge() -> Vec<[f32; 2]> {
    let mut o = Vec::new();
    let mut r = 0usize;
    while o.len() < UNIT_SIZE {
        let mut i = 0;
        while i <= r && o.len() < UNIT_SIZE {
            o.push([(i as f32 - r as f32 / 2.0) * SP * 1.2, r as f32 * SP * 0.9]);
            i += 1;
        }
        r += 1;
    }
    o
}
fn circle() -> Vec<[f32; 2]> {
    let mut o = vec![[0.0, 0.0]];
    let mut ring = 1usize;
    while o.len() < UNIT_SIZE {
        let n = ((ring as f32 * 6.4).round() as usize).min(UNIT_SIZE - o.len());
        for i in 0..n {
            let a = i as f32 / n as f32 * TAU;
            o.push([a.cos() * ring as f32 * SP, a.sin() * ring as f32 * SP]);
        }
        ring += 1;
    }
    o
}
fn scatter() -> Vec<[f32; 2]> {
    let mut r = Rng::new(7);
    (0..UNIT_SIZE).map(|_| {
        let a = r.f32() * TAU;
        let d = r.f32().sqrt() * 14.0 * SP;
        [a.cos() * d, a.sin() * d]
    }).collect()
}

pub fn formations() -> Vec<Formation> {
    [line(), column(), square(), wedge(), circle(), scatter()]
        .into_iter()
        .map(|slots| {
            debug_assert_eq!(slots.len(), UNIT_SIZE);
            let radius = slots.iter().map(|s| s[0].hypot(s[1])).fold(0.0, f32::max) + 3.0;
            Formation { slots, radius }
        })
        .collect()
}
