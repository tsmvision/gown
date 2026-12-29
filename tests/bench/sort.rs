#![forbid(unsafe_code)]
#![no_std]

pub extern "C" fn rust_kernel(mut x: i64, n: i64) -> i64 {
    let mut a = [0i64; 32];
    let mut sum = 0i64;
    for _ in 0..n {
        for (i, item) in a.iter_mut().enumerate() {
            x = x.wrapping_mul(3).wrapping_add(i as i64);
            *item = x;
        }
        for i in 1..a.len() {
            let key = a[i];
            let mut j = i;
            while j > 0 && a[j - 1] > key {
                a[j] = a[j - 1];
                j -= 1;
            }
            a[j] = key;
        }
        for (i, item) in a.iter().enumerate() {
            sum = sum.wrapping_add(item.wrapping_mul(i as i64 + 1));
        }
    }
    sum
}
