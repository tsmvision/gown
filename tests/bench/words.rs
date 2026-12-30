#![forbid(unsafe_code)]

pub extern "C" fn rust_kernel(mut x: i64, n: i64) -> i64 {
    let mut packet = vec![0u8; 512];
    let mut total = 0i64;
    for i in 0..n {
        let pos = (x % 509).unsigned_abs() as usize;
        let at = (i % 509) as usize;
        let decoded = if i % 2 == 0 {
            packet[pos..pos + 4].copy_from_slice(&(x as u32).to_le_bytes());
            u32::from_be_bytes(packet[at..at + 4].try_into().unwrap())
        } else {
            packet[pos..pos + 4].copy_from_slice(&(x as u32).to_be_bytes());
            u32::from_le_bytes(packet[at..at + 4].try_into().unwrap())
        };
        total = total.wrapping_mul(3).wrapping_add(i64::from(decoded));
        x = x.wrapping_mul(3).wrapping_add(i);
    }
    for &byte in &packet {
        total = total.wrapping_mul(3).wrapping_add(i64::from(byte));
    }
    total
}
