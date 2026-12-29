#![forbid(unsafe_code)]
#![no_std]

pub extern "C" fn rust_kernel(mut x: i64, n: i64) -> i64 {
    let mut left = [0i64; 64];
    let mut right = [0i64; 64];
    let mut sum = 0i64;
    for _ in 0..n {
        for i in 0..64 {
            x = x.wrapping_mul(3).wrapping_add(i as i64);
            left[i] = x;
            x = x.wrapping_mul(5).wrapping_sub(i as i64);
            right[i] = x;
        }
        for row in 0..8 {
            for col in 0..8 {
                let mut cell = 0i64;
                for k in 0..8 {
                    cell = cell.wrapping_add(left[row * 8 + k].wrapping_mul(right[k * 8 + col]));
                }
                sum = sum.wrapping_add(cell.wrapping_mul((row * 8 + col + 1) as i64));
            }
        }
    }
    sum
}
