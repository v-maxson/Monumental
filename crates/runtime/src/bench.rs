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
				let vram = crate::gpu::vk::try_ctx()
					.and_then(|c| c.local_heap_use())
					.map_or(0, |v| v.0);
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

/// A flip shown at `us` (process time).
#[inline]
pub fn note_flip(us: u64) {
	if ON.load(Relaxed) {
		FLIPS.lock().push(us);
	}
}

/// The process's working set and private bytes.
fn memory() -> (u64, u64) {
	use windows_sys::Win32::System::ProcessStatus::{
		GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
	};
	use windows_sys::Win32::System::Threading::GetCurrentProcess;
	let mut c: PROCESS_MEMORY_COUNTERS_EX = unsafe { std::mem::zeroed() };
	c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
	// SAFETY: FFI.
	let ok = unsafe {
		GetProcessMemoryInfo(
			GetCurrentProcess(),
			(&raw mut c).cast::<PROCESS_MEMORY_COUNTERS>(),
			c.cb,
		)
	};
	if ok == 0 {
		return (0, 0);
	}
	(c.WorkingSetSize as u64, c.PrivateUsage as u64)
}

/// A process time (us) for a log time (ms, `log::elapsed_ms`): the two clocks start apart.
pub fn log_ms_to_us(ms: f64) -> u64 {
	let offset_ms = crate::hle::kernel::time::process_time_us() as f64 / 1000.0
		- crate::log::elapsed_ms();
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
	let mut iv: Vec<u64> = flips
		.windows(2)
		.map(|w| w[1].saturating_sub(w[0]).max(1))
		.collect();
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

/// What the route marked: loads (name, seconds) and segments (name, from, to; process us).
#[derive(Default)]
pub struct Marks {
	pub loads: Vec<(String, f64)>,
	pub segments: Vec<(String, u64, u64)>,
}

fn gb(b: u64) -> f64 {
	b as f64 / (1u64 << 30) as f64
}

/// Stops recording and writes the report beside `<user>\benchmarks`; its path.
pub fn report(
	marks: &Marks,
	header: &str,
	dir: &std::path::Path,
) -> std::io::Result<std::path::PathBuf> {
	ON.store(false, Relaxed);
	let flips = std::mem::take(&mut *FLIPS.lock());
	let samples = std::mem::take(&mut *SAMPLES.lock());
	let mut txt = format!("{header}\n\nLoads\n");
	let mut csv = String::from(
		"kind,name,seconds,fps,low1,low01,worst_ms,over33,over50,ram_avg_gb,ram_peak_gb,private_peak_gb,vram_peak_gb,pipelines\n",
	);
	for (name, s) in &marks.loads {
		txt.push_str(&format!("  {name:<32} {s:>7.1} s\n"));
		csv.push_str(&format!("load,{name},{s:.2},,,,,,,,,,,\n"));
	}
	txt.push_str(&format!(
		"\nSegments\n  {:<26} {:>6} {:>6} {:>6} {:>7} {:>8} {:>5} {:>5} {:>13} {:>8} {:>6} {:>6}\n",
		"",
		"secs",
		"fps",
		"1%",
		"0.1%",
		"worst ms",
		">33",
		">50",
		"RAM avg/peak",
		"private",
		"VRAM",
		"pipes"
	));
	let mut all: Vec<u64> = Vec::new();
	for (name, from, to) in &marks.segments {
		let f: Vec<u64> = flips
			.iter()
			.copied()
			.filter(|t| t >= from && t <= to)
			.collect();
		let s: Vec<&Sample> = samples
			.iter()
			.filter(|x| x.us >= *from && x.us <= *to)
			.collect();
		let Some(fr) = frames(&f) else {
			txt.push_str(&format!("  {name:<26} (too few frames)\n"));
			continue;
		};
		all.extend(f.windows(2).map(|w| w[1] - w[0]));
		let peak = |g: &dyn Fn(&Sample) -> u64| s.iter().map(|x| g(x)).max().unwrap_or(0);
		let ram_avg = s.iter().map(|x| x.working_set).sum::<u64>() / s.len().max(1) as u64;
		let (ram_peak, private, vram) = (
			peak(&|x| x.working_set),
			peak(&|x| x.private),
			peak(&|x| x.vram),
		);
		let pipes = s.last().map_or(0, |x| x.pipelines);
		txt.push_str(&format!(
			"  {name:<26} {:>6.1} {:>6.1} {:>6.1} {:>7.1} {:>8.1} {:>5} {:>5} {:>6.1}/{:<6.1} {:>8.1} {:>6.1} {:>6}\n",
			fr.secs, fr.fps, fr.low1, fr.low01, fr.worst_ms, fr.over33, fr.over50,
			gb(ram_avg), gb(ram_peak), gb(private), gb(vram), pipes
		));
		csv.push_str(&format!(
			"segment,{name},{:.2},{:.2},{:.2},{:.2},{:.2},{},{},{:.3},{:.3},{:.3},{:.3},{pipes}\n",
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
			gb(vram)
		));
	}
	// Over all segments: their frames' intervals joined.
	if !all.is_empty() {
		let mut ts = vec![0u64];
		for d in &all {
			ts.push(ts.last().unwrap() + d);
		}
		if let Some(fr) = frames(&ts) {
			txt.push_str(&format!(
				"\nAll segments: {:.1} fps, 1% low {:.1}, 0.1% low {:.1}, worst frame {:.1} ms, {} frames over 33 ms, {} over 50 ms\n",
				fr.fps, fr.low1, fr.low01, fr.worst_ms, fr.over33, fr.over50
			));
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
	fn frame_stats() {
		// 99 frames of 16.667 ms and one of 100 ms.
		let mut t = vec![0u64];
		for i in 0..100 {
			let d = if i == 50 { 100_000 } else { 16_667 };
			t.push(t.last().unwrap() + d);
		}
		let f = super::frames(&t).unwrap();
		assert!((f.worst_ms - 100.0).abs() < 1e-9);
		assert!(
			(f.low1 - 10.0).abs() < 1e-9,
			"the slowest 1% is the 100 ms frame"
		);
		assert_eq!((f.over33, f.over50), (1, 1));
		assert!(f.fps > 57.0 && f.fps < 58.0);
	}
}
