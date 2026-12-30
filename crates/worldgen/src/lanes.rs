//! Four numbers at a time, for the kernels generation leans on (`noise`, a river's nearest
//! point in `water::channel`): vectors every processor the game runs on has. On ARM these are
//! NEON's own; on x86-64 they are SSE2's, which is part of it, under NEON's names, so each
//! kernel is written once and gives the same bits on both. (Until 30 December x86 had none,
//! and worked out every noise a point at a time: 3D noise took twice as long.)

/// Whether this processor has the vectors: the kernels run on these and nothing else.
pub const HAVE: bool = cfg!(any(target_arch = "aarch64", target_arch = "x86_64"));

#[cfg(target_arch = "aarch64")]
pub use std::arch::aarch64::*;

#[cfg(target_arch = "x86_64")]
#[allow(non_camel_case_types, clippy::missing_safety_doc)]
mod x86 {
    use std::arch::x86_64::*;

    pub type float32x4_t = __m128;
    pub type int32x4_t = __m128i;
    pub type uint32x4_t = __m128i;

    /// NEON's name for an operation, and SSE2's.
    macro_rules! same {
        ($($name:ident($($arg:ident: $ty:ty),*) -> $out:ty = $body:expr;)*) => {
            // SAFETY: SSE2 is part of every x86-64 processor.
            $(#[inline(always)] pub fn $name($($arg: $ty),*) -> $out { #[allow(unused_unsafe)] unsafe { $body } })*
        };
    }

    /// Four floats from memory.
    ///
    /// # Safety
    /// `p` must point to four floats.
    #[inline(always)]
    pub unsafe fn vld1q_f32(p: *const f32) -> float32x4_t {
        // SAFETY: as the caller promises.
        unsafe { _mm_loadu_ps(p) }
    }

    /// # Safety
    /// `p` must point to room for four floats.
    #[inline(always)]
    pub unsafe fn vst1q_f32(p: *mut f32, v: float32x4_t) {
        // SAFETY: as the caller promises.
        unsafe { _mm_storeu_ps(p, v) }
    }

    /// # Safety
    /// `p` must point to four integers.
    #[inline(always)]
    pub unsafe fn vld1q_s32(p: *const i32) -> int32x4_t {
        // SAFETY: as the caller promises.
        unsafe { _mm_loadu_si128(p.cast()) }
    }

    /// # Safety
    /// `p` must point to room for four integers.
    #[inline(always)]
    pub unsafe fn vst1q_s32(p: *mut i32, v: int32x4_t) {
        // SAFETY: as the caller promises.
        unsafe { _mm_storeu_si128(p.cast(), v) }
    }

    same! {
        vdupq_n_f32(v: f32) -> float32x4_t = _mm_set1_ps(v);
        vdupq_n_s32(v: i32) -> int32x4_t = _mm_set1_epi32(v);
        vdupq_n_u32(v: u32) -> uint32x4_t = _mm_set1_epi32(v as i32);
        vaddq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t = _mm_add_ps(a, b);
        vsubq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t = _mm_sub_ps(a, b);
        vmulq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t = _mm_mul_ps(a, b);
        vdivq_f32(a: float32x4_t, b: float32x4_t) -> float32x4_t = _mm_div_ps(a, b);
        vsqrtq_f32(a: float32x4_t) -> float32x4_t = _mm_sqrt_ps(a);
        vabsq_f32(a: float32x4_t) -> float32x4_t = _mm_andnot_ps(_mm_set1_ps(-0.0), a);
        vnegq_f32(a: float32x4_t) -> float32x4_t = _mm_xor_ps(_mm_set1_ps(-0.0), a);
        vaddq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t = _mm_add_epi32(a, b);
        vsubq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t = _mm_sub_epi32(a, b);
        vnegq_s32(a: int32x4_t) -> int32x4_t = _mm_sub_epi32(_mm_setzero_si128(), a);
        veorq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t = _mm_xor_si128(a, b);
        vandq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t = _mm_and_si128(a, b);
        vorrq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t = _mm_or_si128(a, b);
        vandq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t = _mm_and_si128(a, b);
        vorrq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t = _mm_or_si128(a, b);
        // a and not b, as NEON's bit clear has it.
        vbicq_u32(a: uint32x4_t, b: uint32x4_t) -> uint32x4_t = _mm_andnot_si128(b, a);
        vmvnq_u32(a: uint32x4_t) -> uint32x4_t = _mm_xor_si128(a, _mm_set1_epi32(-1));
        vreinterpretq_s32_u32(a: uint32x4_t) -> int32x4_t = a;
        // Towards nought, as both do: the kernels stay far inside what an integer holds,
        // past which NEON alone would hold at the end.
        vcvtq_s32_f32(a: float32x4_t) -> int32x4_t = _mm_cvttps_epi32(a);
        vcvtq_f32_s32(a: int32x4_t) -> float32x4_t = _mm_cvtepi32_ps(a);
        vcltq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t = _mm_castps_si128(_mm_cmplt_ps(a, b));
        vcleq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t = _mm_castps_si128(_mm_cmple_ps(a, b));
        vcgtq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t = _mm_castps_si128(_mm_cmpgt_ps(a, b));
        vcgeq_f32(a: float32x4_t, b: float32x4_t) -> uint32x4_t = _mm_castps_si128(_mm_cmpge_ps(a, b));
    }

    // One instruction each on processors since 2008, and three and seven with SSE2 alone.
    #[cfg(target_feature = "sse4.1")]
    same! {
        vbslq_s32(mask: uint32x4_t, a: int32x4_t, b: int32x4_t) -> int32x4_t = _mm_blendv_epi8(b, a, mask);
        vbslq_f32(mask: uint32x4_t, a: float32x4_t, b: float32x4_t) -> float32x4_t = _mm_blendv_ps(b, a, _mm_castsi128_ps(mask));
        vmulq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t = _mm_mullo_epi32(a, b);
    }
    #[cfg(not(target_feature = "sse4.1"))]
    same! {
        // The bits of `a` where the mask's are set, else `b`'s.
        vbslq_s32(mask: uint32x4_t, a: int32x4_t, b: int32x4_t) -> int32x4_t = _mm_or_si128(_mm_and_si128(mask, a), _mm_andnot_si128(mask, b));
        vbslq_f32(mask: uint32x4_t, a: float32x4_t, b: float32x4_t) -> float32x4_t = {
            let mask = _mm_castsi128_ps(mask);
            _mm_or_ps(_mm_and_ps(mask, a), _mm_andnot_ps(mask, b))
        };
        // The low half of each product: SSE2 multiplies two pairs at a time.
        vmulq_s32(a: int32x4_t, b: int32x4_t) -> int32x4_t = {
            let even = _mm_mul_epu32(a, b);
            let odd = _mm_mul_epu32(_mm_srli_epi64::<32>(a), _mm_srli_epi64::<32>(b));
            _mm_unpacklo_epi32(_mm_shuffle_epi32::<0b1000>(even), _mm_shuffle_epi32::<0b1000>(odd))
        };
    }

    /// Shifted right, the sign filling in.
    #[inline(always)]
    pub fn vshrq_n_s32<const N: i32>(a: int32x4_t) -> int32x4_t {
        // SAFETY: SSE2 is part of every x86-64 processor.
        unsafe { _mm_srai_epi32::<N>(a) }
    }
}

#[cfg(target_arch = "x86_64")]
pub use x86::*;
