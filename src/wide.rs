use core::arch::x86_64::*;
use core::ops::*;

#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct F(pub __m512);
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct I(pub __m512i);
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct M(pub u16);

const RN: i32 = _MM_FROUND_TO_NEAREST_INT | _MM_FROUND_NO_EXC;

impl F {
    #[inline(always)]
    pub fn s(x: f32) -> F {
        unsafe { F(_mm512_set1_ps(x)) }
    }
    #[inline(always)]
    pub fn load(a: &[f32; 16]) -> F {
        unsafe { F(_mm512_loadu_ps(a.as_ptr())) }
    }
    #[inline(always)]
    pub fn arr(self) -> [f32; 16] {
        let mut a = [0f32; 16];
        unsafe { _mm512_storeu_ps(a.as_mut_ptr(), self.0) };
        a
    }
    #[inline(always)]
    pub fn from_fn(f: impl FnMut(usize) -> f32) -> F {
        F::load(&core::array::from_fn(f))
    }
    #[inline(always)]
    pub fn fma(self, b: F, c: F) -> F {
        unsafe { F(_mm512_fmadd_ps(self.0, b.0, c.0)) }
    }
    #[inline(always)]
    pub fn min(self, b: F) -> F {
        unsafe { F(_mm512_min_ps(self.0, b.0)) }
    }
    #[inline(always)]
    pub fn max(self, b: F) -> F {
        unsafe { F(_mm512_max_ps(self.0, b.0)) }
    }
    #[inline(always)]
    pub fn clamp(self, a: f32, b: f32) -> F {
        self.max(F::s(a)).min(F::s(b))
    }
    #[inline(always)]
    pub fn sat(self) -> F {
        self.clamp(0.0, 1.0)
    }
    #[inline(always)]
    pub fn abs(self) -> F {
        unsafe { F(_mm512_abs_ps(self.0)) }
    }
    #[inline(always)]
    pub fn floor(self) -> F {
        unsafe { F(_mm512_roundscale_ps::<{ _MM_FROUND_TO_NEG_INF | _MM_FROUND_NO_EXC }>(self.0)) }
    }
    #[inline(always)]
    pub fn round(self) -> F {
        unsafe { F(_mm512_roundscale_ps::<RN>(self.0)) }
    }
    #[inline(always)]
    pub fn fract(self) -> F {
        self - self.floor()
    }
    #[inline(always)]
    pub fn sqrt(self) -> F {
        unsafe { F(_mm512_sqrt_ps(self.max(F::s(0.0)).0)) }
    }
    #[inline(always)]
    pub fn rcp(self) -> F {
        F::s(1.0) / self
    }
    #[inline(always)]
    pub fn sq(self) -> F {
        self * self
    }
    #[inline(always)]
    pub fn lt(self, b: F) -> M {
        unsafe { M(_mm512_cmp_ps_mask::<_CMP_LT_OQ>(self.0, b.0)) }
    }
    #[inline(always)]
    pub fn le(self, b: F) -> M {
        unsafe { M(_mm512_cmp_ps_mask::<_CMP_LE_OQ>(self.0, b.0)) }
    }
    #[inline(always)]
    pub fn gt(self, b: F) -> M {
        b.lt(self)
    }
    #[inline(always)]
    pub fn ge(self, b: F) -> M {
        b.le(self)
    }
    #[inline(always)]
    pub fn to_i(self) -> I {
        unsafe { I(_mm512_cvttps_epi32(self.0)) }
    }
    #[inline(always)]
    pub fn mix(self, b: F, t: F) -> F {
        t.fma(b - self, self)
    }
    #[inline(always)]
    pub fn sstep(self, a: f32, b: f32) -> F {
        let t = ((self - F::s(a)) * F::s(1.0 / (b - a))).sat();
        t * t * (F::s(3.0) - F::s(2.0) * t)
    }
    #[inline(always)]
    pub fn exp(self) -> F {
        unsafe {
            let x = self.clamp(-87.0, 88.0);
            let n = (x * F::s(1.442_695)).round();
            let r = n.fma(F::s(-0.693_359_4), x);
            let r = n.fma(F::s(2.121_944_4e-4), r);
            let mut p = F::s(8.3333e-3);
            for c in [4.166_66e-2, 1.666_667e-1, 0.5, 1.0, 1.0] {
                p = p.fma(r, F::s(c));
            }
            F(_mm512_scalef_ps(p.0, n.0))
        }
    }
    #[inline(always)]
    pub fn ln(self) -> F {
        unsafe {
            let x = self.max(F::s(1e-30));
            let e = F(_mm512_getexp_ps(x.0));
            let m = F(_mm512_getmant_ps::<_MM_MANT_NORM_1_2, _MM_MANT_SIGN_SRC>(x.0));
            let k = m.gt(F::s(1.414_213_6));
            let m = k.sel(m * F::s(0.5), m);
            let e = k.sel(e + F::s(1.0), e);
            let z = (m - F::s(1.0)) / (m + F::s(1.0));
            let z2 = z * z;
            let mut p = F::s(2.0 / 9.0);
            for c in [2.0 / 7.0, 2.0 / 5.0, 2.0 / 3.0, 2.0] {
                p = p.fma(z2, F::s(c));
            }
            e.fma(F::s(core::f32::consts::LN_2), p * z)
        }
    }
    #[inline(always)]
    pub fn sin(self) -> F {
        let q = (self * F::s(core::f32::consts::FRAC_1_PI)).round();
        let r = q.fma(F::s(-3.140_625), self);
        let r = q.fma(F::s(-9.676_536e-4), r);
        let r2 = r * r;
        let mut p = F::s(2.718_311e-6);
        for c in [-1.984_126e-4, 8.333_333e-3, -1.666_666_7e-1] {
            p = p.fma(r2, F::s(c));
        }
        let v = (p * r2).fma(r, r);
        let odd = (q * F::s(0.5)).fract().gt(F::s(0.25));
        odd.sel(-v, v)
    }
    #[inline(always)]
    pub fn cos(self) -> F {
        (self + F::s(core::f32::consts::FRAC_PI_2)).sin()
    }
    #[inline(always)]
    pub fn atan2(self, x: F) -> F {
        let y = self;
        let (ax, ay) = (x.abs(), y.abs());
        let mn = ax.min(ay);
        let mx = ax.max(ay).max(F::s(1e-20));
        let a = mn / mx;
        let s = a * a;
        let mut r = F::s(-0.046_496_47);
        for c in [0.159_314_22, -0.327_622_76] {
            r = r.fma(s, F::s(c));
        }
        let r = (r * s).fma(a, a);
        let r = ay.gt(ax).sel(F::s(core::f32::consts::FRAC_PI_2) - r, r);
        let r = x.lt(F::s(0.0)).sel(F::s(core::f32::consts::PI) - r, r);
        y.lt(F::s(0.0)).sel(-r, r)
    }
    #[inline(always)]
    pub fn gather(t: &[f32], i: I) -> F {
        unsafe { F(_mm512_i32gather_ps::<4>(i.0, t.as_ptr() as *const _)) }
    }
    #[inline(always)]
    pub fn lut16(t: &[f32; 16], i: I) -> F {
        unsafe { F(_mm512_permutexvar_ps(i.0, _mm512_loadu_ps(t.as_ptr()))) }
    }
    #[inline(always)]
    pub fn sum(self) -> f32 {
        unsafe { _mm512_reduce_add_ps(self.0) }
    }
}

