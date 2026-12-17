#ifndef _AIRLIB_MATH_H
#define _AIRLIB_MATH_H
#define HUGE_VAL (__builtin_huge_val())
#define INFINITY (__builtin_inff())
#define NAN (__builtin_nanf(""))
#define M_PI 3.14159265358979323846
#define M_E 2.7182818284590452354
#define M_LN2 0.69314718055994530942
#define M_SQRT2 1.41421356237309504880
#define isnan(x) __builtin_isnan(x)
#define isinf(x) __builtin_isinf_sign(x)
#define isfinite(x) __builtin_isfinite(x)
#define signbit(x) __builtin_signbit(x)
#define fpclassify(x) __builtin_fpclassify(0, 1, 4, 3, 2, (x))
#define FP_NAN 0
#define FP_INFINITE 1
#define FP_ZERO 2
#define FP_SUBNORMAL 3
#define FP_NORMAL 4
double sqrt(double);
float sqrtf(float);
double fabs(double);
float fabsf(float);
double copysign(double, double);
float copysignf(float, float);
double floor(double);
float floorf(float);
double ceil(double);
float ceilf(float);
double trunc(double);
float truncf(float);
double round(double);
float roundf(float);
double rint(double);
double nearbyint(double);
long lround(double);
long long llround(double);
long lrint(double);
double fmod(double, double);
float fmodf(float, float);
double remainder(double, double);
double fmin(double, double);
double fmax(double, double);
float fminf(float, float);
float fmaxf(float, float);
double fdim(double, double);
double fma(double, double, double);
double nextafter(double, double);
double nan(const char *);
double ldexp(double, int);
double scalbn(double, int);
double frexp(double, int *);
double modf(double, double *);
double exp(double);
float expf(float);
double exp2(double);
double expm1(double);
double log(double);
float logf(float);
double log2(double);
float log2f(float);
double log10(double);
float log10f(float);
double log1p(double);
double logb(double);
int ilogb(double);
double pow(double, double);
float powf(float, float);
double cbrt(double);
double hypot(double, double);
float hypotf(float, float);
double sin(double);
float sinf(float);
double cos(double);
float cosf(float);
double tan(double);
float tanf(float);
void sincos(double, double *, double *);
double asin(double);
float asinf(float);
double acos(double);
float acosf(float);
double atan(double);
float atanf(float);
double atan2(double, double);
float atan2f(float, float);
double sinh(double);
float sinhf(float);
double cosh(double);
float coshf(float);
double tanh(double);
float tanhf(float);
double asinh(double);
double acosh(double);
double atanh(double);
double lgamma(double);
double tgamma(double);
double erf(double);
double erfc(double);
double significand(double);
double scalb(double, double);
#endif
