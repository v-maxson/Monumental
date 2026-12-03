//! The benchmark (`--prepare-play bench`, run by `prepplay`): the self-play's route through levels
//! in real time, in a window, with the player's settings; here its measurements. Every flip's time
//! and, every `SAMPLE_MS`, the process's memory, video memory and live pipelines are recorded while
//! it runs; the route's markers (`dsport-bench: ...` lines, at their log times) cut them into
//! segments, and `report` writes the table to `<user>\benchmarks\<time>.txt` and `.csv`.

use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static ON: AtomicBool = AtomicBool::new(false);
/// Flips' process times, us (`gpu::pacing::note_flip`).
static FLIPS: Mutex<Vec<u64>> = Mutex::new(Vec::new());
static SAMPLES: Mutex<Vec<Sample>> = Mutex::new(Vec::new());
const SAMPLE_MS: u64 = 250;

#[derive(Clone, Copy)]
struct Sample {
    us: u64,
    working_set: u64,
    private: u64,
    vram: u64,
    pipelines: usize,
}

/// Records from now on.
pub fn start() {
    if ON.swap(true, Relaxed) {
        return;
    }
    let r = crate::thread::spawn_host(
        "bench-sampler",
        1 << 20,
        Box::new(|| {
            crate::log::set_thread_name("bench-sampler");
            while ON.load(Relaxed) {
                let (working_set, private) = memory();
                let vram = crate::gpu::vk::try_ctx().and_then(|c| c.local_heap_use()).map_or(0, |v| v.0);
                SAMPLES.lock().push(Sample {
                    us: crate::hle::kernel::time::process_time_us(),
                    working_set,
                    private,
                    vram,
                    pipelines: crate::gpu::exec::pipelines_alive(),
                });
                std::thread::sleep(std::time::Duration::from_millis(SAMPLE_MS));
            }
        }),
    );
    if let Err(e) = r {
        crate::warn!("benchmark: no sampler thread: {e}");
    }
}

/// Whether a benchmark records (`gpu::hitch`'s totals count only then).
#[inline]
pub fn recording() -> bool {
    ON.load(Relaxed)
}

/// What a load's breakdown is taken against: the process's CPU time, the GPU front end's
/// threads' CPU time (ms) and `gpu::hitch::TOTAL_US` at its start.
#[derive(Clone)]
pub struct LoadMark {
    process_ms: f64,
    front_end_ms: f64,
    kinds_us: Vec<u64>,
}

pub fn load_mark() -> LoadMark {
    LoadMark {
        process_ms: process_cpu_ms(),
        front_end_ms: front_end_cpu_ms(),
        kinds_us: crate::gpu::hitch::TOTAL_US.iter().map(|t| t.load(Relaxed)).collect(),
    }
}

/// Since `from`: CPU seconds of the process, of the GPU front end and of the rest (the title's
/// threads, audio, the host), and seconds of each kind of work `gpu::hitch` notes (summed over
/// the threads that did it).
pub fn load_breakdown(from: &LoadMark) -> String {
    let now = load_mark();
    let process = (now.process_ms - from.process_ms) / 1000.0;
    let front = (now.front_end_ms - from.front_end_ms) / 1000.0;
    let kinds: Vec<String> = crate::gpu::hitch::kind_names().iter().zip(now.kinds_us.iter().zip(&from.kinds_us)).map(|(n, (a, b))| (n, a.saturating_sub(*b) as f64 / 1e6)).filter(|(_, s)| *s >= 0.05).map(|(n, s)| format!("{n} {s:.1}")).collect();
    format!("CPU {process:.1} s (GPU front end {front:.1}, the game and the rest {:.1}); work: {}", process - front, if kinds.is_empty() { "-".into() } else { kinds.join(", ") })
}

/// The process's CPU time (all threads, user and kernel), ms.
fn process_cpu_ms() -> f64 {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut c, mut e, mut k, mut u) = (z, z, z, z);
    // SAFETY: FFI.
    if unsafe { GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u) } == 0 {
        return 0.0;
    }
    let t = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e4;
    t(k) + t(u)
}

/// The GPU front end's threads' CPU time (`gpu::threadcpu`), ms.
fn front_end_cpu_ms() -> f64 {
    crate::gpu::threadcpu::ms(crate::gpu::threadcpu::known_thread_cycles().iter().map(|(_, c)| c).sum())
}

/// Committed memory by where it is, bytes: the game's address range (`mem::GUEST_BASE` ..
/// `GUEST_END`) private and mapped; outside it (Monumental's heap, the driver's own memory,
/// pipelines among it, stacks) private and mapped; program images (EXE and DLLs).
#[derive(Clone, Copy, Default)]
pub struct MemoryMap {
    game_private: u64,
    game_mapped: u64,
    other_private: u64,
    other_mapped: u64,
    images: u64,
    /// The driver's allocations in system memory (Vulkan's host heap) and in video memory.
    vulkan_host: u64,
    vram: u64,
    pipelines: usize,
}

