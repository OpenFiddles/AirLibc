//! libm: double-precision math in pure Rust (no C, no external crate).

use core::arch::asm;

const PI: f64 = 3.14159265358979323846264338327950288;
const HALF_PI: f64 = 1.57079632679489661923132169163975144;
const QUARTER_PI: f64 = 0.785398163397448309615660845819875721;
const LN2: f64 = 0.693147180559945309417232121458176568;
const INV_LN2: f64 = 1.442695040888963407359924681001892137;
const TWO_OVER_PI: f64 = 0.636619772367581343075535053490057448;
const SQRT_HALF: f64 = 0.707106781186547524400844362104849039;

#[inline(always)]
fn sqrt_raw(x: f64) -> f64 {
    let r: f64;
    unsafe {
        asm!("sqrtsd {0}, {1}", out(xmm_reg) r, in(xmm_reg) x, options(pure, nomem, nostack));
    }
    r
}

#[inline(always)]
fn bits(x: f64) -> u64 {
    x.to_bits()
}
#[inline(always)]
fn from_bits(b: u64) -> f64 {
    f64::from_bits(b)
}

#[no_mangle]
pub extern "C" fn sqrt(x: f64) -> f64 {
    sqrt_raw(x)
}
#[no_mangle]
pub extern "C" fn sqrtf(x: f32) -> f32 {
    sqrt_raw(x as f64) as f32
}
#[no_mangle]
pub extern "C" fn fabs(x: f64) -> f64 {
    from_bits(bits(x) & !(1u64 << 63))
}
#[no_mangle]
pub extern "C" fn fabsf(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & !(1u32 << 31))
}
#[no_mangle]
pub extern "C" fn copysign(x: f64, y: f64) -> f64 {
    from_bits((bits(x) & !(1u64 << 63)) | (bits(y) & (1u64 << 63)))
}
#[no_mangle]
pub extern "C" fn copysignf(x: f32, y: f32) -> f32 {
    f32::from_bits((x.to_bits() & !(1u32 << 31)) | (y.to_bits() & (1u32 << 31)))
}
#[no_mangle]
pub extern "C" fn trunc(x: f64) -> f64 {
    let b = bits(x);
    let exp = ((b >> 52) & 0x7ff) as i32 - 1023;
    if exp < 0 {
        return from_bits(b & (1u64 << 63));
    }
    if exp >= 52 {
        return x;
    }
    let mask = (1u64 << (52 - exp)) - 1;
    from_bits(b & !mask)
}
#[no_mangle]
pub extern "C" fn truncf(x: f32) -> f32 {
    trunc(x as f64) as f32
}
#[no_mangle]
pub extern "C" fn floor(x: f64) -> f64 {
    let t = trunc(x);
    if x < 0.0 && t != x {
        t - 1.0
    } else {
        t
    }
}
#[no_mangle]
pub extern "C" fn floorf(x: f32) -> f32 {
    floor(x as f64) as f32
}
#[no_mangle]
pub extern "C" fn ceil(x: f64) -> f64 {
    let t = trunc(x);
    if x > 0.0 && t != x {
        t + 1.0
    } else {
        t
    }
}
#[no_mangle]
pub extern "C" fn ceilf(x: f32) -> f32 {
    ceil(x as f64) as f32
}
#[no_mangle]
pub extern "C" fn round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    if x >= 0.0 {
        floor(x + 0.5)
    } else {
        ceil(x - 0.5)
    }
}
#[no_mangle]
pub extern "C" fn roundf(x: f32) -> f32 {
    round(x as f64) as f32
}
#[no_mangle]
pub extern "C" fn rint(x: f64) -> f64 {
    // round to nearest even
    if !x.is_finite() {
        return x;
    }
    let f = floor(x);
    let diff = x - f;
    if diff > 0.5 {
        f + 1.0
    } else if diff < 0.5 {
        f
    } else if (f as i64) % 2 != 0 {
        f + 1.0
    } else {
        f
    }
}
#[no_mangle]
pub extern "C" fn nearbyint(x: f64) -> f64 {
    rint(x)
}
#[no_mangle]
pub extern "C" fn lround(x: f64) -> i64 {
    round(x) as i64
}
#[no_mangle]
pub extern "C" fn llround(x: f64) -> i64 {
    round(x) as i64
}
#[no_mangle]
pub extern "C" fn lrint(x: f64) -> i64 {
    rint(x) as i64
}

