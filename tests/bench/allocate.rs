#![forbid(unsafe_code)]

pub extern "C" fn rust_kernel(mut x: i64, n: i64) -> i64 {
    let mut total = 0i64;
    for i in 0..n {
        let mut values = vec![0i64; 128];
        x = x.wrapping_mul(3).wrapping_add(i);
        values[(x % 128).unsigned_abs() as usize] = x;
        total = total.wrapping_mul(3).wrapping_add(values[i as usize % 128]);
    }
    total
}