impl I {
    #[inline(always)]
    pub fn s(x: i32) -> I {
        unsafe { I(_mm512_set1_epi32(x)) }
    }
    #[inline(always)]
    pub fn load(a: &[i32; 16]) -> I {
        unsafe { I(_mm512_loadu_si512(a.as_ptr() as *const _)) }
    }
    #[inline(always)]
    pub fn arr(self) -> [i32; 16] {
        let mut a = [0i32; 16];
        unsafe { _mm512_storeu_si512(a.as_mut_ptr() as *mut _, self.0) };
        a
    }
    #[inline(always)]
    pub fn to_f(self) -> F {
        unsafe { F(_mm512_cvtepi32_ps(self.0)) }
    }
    #[inline(always)]
    pub fn min(self, b: I) -> I {
        unsafe { I(_mm512_min_epi32(self.0, b.0)) }
    }
    #[inline(always)]
    pub fn max(self, b: I) -> I {
        unsafe { I(_mm512_max_epi32(self.0, b.0)) }
    }
    #[inline(always)]
    pub fn lut16(t: &[i32; 16], i: I) -> I {
        unsafe { I(_mm512_permutexvar_epi32(i.0, _mm512_loadu_si512(t.as_ptr() as *const _))) }
    }
    #[inline(always)]
    pub fn gt(self, b: I) -> M {
        unsafe { M(_mm512_cmpgt_epi32_mask(self.0, b.0)) }
    }
    #[inline(always)]
    pub fn shr(self, n: u32) -> I {
        unsafe { I(_mm512_srlv_epi32(self.0, _mm512_set1_epi32(n as i32))) }
    }
    #[inline(always)]
    pub fn hash(self) -> I {
        let x = self * I::s(0x27d4_eb2du32 as i32);
        let x = x ^ x.shr(15);
        let x = x * I::s(0x85eb_ca77u32 as i32);
        x ^ x.shr(13)
    }
    #[inline(always)]
    pub fn unit(self) -> F {
        (self & I::s(0xff_ffff)).to_f() * F::s(1.0 / 16_777_216.0)
    }
}