#[no_mangle]
pub extern "C" fn ldexp(x: f64, n: i32) -> f64 {
    scalbn(x, n)
}
#[no_mangle]
pub extern "C" fn scalbn(x: f64, n: i32) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    let mut y = x;
    let mut n = n;
    if n > 1023 {
        y *= from_bits(0x7fe0000000000000);
        n -= 1023;
        if n > 1023 {
            y *= from_bits(0x7fe0000000000000);
            n -= 1023;
            if n > 1023 {
                n = 1023;
            }
        }
    } else if n < -1022 {
        y *= from_bits(0x0010000000000000) * from_bits(0x4340000000000000); // 2^-1022 * 2^53
        n += 1022 - 53;
        if n < -1022 {
            y *= from_bits(0x0010000000000000) * from_bits(0x4340000000000000);
            n += 1022 - 53;
            if n < -1022 {
                n = -1022;
            }
        }
    }
    y * from_bits(((n + 1023) as u64) << 52)
}
#[no_mangle]
pub extern "C" fn frexp(x: f64, exp: *mut i32) -> f64 {
    let b = bits(x);
    let mut e = ((b >> 52) & 0x7ff) as i32;
    let sign = b & (1u64 << 63);
    unsafe {
        if e == 0 {
            if x == 0.0 {
                *exp = 0;
                return x;
            }
            // subnormal: normalize
            let y = x * from_bits((1023 + 54) as u64) as f64;
            let yb = bits(y);
            e = ((yb >> 52) & 0x7ff) as i32;
            *exp = e - 1023 - 54 + 1;
            let m = sign | (yb & 0x000f_ffff_ffff_ffff) | ((1023 - 1) as u64) << 52;
            let _ = m;
            return from_bits((yb & !(0x7ffu64 << 52)) | (1022u64 << 52));
        }
        if e == 0x7ff {
            *exp = 0;
            return x;
        }
        *exp = e - 1022;
        from_bits((b & !(0x7ffu64 << 52)) | (1022u64 << 52))
    }
}
#[no_mangle]
pub extern "C" fn modf(x: f64, iptr: *mut f64) -> f64 {
    unsafe {
        if x.is_infinite() {
            *iptr = x;
            return 0.0;
        }
        if x.is_nan() {
            *iptr = x;
            return x;
        }
        let i = trunc(x);
        *iptr = i;
        x - i
    }
}
#[no_mangle]
pub extern "C" fn fmod(x: f64, y: f64) -> f64 {
    if y == 0.0 || x.is_nan() || y.is_nan() || x.is_infinite() {
        return f64::NAN;
    }
    if y.is_infinite() || x == 0.0 {
        return x;
    }
    let q = trunc(x / y);
    let r = x - q * y;
    r
}
#[no_mangle]
pub extern "C" fn fmodf(x: f32, y: f32) -> f32 {
    fmod(x as f64, y as f64) as f32
}
#[no_mangle]
pub extern "C" fn remainder(x: f64, y: f64) -> f64 {
    if y == 0.0 {
        return f64::NAN;
    }
    x - rint(x / y) * y
}
#[no_mangle]
pub extern "C" fn fmin(x: f64, y: f64) -> f64 {
    if x.is_nan() {
        y
    } else if y.is_nan() {
        x
    } else if x < y {
        x
    } else {
        y
    }
}
#[no_mangle]
pub extern "C" fn fmax(x: f64, y: f64) -> f64 {
    if x.is_nan() {
        y
    } else if y.is_nan() {
        x
    } else if x > y {
        x
    } else {
        y
    }
}
#[no_mangle]
pub extern "C" fn fminf(x: f32, y: f32) -> f32 {
    fmin(x as f64, y as f64) as f32
}
#[no_mangle]
pub extern "C" fn fmaxf(x: f32, y: f32) -> f32 {
    fmax(x as f64, y as f64) as f32
}
#[no_mangle]
pub extern "C" fn fdim(x: f64, y: f64) -> f64 {
    if x > y { x - y } else { 0.0 }
}
#[no_mangle]
pub extern "C" fn fma(x: f64, y: f64, z: f64) -> f64 {
    x * y + z
}
#[no_mangle]
pub extern "C" fn nextafter(x: f64, y: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    if x == y {
        return y;
    }
    let mut b = bits(x);
    if x == 0.0 {
        return if y > 0.0 { from_bits(1) } else { from_bits(1 | (1 << 63)) };
    }
    if (x < y) == (x > 0.0) {
        b += 1;
    } else {
        b -= 1;
    }
    from_bits(b)
}
#[no_mangle]
pub extern "C" fn nan(_tag: *const u8) -> f64 {
    f64::NAN
}