/// The process's address space walked once (`VirtualQuery`; tens of ms).
pub fn memory_map() -> MemoryMap {
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_IMAGE, MEM_MAPPED, MEM_PRIVATE, MEMORY_BASIC_INFORMATION, VirtualQuery};
    let mut m = MemoryMap::default();
    let mut a: usize = 0x1_0000;
    loop {
        let mut i: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: FFI.
        let n = unsafe { VirtualQuery(a as *const _, &mut i, std::mem::size_of::<MEMORY_BASIC_INFORMATION>()) };
        if n == 0 || i.RegionSize == 0 {
            break;
        }
        let (base, size) = (i.BaseAddress as u64, i.RegionSize as u64);
        if i.State == MEM_COMMIT {
            let game = (crate::mem::GUEST_BASE..crate::mem::GUEST_END).contains(&base);
            match (i.Type, game) {
                (MEM_PRIVATE, true) => m.game_private += size,
                (MEM_MAPPED, true) => m.game_mapped += size,
                (MEM_PRIVATE, false) => m.other_private += size,
                (MEM_MAPPED, false) => m.other_mapped += size,
                (MEM_IMAGE, _) => m.images += size,
                _ => {}
            }
        }
        a = match (base as usize).checked_add(i.RegionSize) {
            Some(next) => next,
            None => break,
        };
    }
    if let Some(c) = crate::gpu::vk::try_ctx() {
        m.vulkan_host = c.host_heap_use().map_or(0, |v| v.0);
        m.vram = c.local_heap_use().map_or(0, |v| v.0);
    }
    m.pipelines = crate::gpu::exec::pipelines_alive();
    m
}

/// A flip shown at `us` (process time).
#[inline]
pub fn note_flip(us: u64) {
    if ON.load(Relaxed) {
        FLIPS.lock().push(us);
    }
}

/// The process's working set and private bytes.
fn memory() -> (u64, u64) {
    use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut c: PROCESS_MEMORY_COUNTERS_EX = unsafe { std::mem::zeroed() };
    c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    // SAFETY: FFI.
    let ok = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut c).cast::<PROCESS_MEMORY_COUNTERS>(), c.cb) };
    if ok == 0 {
        return (0, 0);
    }
    (c.WorkingSetSize as u64, c.PrivateUsage as u64)
}

/// A process time (us) for a log time (ms, `log::elapsed_ms`): the two clocks start apart.
pub fn log_ms_to_us(ms: f64) -> u64 {
    let offset_ms = crate::hle::kernel::time::process_time_us() as f64 / 1000.0 - crate::log::elapsed_ms();
    ((ms + offset_ms).max(0.0) * 1000.0) as u64
}

/// A segment's frame times: seconds, mean rate, 1% and 0.1% lows (the mean of the slowest
/// intervals, as a rate, as the performance overlay counts them), the worst frame (ms), frames
/// over 33.4 ms and over 50 ms.
struct Frames {
    secs: f64,
    fps: f64,
    low1: f64,
    low01: f64,
    worst_ms: f64,
    over33: usize,
    over50: usize,
}

fn frames(flips: &[u64]) -> Option<Frames> {
    if flips.len() < 3 {
        return None;
    }
    let mut iv: Vec<u64> = flips.windows(2).map(|w| w[1].saturating_sub(w[0]).max(1)).collect();
    let total: u64 = iv.iter().sum();
    let over = |us: u64| iv.iter().filter(|&&d| d > us).count();
    let (over33, over50) = (over(33_400), over(50_000));
    iv.sort_unstable_by(|a, b| b.cmp(a));
    let low = |share: f64| {
        let k = ((iv.len() as f64 * share).ceil() as usize).clamp(1, iv.len());
        k as f64 * 1e6 / iv[..k].iter().sum::<u64>() as f64
    };
    Some(Frames {
        secs: total as f64 / 1e6,
        fps: iv.len() as f64 * 1e6 / total as f64,
        low1: low(0.01),
        low01: low(0.001),
        worst_ms: iv[0] as f64 / 1000.0,
        over33,
        over50,
    })
}

/// What the route marked: loads (name, seconds, `load_breakdown`), segments (name, from, to;
/// process us) and the memory map at each segment's end.
#[derive(Default)]
pub struct Marks {
    pub loads: Vec<(String, f64, Option<String>)>,
    pub segments: Vec<(String, u64, u64)>,
    pub maps: Vec<(String, MemoryMap)>,
}

