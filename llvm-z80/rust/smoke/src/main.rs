#![no_std]
#![no_main]
use core::panic::PanicInfo;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! { loop {} }

extern "C" {
    fn bdos(func: u16, arg: u16) -> u16;
}

static mut BUF: [u8; 16] = [0; 16];

fn print_dollar(s: &[u8]) {
    unsafe { bdos(9, s.as_ptr() as u16); }
}

fn print_u32(mut v: u32) {
    unsafe {
        if v == 0 {
            BUF[0] = b'0'; BUF[1] = b'$';
            bdos(9, core::ptr::addr_of!(BUF) as u16);
            return;
        }
        let mut i = 15usize;
        BUF[i] = b'$';
        while v > 0 {
            i -= 1;
            BUF[i] = b'0' + (v % 10) as u8;
            v /= 10;
        }
        bdos(9, (core::ptr::addr_of!(BUF) as *const u8).add(i) as u16);
    }
}

fn fib(n: u32) -> u32 {
    let (mut a, mut b) = (0u32, 1u32);
    for _ in 0..n { let t = a + b; a = b; b = t; }
    a
}

#[no_mangle]
pub extern "C" fn rust_main() {
    print_dollar(b"Rust on Z80 via llvm-z80\r\n$");
    let mut sum = 0u32;
    for i in 1..=100u32 { sum += i * i; }
    print_dollar(b"sum i^2 1..100 = $");
    print_u32(sum);
    print_dollar(b"\r\nfib(20) = $");
    print_u32(fib(20));
    print_dollar(b"\r\n1000000/7 = $");
    print_u32(1_000_000 / 7);
    print_dollar(b" rem $");
    print_u32(1_000_000 % 7);
    print_dollar(b"\r\n$");
}
