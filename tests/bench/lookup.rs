#![forbid(unsafe_code)]
#![no_std]

pub extern "C" fn rust_kernel(mut x: i64, n: i64) -> i64 {
    let mut a = [0i64; 128];
    for (i, item) in a.iter_mut().enumerate() {
        *item = (i / 4) as i64 - 16;
    }
    let mut total = 0i64;
    for i in 0..n {
        x = x.wrapping_mul(3).wrapping_add(i);
        let key = x % 19;
        let (mut lo, mut hi) = (0, a.len());
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            // This object links into a C harness without Rust panic support.
            // A failed midpoint check must fail the independent checksum.
            let Some(&value) = a.get(mid) else { return i64::MIN };
            if value < key {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        total = total.wrapping_mul(3).wrapping_add(2 * lo as i64);
        if lo < a.len() && a[lo] == key {
            total = total.wrapping_add(1);
        }
    }
    total
}
