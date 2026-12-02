//! Shim libc++: kode C++ Skia (dibangun dengan libc++ NDK baru) memanggil
//! `std::__ndk1::__hash_memory(const void*, size_t)`, tetapi libc++.so bawaan Android 13
//! belum punya fungsi itu -> dlopen gagal. Kita definisikan sendiri di sini sehingga
//! terselesaikan saat link, tanpa bergantung pada versi libc++ perangkat.
//! Nilai hash hanya dipakai di dalam proses (unordered_map dsb.), jadi algoritmenya bebas.

#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn _ZNSt6__ndk113__hash_memoryEPKvm(ptr: *const u8, len: usize) -> usize {
    // FNV-1a 64-bit
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    if !ptr.is_null() {
        let s = core::slice::from_raw_parts(ptr, len);
        for &b in s {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h as usize
}
