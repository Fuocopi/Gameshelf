use std::env;
use std::fs;
use std::path::PathBuf;

struct IcoParsed<'a> {
    images: Vec<&'a [u8]>,
    group_data: Vec<u8>,
}

fn parse_ico(ico: &[u8]) -> Result<IcoParsed<'_>, String> {
    if ico.len() < 6 {
        return Err("ICO file too small".to_string());
    }
    let reserved = u16::from_le_bytes([ico[0], ico[1]]);
    let ico_type = u16::from_le_bytes([ico[2], ico[3]]);
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    if reserved != 0 || ico_type != 1 || count == 0 {
        return Err("Invalid ICO header".to_string());
    }
    let dir_end = 6 + count * 16;
    if ico.len() < dir_end {
        return Err("Truncated ICO directory".to_string());
    }

    let mut images = Vec::with_capacity(count);
    let mut group_data = Vec::with_capacity(6 + count * 14);
    group_data.extend_from_slice(&ico[0..6]);

    for i in 0..count {
        let off = 6 + i * 16;
        let entry = &ico[off..off + 16];
        let bytes_in_res = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
        let image_offset = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
        let end = image_offset.saturating_add(bytes_in_res);
        if end > ico.len() || bytes_in_res == 0 {
            return Err(format!("Invalid ICO entry {i} bounds"));
        }
        let icon_id = (i + 1) as u16;
        images.push(&ico[image_offset..end]);
        group_data.extend_from_slice(&entry[0..12]);
        group_data.extend_from_slice(&icon_id.to_le_bytes());
    }

    Ok(IcoParsed { images, group_data })
}

