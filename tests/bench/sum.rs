#![forbid(unsafe_code)]
#![no_std]

pub extern "C" fn rust_kernel(values: &[i64; 4096]) -> i64 {
    values.iter().copied().fold(0, i64::wrapping_add)
}