#[no_mangle]
pub extern "C" fn exp(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x > 709.782712893384 {
        return f64::INFINITY;
    }
    if x < -745.1332191019411 {
        return 0.0;
    }
    let k = round(x * INV_LN2);
    let r = x - k * LN2;
    // Taylor series on |r| <= ln2/2
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut i = 1;
    while i <= 16 {
        term *= r / i as f64;
        sum += term;
        i += 1;
    }
    scalbn(sum, k as i32)
}
#[no_mangle]
pub extern "C" fn log(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    if x.is_infinite() {
        return f64::INFINITY;
    }
    let b = bits(x);
    let mut e = ((b >> 52) & 0x7ff) as i32 - 1023;
    let mut m = from_bits((b & !(0x7ffu64 << 52)) | (1023u64 << 52));
    if m > 1.4142135623730951 {
        m *= 0.5;
        e += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut sum = 0.0;
    let mut term = t;
    let mut k = 1;
    while k <= 31 {
        sum += term / (k as f64);
        term *= t2;
        k += 2;
    }
    let lnm = 2.0 * sum;
    (e as f64) * LN2 + lnm
}
#[no_mangle]
pub extern "C" fn exp2(x: f64) -> f64 {
    exp(x * LN2)
}
#[no_mangle]
pub extern "C" fn expm1(x: f64) -> f64 {
    if fabs(x) < 1e-5 {
        x + x * x / 2.0 + x * x * x / 6.0
    } else {
        exp(x) - 1.0
    }
}
#[no_mangle]
pub extern "C" fn log2(x: f64) -> f64 {
    log(x) * INV_LN2
}
#[no_mangle]
pub extern "C" fn log10(x: f64) -> f64 {
    log(x) * 0.434294481903251827651128918916605082
}
#[no_mangle]
pub extern "C" fn log1p(x: f64) -> f64 {
    if fabs(x) < 1e-4 {
        x - x * x / 2.0 + x * x * x / 3.0 - x * x * x * x / 4.0
    } else {
        log(1.0 + x)
    }
}
#[no_mangle]
pub extern "C" fn logb(x: f64) -> f64 {
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    if !x.is_finite() {
        return fabs(x);
    }
    let mut e = 0i32;
    let _ = frexp(x, &mut e);
    (e - 1) as f64
}
#[no_mangle]
pub extern "C" fn ilogb(x: f64) -> i32 {
    if x == 0.0 {
        return i32::MIN;
    }
    if !x.is_finite() {
        return i32::MAX;
    }
    let mut e = 0i32;
    let _ = frexp(x, &mut e);
    e - 1
}

pub fn pow_impl(x: f64, y: f64) -> f64 {
    if y == 0.0 {
        return 1.0;
    }
    if x == 1.0 || (x.is_nan() && y == 0.0) {
        return 1.0;
    }
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    if x == 0.0 {
        return if y > 0.0 { 0.0 } else { f64::INFINITY };
    }
    // integer exponent: exact repeated squaring (handles negative base)
    if y == trunc(y) && fabs(y) < 1e9 {
        let neg = x < 0.0;
        let mut n = fabs(y) as u64;
        let mut base = fabs(x);
        let mut acc = 1.0f64;
        while n > 0 {
            if n & 1 != 0 {
                acc *= base;
            }
            base *= base;
            n >>= 1;
        }
        if neg && ((y as i64) & 1) != 0 {
            acc = -acc;
        }
        return if y < 0.0 { 1.0 / acc } else { acc };
    }
    if x < 0.0 {
        return f64::NAN;
    }
    exp(y * log(x))
}
#[no_mangle]
pub extern "C" fn pow(x: f64, y: f64) -> f64 {
    pow_impl(x, y)
}
#[no_mangle]
pub extern "C" fn powf(x: f32, y: f32) -> f32 {
    pow_impl(x as f64, y as f64) as f32
}
#[no_mangle]
pub extern "C" fn cbrt(x: f64) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    let neg = x < 0.0;
    let a = fabs(x);
    let mut y = exp(log(a) / 3.0);
    // Newton refine
    let mut i = 0;
    while i < 3 {
        y = (2.0 * y + a / (y * y)) / 3.0;
        i += 1;
    }
    if neg { -y } else { y }
}
#[no_mangle]
pub extern "C" fn hypot(x: f64, y: f64) -> f64 {
    let a = fabs(x);
    let b = fabs(y);
    let (hi, lo) = if a > b { (a, b) } else { (b, a) };
    if hi.is_infinite() {
        return f64::INFINITY;
    }
    if hi == 0.0 {
        return 0.0;
    }
    let r = lo / hi;
    hi * sqrt_raw(1.0 + r * r)
}
#[no_mangle]
pub extern "C" fn hypotf(x: f32, y: f32) -> f32 {
    hypot(x as f64, y as f64) as f32
}