/// The memory maps' table, and what one more live pipeline costs outside the game's range (the
/// least-squares slope of that memory over the pipelines alive, across the maps).
fn maps_report(maps: &[(String, MemoryMap)]) -> String {
    let mut s = format!("\nMemory at each segment's end (GB)\n  {:<26} {:>8} {:>8} {:>8} {:>8} {:>7} {:>8} {:>6} {:>6}\n", "", "game prv", "game map", "own prv", "own map", "images", "vk host", "VRAM", "pipes");
    for (name, m) in maps {
        s.push_str(&format!("  {name:<26} {:>8.2} {:>8.2} {:>8.2} {:>8.2} {:>7.2} {:>8.2} {:>6.2} {:>6}\n", gb(m.game_private), gb(m.game_mapped), gb(m.other_private), gb(m.other_mapped), gb(m.images), gb(m.vulkan_host), gb(m.vram), m.pipelines));
    }
    let pts: Vec<(f64, f64)> = maps.iter().map(|(_, m)| (m.pipelines as f64, m.other_private as f64)).collect();
    if pts.len() >= 3 {
        let n = pts.len() as f64;
        let (mx, my) = (pts.iter().map(|p| p.0).sum::<f64>() / n, pts.iter().map(|p| p.1).sum::<f64>() / n);
        let sxx: f64 = pts.iter().map(|p| (p.0 - mx).powi(2)).sum();
        if sxx > 0.0 {
            let slope = pts.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum::<f64>() / sxx;
            s.push_str(&format!(
                "  Monumental's private memory rises {:.2} MB per live pipeline (fitted over {} maps; {:.0} to {:.0} pipelines)\n",
                slope / (1u64 << 20) as f64,
                pts.len(),
                pts.iter().map(|p| p.0).fold(f64::MAX, f64::min),
                pts.iter().map(|p| p.0).fold(0.0, f64::max)
            ));
        }
    }
    s
}

fn gb(b: u64) -> f64 {
    b as f64 / (1u64 << 30) as f64
}

/// The GPU work this session did not do, by kind (empty: every frame was complete).
pub fn left_out() -> Vec<(&'static str, u64)> {
    use crate::gpu::{exec, images};
    [
        ("draws left out", exec::draw::DRAW_SKIPPED.load(Relaxed)),
        ("draws of absurd size dropped", exec::draw::ABSURD_DROPPED.load(Relaxed)),
        ("dispatches left out", exec::SKIPPED.load(Relaxed)),
        ("shader invocations stopped by the loop watchdog", exec::WATCHDOG_STOPS.load(Relaxed)),
        ("images not made", images::IMAGE_FAILS.load(Relaxed)),
        // (A placement the mirror refuses falls back to the guest memory's import, then a copy;
        // only a binding every fallback failed reads zeros.)
        ("buffer bindings read as zeros", images::BINDINGS_FALLBACK[1].load(Relaxed)),
    ]
    .into_iter()
    .filter(|&(_, n)| n > 0)
    .collect()
}

fn rendering_line(left: &[(&str, u64)]) -> String {
    if left.is_empty() {
        return "\nRendering: complete (nothing left out)\n".into();
    }
    let parts: Vec<String> = left.iter().map(|(what, n)| format!("{n} {what}")).collect();
    format!("\nRendering: INCOMPLETE: {} (the log says which and why)\n", parts.join(", "))
}

