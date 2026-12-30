#![forbid(unsafe_code)]

pub extern "C" fn rust_kernel(mut x: i64, n: i64) -> i64 {
    let mut src = vec![0i64; 512];
    let mut dst = vec![0i64; 512];
    for j in (0..512).step_by(2) {
        src[j] = x.wrapping_add(j as i64);
    }
    let mut total = 0i64;
    for i in 0..n {
        let left = (x % 257).unsigned_abs() as usize;
        let width = ((x / 257) % 257).unsigned_abs() as usize;
        let right = (i % 257) as usize;
        if width != 0 {
            dst[right..right + width].copy_from_slice(&src[left..left + width]);
        }
        total = total
            .wrapping_mul(3)
            .wrapping_add(dst[right + 127])
            .wrapping_add(width as i64);
        x = x.wrapping_mul(3).wrapping_add(i);
    }
    for &v in &dst {
        total = total.wrapping_mul(3).wrapping_add(v);
    }
    total
}
