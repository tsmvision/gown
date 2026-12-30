#![forbid(unsafe_code)]
#![no_std]

#[repr(C)]
pub struct Packet {
    tag: u32,
    delta: i64,
    count: u32,
}

pub extern "C" fn rust_kernel(p: &Packet) -> i64 {
    let mixed = p.tag.wrapping_mul(3).wrapping_add(p.count);
    p.delta.wrapping_add(i64::from(mixed))
}
