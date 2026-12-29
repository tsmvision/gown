#![forbid(unsafe_code)]
#![no_std]

pub extern "C" fn rust_kernel(mut x: i64, n: i64) -> i64 {
    for i in 0..n {
        x = x.wrapping_mul(3).wrapping_add(i);
    }
    x
}
