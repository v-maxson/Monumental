//! The shader list: the pipelines sessions used (a full tour's and played sessions'), as the
//! shader-spec store's lines (code hashes and what dispatches and draws bound, no game code),
//! deflated. Lines:
//! - `F <identity>`: the spec identity of the device the list was made on
//!   (`compbench::spec_identity`).
//! - `E <code hash> <byte offset> <words>`: a program found in the executable's ELF, not in the
//!   game's shader bundles.
//! - learned compute lines and graphics recipes (`G`), which every device keys for itself;
//! - exact key specs (`K`) of used pipelines no learned line keys: that device's specs, taken only
//!   where the spec identity is the same (`gpu::precompile`).
//!
//! Made by the compile bench from a store (`precompile::list_lines`; stores of several
//! installs concatenated, with their code files) and its usage file
//! (`DS_CB_SHADER_LIST=<file>`, with `DS_PIPE_RECENT` covering the sessions).

use std::collections::{HashMap, HashSet};

/// The list this build carries.
const LIST: &[u8] = include_bytes!("../../../../data/shader-list.z");

/// Adds the list's entries to the preparation's (`precompile::seed`), their programs' code read
/// from the game's shader bundles and executable, once: whether the list was read.
pub fn seed(src: &dsconfig::zar::Source) -> bool {
    static SEEDED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SEEDED.get_or_init(|| {
        let Ok(text) = miniz_oxide::inflate::decompress_to_vec(LIST).map_err(|e| format!("{e:?}")).and_then(|b| String::from_utf8(b).map_err(|e| e.to_string())) else {
            crate::warn!("shader list: unreadable");
            return false;
        };
        let (mut fp, mut in_exe, mut want) = ("", Vec::new(), HashSet::new());
        let mut lines = String::new();
        for l in text.lines() {
            let w: Vec<&str> = l.split_ascii_whitespace().collect();
            let hex = |i: usize| w.get(i).and_then(|s| u64::from_str_radix(s, 16).ok());
            match w.first().copied() {
                Some("F") => fp = w.get(1).copied().unwrap_or(""),
                Some("E") => {
                    let num = |i: usize| w.get(i).and_then(|s| s.parse::<usize>().ok());
                    if let (Some(h), Some(at), Some(n)) = (hex(1), num(2), num(3)) {
                        in_exe.push((h, at, n));
                    }
                }
                first => {
                    match first {
                        Some("G") => want.extend(hex(1).into_iter().chain(hex(2))),
                        Some("K") => want.extend(hex(1)),
                        _ => want.extend(hex(0)),
                    }
                    lines.push_str(l);
                    lines.push('\n');
                }
            }
        }
        let mut codes = bundle_code(src, &want);
        if !in_exe.is_empty() {
            let exe = executable(src).unwrap_or_default();
            for (h, at, n) in in_exe {
                let Some(b) = exe.get(at..at + 4 * n) else {
                    continue;
                };
                let code: Vec<u32> = b.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
                if super::shaders::hash_words(&code) == h {
                    codes.insert(h, code);
                }
            }
        }
        let id = super::compbench::spec_identity(src).unwrap_or_else(|e| e);
        let exact_ok = id == fp;
        crate::info!("shader list: {} programs' code found of {} named; exact key specs {}", codes.len(), want.len(), if exact_ok { "taken".to_string() } else { format!("left out (another device's: {fp}, this one {id})") });
        super::precompile::seed(&lines, exact_ok, codes);
        true
    })
}

/// The executable as the list's `E` offsets read it.
fn executable(src: &dsconfig::zar::Source) -> Option<Vec<u8>> {
    ["decrypted/eboot.bin", "eboot.bin"].iter().find_map(|rel| dsconfig::game::executable_bytes(src, rel).ok())
}

/// Every program of the game's shader bundles (`.csdr`, anywhere in the game) whose code hash
/// is in `want`, by code hash.
fn bundle_code(src: &dsconfig::zar::Source, want: &HashSet<u64>) -> HashMap<u64, Vec<u32>> {
    let mut out = HashMap::new();
    let mut dirs = vec![String::new()];
    while let Some(d) = dirs.pop() {
        for e in src.list(&d).unwrap_or_default() {
            let p = if d.is_empty() { e.name.clone() } else { format!("{d}/{}", e.name) };
            if e.dir {
                dirs.push(p);
            } else if super::particles::has_ext(&e.name, "csdr") {
                let progs = src.read(&p).ok().and_then(|b| super::particles::bundle_programs(&b)).unwrap_or_default();
                for prog in progs.into_iter().filter(|p| want.contains(&p.hash)) {
                    out.insert(prog.hash, prog.code);
                }
            }
        }
    }
    out
}

/// Writes the list of the store's used entries to `out`: the exit code.
pub fn write(src: &dsconfig::zar::Source, out: &str) -> i32 {
    let fp = match super::compbench::spec_identity(src) {
        Ok(fp) => fp,
        Err(e) => {
            crate::error!("shader list: no spec identity: {e}");
            return 2;
        }
    };
    let ([shared, exact], hashes) = super::precompile::list_lines();
    let found = bundle_code(src, &hashes);
    let exe = executable(src).unwrap_or_default();
    let mut text = format!("F {fp}\n");
    let (mut in_exe, mut missing) = (0, 0);
    for &h in hashes.iter().filter(|h| !found.contains_key(h)) {
        let at = super::precompile::code_of(h).and_then(|code| {
            let bytes: Vec<u8> = code.iter().flat_map(|w| w.to_le_bytes()).collect();
            let at = exe.windows(bytes.len()).position(|w| w == bytes)?;
            Some((at, code.len()))
        });
        match at {
            Some((at, n)) => {
                text.push_str(&format!("E {h:016x} {at} {n}\n"));
                in_exe += 1;
            }
            None => missing += 1,
        }
    }
    for l in shared.iter().chain(&exact) {
        text.push_str(l);
    }
    let z = miniz_oxide::deflate::compress_to_vec(text.as_bytes(), 10);
    if let Err(e) = std::fs::write(out, &z) {
        crate::error!("shader list: {out}: {e}");
        return 2;
    }
    crate::info!(
        "shader list: {} entries for any device and {} for {fp} only, naming {} programs ({} in the shader bundles, {in_exe} in the executable, {missing} in neither: left to first use), {} bytes ({} unpacked)",
        shared.len(),
        exact.len(),
        hashes.len(),
        found.len(),
        z.len(),
        text.len()
    );
    0
}
