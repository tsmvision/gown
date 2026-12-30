#![forbid(unsafe_code)]
#![no_std]

pub extern "C" fn rust_kernel(mut x: i64, n: i64) -> i64 {
    let mut hits = [0i64; 64];
    let mut total = 0i64;
    for i in 0..n {
        let index = x % 97;
        total = total.wrapping_mul(3);
        if index >= 0 && index < hits.len() as i64 && hits[index as usize] < 4096 {
            hits[index as usize] += 1;
            total = total.wrapping_add(hits[index as usize]);
        }
        x = x.wrapping_mul(3).wrapping_add(i);
    }
    total
}