fn sin_cos_core(x: f64) -> (f64, f64) {
    // Cody-Waite reduction to [-pi/4, pi/4]
    let n = round(x * TWO_OVER_PI);
    let pio2_hi = 1.57079632673412561417e+00;
    let pio2_lo = 6.07710050650619224932e-11;
    let pio2_lo2 = 2.02226624879595063154e-21;
    let r = (x - n * pio2_hi) - n * pio2_lo - n * pio2_lo2;
    let r2 = r * r;
    let mut s = r;
    let mut term = r;
    let mut k = 1;
    while k <= 7 {
        term *= -r2 / (((2 * k) as f64) * ((2 * k + 1) as f64));
        s += term;
        k += 1;
    }
    let mut c = 1.0;
    let mut cterm = 1.0;
    let mut j = 1;
    while j <= 7 {
        cterm *= -r2 / (((2 * j - 1) as f64) * ((2 * j) as f64));
        c += cterm;
        j += 1;
    }
    let q = (n as i64) & 3;
    match q {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}
#[no_mangle]
pub extern "C" fn sin(x: f64) -> f64 {
    if !x.is_finite() {
        return f64::NAN;
    }
    sin_cos_core(x).0
}
#[no_mangle]
pub extern "C" fn cos(x: f64) -> f64 {
    if !x.is_finite() {
        return f64::NAN;
    }
    sin_cos_core(x).1
}
#[no_mangle]
pub extern "C" fn sincos(x: f64, s: *mut f64, c: *mut f64) {
    let (sv, cv) = sin_cos_core(x);
    unsafe {
        *s = sv;
        *c = cv;
    }
}
#[no_mangle]
pub extern "C" fn tan(x: f64) -> f64 {
    let (s, c) = sin_cos_core(x);
    s / c
}
#[no_mangle]
pub extern "C" fn sinf(x: f32) -> f32 {
    sin(x as f64) as f32
}
#[no_mangle]
pub extern "C" fn cosf(x: f32) -> f32 {
    cos(x as f64) as f32
}
#[no_mangle]
pub extern "C" fn tanf(x: f32) -> f32 {
    tan(x as f64) as f32
}
pub fn atan_impl(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    let neg = x < 0.0;
    let a = fabs(x);
    let inv = a > 1.0;
    let t0 = if inv { 1.0 / a } else { a };
    // reduce with atan(u) = pi/4 + atan((u-1)/(u+1)) if u > tan(pi/8)
    let (mut t, offset) = if t0 > 0.41421356237309503 {
        ((t0 - 1.0) / (t0 + 1.0), QUARTER_PI)
    } else {
        (t0, 0.0)
    };
    let t2 = t * t;
    let mut sum = 0.0;
    let mut term = t;
    let mut k = 0;
    while k < 30 {
        sum += term / ((2 * k + 1) as f64);
        term *= -t2;
        k += 1;
    }
    let mut r = offset + sum;
    if inv {
        r = HALF_PI - r;
    }
    if neg { -r } else { r }
}
#[no_mangle]
pub extern "C" fn atan(x: f64) -> f64 {
    atan_impl(x)
}
#[no_mangle]
pub extern "C" fn atan2(y: f64, x: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    if x > 0.0 {
        atan_impl(y / x)
    } else if x < 0.0 {
        if y >= 0.0 {
            atan_impl(y / x) + PI
        } else {
            atan_impl(y / x) - PI
        }
    } else if y > 0.0 {
        HALF_PI
    } else if y < 0.0 {
        -HALF_PI
    } else {
        0.0
    }
}
#[no_mangle]
pub extern "C" fn atanf(x: f32) -> f32 {
    atan_impl(x as f64) as f32
}
#[no_mangle]
pub extern "C" fn atan2f(y: f32, x: f32) -> f32 {
    atan2(y as f64, x as f64) as f32
}
#[no_mangle]
pub extern "C" fn asin(x: f64) -> f64 {
    if x > 1.0 || x < -1.0 || x.is_nan() {
        return f64::NAN;
    }
    if x == 1.0 {
        return HALF_PI;
    }
    if x == -1.0 {
        return -HALF_PI;
    }
    atan2(x, sqrt_raw(1.0 - x * x))
}
#[no_mangle]
pub extern "C" fn acos(x: f64) -> f64 {
    if x > 1.0 || x < -1.0 || x.is_nan() {
        return f64::NAN;
    }
    HALF_PI - asin(x)
}
#[no_mangle]
pub extern "C" fn asinf(x: f32) -> f32 {
    asin(x as f64) as f32
}
#[no_mangle]
pub extern "C" fn acosf(x: f32) -> f32 {
    acos(x as f64) as f32
}
#[no_mangle]
pub extern "C" fn sinh(x: f64) -> f64 {
    let e = exp(x);
    (e - 1.0 / e) * 0.5
}
#[no_mangle]
pub extern "C" fn cosh(x: f64) -> f64 {
    let e = exp(x);
    (e + 1.0 / e) * 0.5
}
#[no_mangle]
pub extern "C" fn tanh(x: f64) -> f64 {
    if x > 20.0 {
        return 1.0;
    }
    if x < -20.0 {
        return -1.0;
    }
    let e = exp(2.0 * x);
    (e - 1.0) / (e + 1.0)
}
#[no_mangle]
pub extern "C" fn asinh(x: f64) -> f64 {
    if x.is_infinite() {
        return x;
    }
    let s = if x < 0.0 { -1.0 } else { 1.0 };
    s * log(fabs(x) + sqrt_raw(x * x + 1.0))
}
#[no_mangle]
pub extern "C" fn acosh(x: f64) -> f64 {
    log(x + sqrt_raw(x * x - 1.0))
}
#[no_mangle]
pub extern "C" fn atanh(x: f64) -> f64 {
    0.5 * log((1.0 + x) / (1.0 - x))
}
#[no_mangle]
pub extern "C" fn expf(x: f32) -> f32 {
    exp(x as f64) as f32
}
#[no_mangle]
pub extern "C" fn logf(x: f32) -> f32 {
    log(x as f64) as f32
}
#[no_mangle]
pub extern "C" fn log2f(x: f32) -> f32 {
    log2(x as f64) as f32
}
#[no_mangle]
pub extern "C" fn log10f(x: f32) -> f32 {
    log10(x as f64) as f32
}
#[no_mangle]
pub extern "C" fn sinhf(x: f32) -> f32 {
    sinh(x as f64) as f32
}
#[no_mangle]
pub extern "C" fn coshf(x: f32) -> f32 {
    cosh(x as f64) as f32
}
#[no_mangle]
pub extern "C" fn tanhf(x: f32) -> f32 {
    tanh(x as f64) as f32
}
#[no_mangle]
pub extern "C" fn lgamma(x: f64) -> f64 {
    lgamma_impl(x)
}
fn lgamma_impl(x: f64) -> f64 {
    // Lanczos approximation
    if x < 0.5 {
        let pi = PI;
        let g = lgamma_impl(1.0 - x);
        log(pi / fabs(sin(pi * x))) - g
    } else {
        let x = x - 1.0;
        let g = 7.0f64;
        let c = [
            0.99999999999980993,
            676.5203681218851,
            -1259.1392167224028,
            771.32342877765313,
            -176.61502916214059,
            12.507343278686905,
            -0.13857109526572012,
            9.9843695780195716e-6,
            1.5056327351493116e-7,
        ];
        let mut a = c[0];
        let t = x + g + 0.5;
        let mut i = 1;
        while i < 9 {
            a += c[i] / (x + i as f64);
            i += 1;
        }
        0.5 * log(2.0 * PI) + (x + 0.5) * log(t) - t + log(a)
    }
}
#[no_mangle]
pub extern "C" fn tgamma(x: f64) -> f64 {
    if x == 0.0 {
        return f64::INFINITY;
    }
    if x < -170.0 && x == trunc(x) {
        return f64::NAN;
    }
    let mut g = lgamma_impl(x);
    if x < 0.5 && (x - trunc(x)) < 0.0 {
        // reflection keeps sign
        let r = exp(g);
        let _ = &mut g;
        return r;
    }
    exp(g)
}
#[no_mangle]
pub extern "C" fn erf(x: f64) -> f64 {
    // Abramowitz-Stegun 7.1.26
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let x = fabs(x);
    let t = 1.0 / (1.0 + 0.3275911 * x);
    let y = 1.0
        - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592)
            * t
            * exp(-x * x);
    sign * y
}
#[no_mangle]
pub extern "C" fn erfc(x: f64) -> f64 {
    1.0 - erf(x)
}
#[no_mangle]
pub extern "C" fn remquo(_x: f64, _y: f64, q: *mut i32) -> f64 {
    unsafe {
        *q = 0;
    }
    0.0
}
#[no_mangle]
pub extern "C" fn significand(x: f64) -> f64 {
    let mut e = 0i32;
    let m = frexp(x, &mut e);
    m * 2.0
}
#[no_mangle]
pub extern "C" fn scalb(x: f64, n: f64) -> f64 {
    scalbn(x, n as i32)
}
#[no_mangle]
pub extern "C" fn j0(_x: f64) -> f64 {
    0.0
}
#[no_mangle]
pub extern "C" fn j1(_x: f64) -> f64 {
    0.0
}
#[no_mangle]
pub extern "C" fn y0(_x: f64) -> f64 {
    0.0
}
#[no_mangle]
pub extern "C" fn y1(_x: f64) -> f64 {
    0.0
}
