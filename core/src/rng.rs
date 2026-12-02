/// 결정적 난수 (xorshift32). 플랫폼과 무관하게 같은 시드면 같은 결과.
#[derive(Clone)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self { Rng(seed.max(1)) }
    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13; x ^= x >> 17; x ^= x << 5;
        self.0 = x; x
    }
    /// [0, 1)
    pub fn f32(&mut self) -> f32 { (self.next_u32() >> 8) as f32 / 16_777_216.0 }
    pub fn range(&mut self, a: f32, b: f32) -> f32 { a + self.f32() * (b - a) }
    pub fn below(&mut self, n: usize) -> usize { ((self.f32() * n as f32) as usize).min(n - 1) }
}