fn push_res_entry(out: &mut Vec<u8>, type_id: u16, name_id: u16, mem_flags: u16, data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&32u32.to_le_bytes());
    out.extend_from_slice(&[0xFF, 0xFF]);
    out.extend_from_slice(&type_id.to_le_bytes());
    out.extend_from_slice(&[0xFF, 0xFF]);
    out.extend_from_slice(&name_id.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&mem_flags.to_le_bytes());
    out.extend_from_slice(&0x0409u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(data);
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

fn build_res_from_ico(parsed: &IcoParsed<'_>) -> Vec<u8> {
    let mut res = Vec::with_capacity(32768);
    // Standard 32-bit .res empty header record
    res.extend_from_slice(&0u32.to_le_bytes());
    res.extend_from_slice(&32u32.to_le_bytes());
    res.extend_from_slice(&[0xFF, 0xFF, 0x00, 0x00]);
    res.extend_from_slice(&[0xFF, 0xFF, 0x00, 0x00]);
    res.extend_from_slice(&0u32.to_le_bytes());
    res.extend_from_slice(&0u16.to_le_bytes());
    res.extend_from_slice(&0u16.to_le_bytes());
    res.extend_from_slice(&0u32.to_le_bytes());
    res.extend_from_slice(&0u32.to_le_bytes());

    for (i, img) in parsed.images.iter().enumerate() {
        push_res_entry(&mut res, 3, (i + 1) as u16, 0x1010, img);
    }
    push_res_entry(&mut res, 14, 1, 0x1030, &parsed.group_data);
    res
}

fn push_dir_header(buf: &mut Vec<u8>, id_entries: u16) {
    buf.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
    buf.extend_from_slice(&0u32.to_le_bytes()); // TimeDateStamp
    buf.extend_from_slice(&0u16.to_le_bytes()); // MajorVersion
    buf.extend_from_slice(&0u16.to_le_bytes()); // MinorVersion
    buf.extend_from_slice(&0u16.to_le_bytes()); // NumberOfNamedEntries
    buf.extend_from_slice(&id_entries.to_le_bytes());
}

fn push_dir_entry(buf: &mut Vec<u8>, id: u32, offset: u32, is_subdir: bool) {
    buf.extend_from_slice(&id.to_le_bytes());
    let val = if is_subdir { offset | 0x8000_0000 } else { offset };
    buf.extend_from_slice(&val.to_le_bytes());
}

/// Builds a pure-Rust x86_64 PE/COFF object (`.o`) containing a `.rsrc` section with
/// `RT_ICON` (3) entries and `RT_GROUP_ICON` (14, ID 1). Links cleanly on MinGW GNU ld and MSVC.
fn build_coff_rsrc_from_ico(parsed: &IcoParsed<'_>) -> Vec<u8> {
    let n = parsed.images.len();
    let total_items = n + 1;

    let root_off: u32 = 0;
    let root_size: u32 = 16 + 2 * 8;

    let l2_icon_off: u32 = root_off + root_size;
    let l2_icon_size: u32 = 16 + (n as u32) * 8;

    let l2_grp_off: u32 = l2_icon_off + l2_icon_size;
    let l2_grp_size: u32 = 16 + 8;

    let l3_base: u32 = l2_grp_off + l2_grp_size;
    let l3_each: u32 = 16 + 8;
    let data_entries_base: u32 = l3_base + (total_items as u32) * l3_each;
    let payloads_base: u32 = data_entries_base + (total_items as u32) * 16;

    let mut payload_offsets = Vec::with_capacity(total_items);
    let mut cur = payloads_base;
    for img in &parsed.images {
        payload_offsets.push((cur, img.len() as u32));
        cur = (cur + img.len() as u32 + 3) & !3;
    }
    payload_offsets.push((cur, parsed.group_data.len() as u32));

    let mut rsrc = Vec::with_capacity(cur as usize + parsed.group_data.len() + 64);

    // Level 1: Root directory (ID 3 = RT_ICON, ID 14 = RT_GROUP_ICON)
    push_dir_header(&mut rsrc, 2);
    push_dir_entry(&mut rsrc, 3, l2_icon_off, true);
    push_dir_entry(&mut rsrc, 14, l2_grp_off, true);

    // Level 2: RT_ICON names 1..=n
    push_dir_header(&mut rsrc, n as u16);
    for i in 0..n {
        let l3_off = l3_base + (i as u32) * l3_each;
        push_dir_entry(&mut rsrc, (i + 1) as u32, l3_off, true);
    }

    // Level 2: RT_GROUP_ICON name 1
    push_dir_header(&mut rsrc, 1);
    let l3_grp_off = l3_base + (n as u32) * l3_each;
    push_dir_entry(&mut rsrc, 1, l3_grp_off, true);

    // Level 3: Language directories (0x0409) pointing to IMAGE_RESOURCE_DATA_ENTRY
    for i in 0..total_items {
        push_dir_header(&mut rsrc, 1);
        let de_off = data_entries_base + (i as u32) * 16;
        push_dir_entry(&mut rsrc, 0x0409, de_off, false);
    }

    // IMAGE_RESOURCE_DATA_ENTRY records + collect relocation virtual addresses
    let mut reloc_vaddrs = Vec::with_capacity(total_items);
    for &(poff, plen) in &payload_offsets {
        reloc_vaddrs.push(rsrc.len() as u32);
        rsrc.extend_from_slice(&poff.to_le_bytes());
        rsrc.extend_from_slice(&plen.to_le_bytes());
        rsrc.extend_from_slice(&0u32.to_le_bytes());
        rsrc.extend_from_slice(&0u32.to_le_bytes());
    }

    // Raw payloads, 4-byte padded
    for img in &parsed.images {
        rsrc.extend_from_slice(img);
        while rsrc.len() % 4 != 0 {
            rsrc.push(0);
        }
    }
    rsrc.extend_from_slice(&parsed.group_data);
    while rsrc.len() % 4 != 0 {
        rsrc.push(0);
    }

    let raw_data_ptr: u32 = 20 + 40;
    let relocs_ptr: u32 = raw_data_ptr + rsrc.len() as u32;
    let symtab_ptr: u32 = relocs_ptr + (reloc_vaddrs.len() as u32) * 10;

    let mut coff = Vec::with_capacity(symtab_ptr as usize + 64);

    // COFF File Header (20 bytes) - AMD64
    coff.extend_from_slice(&0x8664u16.to_le_bytes());
    coff.extend_from_slice(&1u16.to_le_bytes());
    coff.extend_from_slice(&0u32.to_le_bytes());
    coff.extend_from_slice(&symtab_ptr.to_le_bytes());
    coff.extend_from_slice(&1u32.to_le_bytes());
    coff.extend_from_slice(&0u16.to_le_bytes());
    coff.extend_from_slice(&0u16.to_le_bytes());

    // Section Header `.rsrc` (40 bytes)
    coff.extend_from_slice(b".rsrc\0\0\0");
    coff.extend_from_slice(&0u32.to_le_bytes());
    coff.extend_from_slice(&0u32.to_le_bytes());
    coff.extend_from_slice(&(rsrc.len() as u32).to_le_bytes());
    coff.extend_from_slice(&raw_data_ptr.to_le_bytes());
    coff.extend_from_slice(&relocs_ptr.to_le_bytes());
    coff.extend_from_slice(&0u32.to_le_bytes());
    coff.extend_from_slice(&(reloc_vaddrs.len() as u16).to_le_bytes());
    coff.extend_from_slice(&0u16.to_le_bytes());
    coff.extend_from_slice(&0x4000_0040u32.to_le_bytes());

    coff.extend_from_slice(&rsrc);

    // Relocations (10 bytes each): IMAGE_REL_AMD64_ADDR32NB = 0x0003
    for vaddr in reloc_vaddrs {
        coff.extend_from_slice(&vaddr.to_le_bytes());
        coff.extend_from_slice(&0u32.to_le_bytes());
        coff.extend_from_slice(&0x0003u16.to_le_bytes());
    }

    // Symbol Table (18 bytes): static `.rsrc` section symbol
    coff.extend_from_slice(b".rsrc\0\0\0");
    coff.extend_from_slice(&0u32.to_le_bytes());
    coff.extend_from_slice(&1i16.to_le_bytes());
    coff.extend_from_slice(&0u16.to_le_bytes());
    coff.push(3u8);
    coff.push(0u8);

    // Empty String Table (4 bytes)
    coff.extend_from_slice(&4u32.to_le_bytes());
    coff
}

// Distinguish local, uncommitted builds without calling git or storing a user path.
fn source_revision() -> u64 {
    use std::hash::{Hash, Hasher};
    fn feed(path: PathBuf, hash:&mut impl Hasher) {
        if path.is_dir() {
            let mut paths: Vec<_> = fs::read_dir(path).unwrap().flatten().map(|e|e.path()).collect();
            paths.sort();
            for path in paths { feed(path,hash); }
        } else {
            path.hash(hash);
            fs::read(path).unwrap().hash(hash);
        }
    }
    let mut hash=std::collections::hash_map::DefaultHasher::new();
    for path in ["build.rs","src","Cargo.toml","Cargo.lock","tests/fixtures"]{
        println!("cargo:rerun-if-changed={path}");
        feed(path.into(),&mut hash);
    }
    hash.finish()
}

fn main() {
    println!("cargo:rustc-env=GAMESHELF_REVISION={:016x}", source_revision());
    println!("cargo:rustc-env=GAMESHELF_PROFILE={}", env::var("PROFILE").unwrap());
    println!("cargo:rerun-if-changed=assets/gameshelf.ico");
    println!("cargo:rerun-if-changed=assets/gameshelf.rc");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let ico_path = manifest_dir.join("assets").join("gameshelf.ico");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    let Ok(ico_bytes) = fs::read(&ico_path) else {
        println!("cargo:warning=Could not read assets/gameshelf.ico");
        return;
    };
    let parsed = match parse_ico(&ico_bytes) {
        Ok(p) => p,
        Err(err) => {
            println!("cargo:warning=Failed to parse assets/gameshelf.ico: {err}");
            return;
        }
    };

    if target_env == "msvc" {
        let res_bytes = build_res_from_ico(&parsed);
        let res_path = out_dir.join("gameshelf.res");
        if fs::write(&res_path, res_bytes).is_ok() {
            println!("cargo:rustc-link-arg={}", res_path.display());
            return;
        }
    } else {
        let coff_bytes = build_coff_rsrc_from_ico(&parsed);
        let obj_path = out_dir.join("gameshelf_res.o");
        if fs::write(&obj_path, coff_bytes).is_ok() {
            println!("cargo:rustc-link-arg={}", obj_path.display());
            return;
        }
    }

    println!("cargo:warning=Windows icon resource was not embedded.");
}
