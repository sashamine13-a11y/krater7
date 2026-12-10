//! Детерминированный ГПСЧ (xorshift64*) и вспомогательная математика.
//! Никаких внешних крейтов: важна полная воспроизводимость мира по сиду.

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Rng(pub u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.max(1))
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// [0, 1)
    pub fn f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// [a, b)
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f32()
    }

    /// Целое [a, b] включительно.
    pub fn range_i(&mut self, a: i64, b: i64) -> i64 {
        if b <= a {
            return a;
        }
        a + (self.next_u64() % ((b - a + 1) as u64)) as i64
    }

    /// true с вероятностью p
    pub fn chance(&mut self, p: f32) -> bool {
        self.f32() < p
    }
}

/// Смешивание координат решётки -> [0,1) для value noise.
pub fn hash2(i: i64, j: i64, seed: u64) -> f32 {
    let mut h = (i as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (j as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ seed;
    h ^= h >> 30;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 31;
    (h >> 40) as f32 / (1u64 << 24) as f32
}

/// Гладкий ступенчатый переход (smoothstep).
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Билинейный value noise на решётке.
pub fn vnoise(x: f32, z: f32, seed: u64) -> f32 {
    let xi = x.floor() as i64;
    let zi = z.floor() as i64;
    let fx = x - x.floor();
    let fz = z - z.floor();
    let ux = smooth(fx);
    let uz = smooth(fz);
    let v00 = hash2(xi, zi, seed);
    let v10 = hash2(xi + 1, zi, seed);
    let v01 = hash2(xi, zi + 1, seed);
    let v11 = hash2(xi + 1, zi + 1, seed);
    let a = v00 + (v10 - v00) * ux;
    let b = v01 + (v11 - v01) * ux;
    a + (b - a) * uz
}

// ---------- Мини-векторы (ядро не зависит от bevy) ----------

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct V2 {
    pub x: f32,
    pub z: f32,
}

impl V2 {
    pub fn new(x: f32, z: f32) -> Self {
        V2 { x, z }
    }
    pub fn len(&self) -> f32 {
        (self.x * self.x + self.z * self.z).sqrt()
    }
    pub fn dist(&self, o: &V2) -> f32 {
        (*self - *o).len()
    }
    pub fn norm(&self) -> V2 {
        let l = self.len();
        if l < 1e-6 {
            V2::default()
        } else {
            V2 {
                x: self.x / l,
                z: self.z / l,
            }
        }
    }
    pub fn dot(&self, o: V2) -> f32 {
        self.x * o.x + self.z * o.z
    }
}

impl core::ops::Add for V2 {
    type Output = V2;
    fn add(self, o: V2) -> V2 {
        V2 {
            x: self.x + o.x,
            z: self.z + o.z,
        }
    }
}
impl core::ops::Sub for V2 {
    type Output = V2;
    fn sub(self, o: V2) -> V2 {
        V2 {
            x: self.x - o.x,
            z: self.z - o.z,
        }
    }
}
impl core::ops::Mul<f32> for V2 {
    type Output = V2;
    fn mul(self, s: f32) -> V2 {
        V2 {
            x: self.x * s,
            z: self.z * s,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl V3 {
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        V3 { x, y, z }
    }
    pub fn norm(&self) -> V3 {
        let l = (self.x * self.x + self.y * self.y + self.z * self.z).sqrt();
        if l < 1e-6 {
            V3::default()
        } else {
            V3 {
                x: self.x / l,
                y: self.y / l,
                z: self.z / l,
            }
        }
    }
    pub fn dot(&self, o: V3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn xz(&self) -> V2 {
        V2 {
            x: self.x,
            z: self.z,
        }
    }
}

impl core::ops::Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        V3 {
            x: self.x + o.x,
            y: self.y + o.y,
            z: self.z + o.z,
        }
    }
}
impl core::ops::Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        V3 {
            x: self.x - o.x,
            y: self.y - o.y,
            z: self.z - o.z,
        }
    }
}
impl core::ops::Mul<f32> for V3 {
    type Output = V3;
    fn mul(self, s: f32) -> V3 {
        V3 {
            x: self.x * s,
            y: self.y * s,
            z: self.z * s,
        }
    }
}