/// Stops recording and writes the report beside `<user>\benchmarks`; its path.
pub fn report(marks: &Marks, header: &str, dir: &std::path::Path) -> std::io::Result<std::path::PathBuf> {
    ON.store(false, Relaxed);
    let flips = std::mem::take(&mut *FLIPS.lock());
    let samples = std::mem::take(&mut *SAMPLES.lock());
    let mut txt = format!("{header}\n\nLoads\n");
    let mut csv = String::from("kind,name,seconds,fps,low1,low01,worst_ms,over33,over50,ram_avg_gb,ram_peak_gb,private_peak_gb,vram_peak_gb,pipelines\n");
    for (name, s, why) in &marks.loads {
        txt.push_str(&format!("  {name:<32} {s:>7.1} s\n"));
        if let Some(w) = why {
            txt.push_str(&format!("    {w}\n"));
        }
        csv.push_str(&format!("load,{name},{s:.2},,,,,,,,,,,\n"));
    }
    txt.push_str(&format!("\nSegments\n  {:<26} {:>6} {:>6} {:>6} {:>7} {:>8} {:>5} {:>5} {:>13} {:>8} {:>6} {:>6}\n", "", "secs", "fps", "1%", "0.1%", "worst ms", ">33", ">50", "RAM avg/peak", "private", "VRAM", "pipes"));
    let mut all: Vec<u64> = Vec::new();
    for (name, from, to) in &marks.segments {
        let f: Vec<u64> = flips.iter().copied().filter(|t| t >= from && t <= to).collect();
        let s: Vec<&Sample> = samples.iter().filter(|x| x.us >= *from && x.us <= *to).collect();
        let Some(fr) = frames(&f) else {
            txt.push_str(&format!("  {name:<26} (too few frames)\n"));
            continue;
        };
        all.extend(f.windows(2).map(|w| w[1] - w[0]));
        let peak = |g: &dyn Fn(&Sample) -> u64| s.iter().map(|x| g(x)).max().unwrap_or(0);
        let ram_avg = s.iter().map(|x| x.working_set).sum::<u64>() / s.len().max(1) as u64;
        let (ram_peak, private, vram) = (peak(&|x| x.working_set), peak(&|x| x.private), peak(&|x| x.vram));
        let pipes = s.last().map_or(0, |x| x.pipelines);
        txt.push_str(&format!(
            "  {name:<26} {:>6.1} {:>6.1} {:>6.1} {:>7.1} {:>8.1} {:>5} {:>5} {:>6.1}/{:<6.1} {:>8.1} {:>6.1} {:>6}\n",
            fr.secs,
            fr.fps,
            fr.low1,
            fr.low01,
            fr.worst_ms,
            fr.over33,
            fr.over50,
            gb(ram_avg),
            gb(ram_peak),
            gb(private),
            gb(vram),
            pipes
        ));
        csv.push_str(&format!("segment,{name},{:.2},{:.2},{:.2},{:.2},{:.2},{},{},{:.3},{:.3},{:.3},{:.3},{pipes}\n", fr.secs, fr.fps, fr.low1, fr.low01, fr.worst_ms, fr.over33, fr.over50, gb(ram_avg), gb(ram_peak), gb(private), gb(vram)));
    }
    // Over all segments: their frames' intervals joined.
    if !all.is_empty() {
        let mut ts = vec![0u64];
        for d in &all {
            ts.push(ts.last().unwrap() + d);
        }
        if let Some(fr) = frames(&ts) {
            txt.push_str(&format!("\nAll segments: {:.1} fps, 1% low {:.1}, 0.1% low {:.1}, worst frame {:.1} ms, {} frames over 33 ms, {} over 50 ms\n", fr.fps, fr.low1, fr.low01, fr.worst_ms, fr.over33, fr.over50));
        }
    }
    if let Some(p) = samples.iter().map(|x| x.private).max() {
        txt.push_str(&format!(
            "Peaks over the run: private memory {:.1} GB, working set {:.1} GB, video memory {:.1} GB, {} pipelines alive\n",
            gb(p),
            gb(samples.iter().map(|x| x.working_set).max().unwrap_or(0)),
            gb(samples.iter().map(|x| x.vram).max().unwrap_or(0)),
            samples.iter().map(|x| x.pipelines).max().unwrap_or(0)
        ));
    }
    txt.push_str(&maps_report(&marks.maps));
    txt.push_str(&rendering_line(&left_out()));
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!("{}.txt", crate::utc_stamp()));
    std::fs::write(&path, &txt)?;
    std::fs::write(path.with_extension("csv"), csv)?;
    crate::info!("benchmark:\n{txt}");
    Ok(path)
}

#[cfg(test)]
mod tests {
    #[test]
    fn pipeline_cost_fit() {
        // 3 MiB per pipeline on top of 2 GiB.
        let maps: Vec<(String, super::MemoryMap)> = [1000usize, 2500, 4000]
            .iter()
            .map(|&p| {
                let m = super::MemoryMap {
                    pipelines: p,
                    other_private: (2u64 << 30) + p as u64 * (3 << 20),
                    ..Default::default()
                };
                (format!("{p}"), m)
            })
            .collect();
        let r = super::maps_report(&maps);
        assert!(r.contains("rises 3.00 MB per live pipeline"), "{r}");
    }

    #[test]
    fn rendering_verdict() {
        assert!(super::rendering_line(&[]).contains("Rendering: complete"));
        let r = super::rendering_line(&[("draws left out", 3), ("images not made", 1)]);
        assert!(r.contains("INCOMPLETE: 3 draws left out, 1 images not made"), "{r}");
    }

    #[test]
    fn frame_stats() {
        // 99 frames of 16.667 ms and one of 100 ms.
        let mut t = vec![0u64];
        for i in 0..100 {
            let d = if i == 50 { 100_000 } else { 16_667 };
            t.push(t.last().unwrap() + d);
        }
        let f = super::frames(&t).unwrap();
        assert!((f.worst_ms - 100.0).abs() < 1e-9);
        assert!((f.low1 - 10.0).abs() < 1e-9, "the slowest 1% is the 100 ms frame");
        assert_eq!((f.over33, f.over50), (1, 1));
        assert!(f.fps > 57.0 && f.fps < 58.0);
    }
}
