#![forbid(unsafe_code)]
#![no_std]

const TEXT: &[u8] =
    "λac/λaλac/猫/λac/λab/한글/λac/λac/λa猫/λac/λac/λab/é/λac/λaλac/🙂/λa".as_bytes();
const PART: &[u8] = "λab".as_bytes();

fn find(start: usize) -> i64 {
    let bytes = TEXT.get(start..).unwrap_or_default();
    for (delta, window) in bytes.windows(PART.len()).enumerate() {
        if window.iter().zip(PART).all(|(a, b)| a == b) {
            return (start + delta) as i64;
        }
    }
    -1
}

pub extern "C" fn rust_kernel(mut x: i64, n: i64) -> i64 {
    let mut total = 0i64;
    for i in 0..n {
        x = x.wrapping_mul(3).wrapping_add(i);
        let start = (x % (TEXT.len() as i64 + 1)).unsigned_abs();
        total = total.wrapping_mul(3).wrapping_add(find(start as usize));
    }
    total
}