impl M {
    pub const ALL: M = M(0xffff);
    pub const NONE: M = M(0);
    #[inline(always)]
    pub fn any(self) -> bool {
        self.0 != 0
    }
    #[inline(always)]
    pub fn sel(self, a: F, b: F) -> F {
        unsafe { F(_mm512_mask_blend_ps(self.0, b.0, a.0)) }
    }
    #[inline(always)]
    pub fn seli(self, a: I, b: I) -> I {
        unsafe { I(_mm512_mask_blend_epi32(self.0, b.0, a.0)) }
    }
    #[inline(always)]
    pub fn selv(self, a: V, b: V) -> V {
        V(self.sel(a.0, b.0), self.sel(a.1, b.1), self.sel(a.2, b.2))
    }
    #[inline(always)]
    pub fn on(self, i: usize) -> bool {
        self.0 >> i & 1 != 0
    }
}
impl BitAnd for M {
    type Output = M;
    #[inline(always)]
    fn bitand(self, b: M) -> M {
        M(self.0 & b.0)
    }
}
impl BitOr for M {
    type Output = M;
    #[inline(always)]
    fn bitor(self, b: M) -> M {
        M(self.0 | b.0)
    }
}
impl Not for M {
    type Output = M;
    #[inline(always)]
    fn not(self) -> M {
        M(!self.0)
    }
}

macro_rules! op {
    ($t:ident, $tr:ident, $f:ident, $i:ident) => {
        impl $tr for $t {
            type Output = $t;
            #[inline(always)]
            fn $f(self, b: $t) -> $t {
                unsafe { $t($i(self.0, b.0)) }
            }
        }
    };
}
op!(F, Add, add, _mm512_add_ps);
op!(F, Sub, sub, _mm512_sub_ps);
op!(F, Mul, mul, _mm512_mul_ps);
op!(F, Div, div, _mm512_div_ps);
op!(I, Add, add, _mm512_add_epi32);
op!(I, Sub, sub, _mm512_sub_epi32);
op!(I, Mul, mul, _mm512_mullo_epi32);
op!(I, BitAnd, bitand, _mm512_and_si512);
op!(I, BitXor, bitxor, _mm512_xor_si512);
impl Neg for F {
    type Output = F;
    #[inline(always)]
    fn neg(self) -> F {
        F::s(0.0) - self
    }
}

#[derive(Clone, Copy)]
pub struct V(pub F, pub F, pub F);
impl V {
    #[inline(always)]
    pub fn s(v: [f32; 3]) -> V {
        V(F::s(v[0]), F::s(v[1]), F::s(v[2]))
    }
    #[inline(always)]
    pub fn dot(self, b: V) -> F {
        self.0.fma(b.0, self.1.fma(b.1, self.2 * b.2))
    }
    #[inline(always)]
    pub fn len(self) -> F {
        self.dot(self).sqrt()
    }
    #[inline(always)]
    pub fn norm(self) -> V {
        self * self.dot(self).max(F::s(1e-20)).sqrt().rcp()
    }
    #[inline(always)]
    pub fn cross(self, b: V) -> V {
        V(self.1 * b.2 - self.2 * b.1, self.2 * b.0 - self.0 * b.2, self.0 * b.1 - self.1 * b.0)
    }
    #[inline(always)]
    pub fn mix(self, b: V, t: F) -> V {
        V(self.0.mix(b.0, t), self.1.mix(b.1, t), self.2.mix(b.2, t))
    }
    #[inline(always)]
    pub fn map(self, f: impl Fn(F) -> F) -> V {
        V(f(self.0), f(self.1), f(self.2))
    }
}
impl Add for V {
    type Output = V;
    #[inline(always)]
    fn add(self, b: V) -> V {
        V(self.0 + b.0, self.1 + b.1, self.2 + b.2)
    }
}
impl Sub for V {
    type Output = V;
    #[inline(always)]
    fn sub(self, b: V) -> V {
        V(self.0 - b.0, self.1 - b.1, self.2 - b.2)
    }
}
impl Mul<F> for V {
    type Output = V;
    #[inline(always)]
    fn mul(self, b: F) -> V {
        V(self.0 * b, self.1 * b, self.2 * b)
    }
}
impl Mul<V> for V {
    type Output = V;
    #[inline(always)]
    fn mul(self, b: V) -> V {
        V(self.0 * b.0, self.1 * b.1, self.2 * b.2)
    }
}

pub fn par<T: Send, R: Send>(items: Vec<T>, f: impl Fn(usize, T) -> R + Sync) -> Vec<R> {
    let n = items.len();
    let queue: Vec<std::sync::Mutex<Option<T>>> = items.into_iter().map(|x| std::sync::Mutex::new(Some(x))).collect();
    let out: Vec<std::sync::Mutex<Option<R>>> = (0..n).map(|_| std::sync::Mutex::new(None)).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map(|x| x.get()).unwrap_or(4);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if i >= n {
                        break;
                    }
                    let item = queue[i].lock().unwrap().take().unwrap();
                    *out[i].lock().unwrap() = Some(f(i, item));
                }
            });
        }
    });
    out.into_iter().map(|m| m.into_inner().unwrap().unwrap()).collect()
}

pub fn par_rows<T: Send>(buf: &mut [T], w: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    let rows: Vec<&mut [T]> = buf.chunks_mut(w).collect();
    par(rows, |y, r| f(y, r));
}

impl I {
    #[inline(always)]
    pub fn sar(self, n: u32) -> I {
        unsafe { I(_mm512_srav_epi32(self.0, _mm512_set1_epi32(n as i32))) }
    }
}
