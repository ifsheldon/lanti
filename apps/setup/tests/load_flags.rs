//! Security (H-2): the setup is run from the Downloads folder, where a planted DLL named as one
//! it imports (d2d1, dwmapi, dwrite, VCRUNTIME140: not KnownDLLs) would load before System32's.
//! Its load configuration says to look in System32 only (/DEPENDENTLOADFLAG:0x800).
#![cfg(windows)]

#[test]
fn the_setup_loads_its_dlls_from_system32_only() {
    let d = std::fs::read(env!(concat!("CARGO_BIN_EXE_", env!("CARGO_PKG_NAME")))).unwrap();
    let u16_at = |o: usize| u16::from_le_bytes([d[o], d[o + 1]]) as usize;
    let u32_at = |o: usize| u32::from_le_bytes(d[o..o + 4].try_into().unwrap()) as usize;
    let pe = u32_at(0x3C);
    let opt = pe + 24;
    assert_eq!(u16_at(opt), 0x20B, "a PE32+ image");
    let sections = opt + u16_at(pe + 20);
    let offset = |rva: usize| {
        (0..u16_at(pe + 6)).map(|i| sections + 40 * i).find_map(|s| {
            let (va, size, raw) = (u32_at(s + 12), u32_at(s + 8).max(u32_at(s + 16)), u32_at(s + 20));
            (va..va + size).contains(&rva).then(|| rva - va + raw)
        })
    };
    // The load configuration directory (10); its DependentLoadFlags at 78.
    let config = offset(u32_at(opt + 112 + 8 * 10)).expect("a load configuration");
    assert_eq!(u16_at(config + 78), 0x800, "DependentLoadFlags: LOAD_LIBRARY_SEARCH_SYSTEM32");
}
