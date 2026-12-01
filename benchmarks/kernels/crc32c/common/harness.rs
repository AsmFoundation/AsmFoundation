//! The CRC-32C kernel's timing protocol for the two native entries, `rust` and `asm`, which
//! include this file with `#[path]` so that both time their checksum the same way.
//!
//! Every entry of the kernel, in every language, follows the same protocol (the kernel's README
//! has it in full):
//!
//! - **Command line:** `--threads N --inputs DIR --sizes A,B --expect X,Y --window S,S --warmup S,S`.
//!   `DIR/<size>.bin` holds each input, `--expect` its CRC-32C in hex.
//! - **One cell per size:** N threads each copy the input into a buffer of their own, check their
//!   checksum, run the warm-up, then wait at a barrier; the main thread opens the window, sleeps
//!   through it and raises the stop flag; each thread counts its calls and times its own window,
//!   then checks its checksum again.
//! - **Output:** one JSON line per cell on stdout, after a header line; problems go to stderr with
//!   exit code 1, and nothing that failed a check is ever printed as a result.
//!
//! The driver (`benchmarks/run.cs`) confines the process to N performance cores, so "N cores" here
//! means N threads in a process that may use exactly N cores.
//!
//! **Each entry's timing loop is written in its own language** (the owner's pick "Loops in own
//! language", 2026-12-01). The harness times a *batch* function, `batch(data, count)`: `count`
//! checksums of `data`, each a new one, their XOR returned, the shape of the C# entry's batch
//! function. A Rust checksum becomes one with [`per_call`], whose loop the compiler may inline the
//! checksum into; the assembly entry hands over its own loop, written in assembly
//! (`crc32c_fast_repeat`). Until 2026-12-01 this harness took a plain `fn(&[u8]) -> u32` and called
//! it through the pointer once per checksum, for both entries; [`per_call`] given an opaque function
//! pointer reproduces that shape exactly, for the runs that measure what the change is worth.
//!
//! **Every process checks its batch function before timing anything** ([`selftest`]): every length
//! from 0 to 4,096 bytes at 8 alignments against a table-driven reference, and the XOR rule of
//! counts 0, 2 and 3. The inputs' checksums are checked again before and after each window.

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

/// Every byte any thread of this process has asked the allocator for, since the start.
///
/// The cell reads it before opening the window and after the last thread has stopped, so the
/// difference is what the timed loops allocated (the protocol's "bytes allocated per call" after
/// dividing by the calls). Frees are not subtracted: the figure is allocation volume, as .NET's
/// and Go's counters report it, not live memory.
pub static ALLOCATED: AtomicU64 = AtomicU64::new(0);

/// The system allocator, counting every allocation into [`ALLOCATED`].
///
/// Each entry installs it with `#[global_allocator]`; it adds one relaxed atomic add per
/// allocation, which the timed loops never reach because they allocate nothing.
pub struct Counting;

// SAFETY: every method forwards to `System` with the caller's own arguments, so `Counting` keeps
// all of `System`'s guarantees; the counter is a side effect that cannot affect the memory.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATED.fetch_add(layout.size() as u64, Ordering::Relaxed);
        // SAFETY: the caller's contract for `alloc` is passed on unchanged.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCATED.fetch_add(layout.size() as u64, Ordering::Relaxed);
        // SAFETY: as above.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` came from this allocator, which is `System` underneath.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // A reallocation can move the block: count the new size, as a fresh allocation would.
        ALLOCATED.fetch_add(new_size as u64, Ordering::Relaxed);
        // SAFETY: as above.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

/// The parsed command line of the protocol.
pub struct Options {
    /// Worker threads, one per core the process may use.
    pub threads: usize,
    /// The folder holding `<size>.bin` for every size.
    pub inputs: String,
    /// The input sizes in bytes, in the order they are timed.
    pub sizes: Vec<usize>,
    /// The expected CRC-32C of each input.
    pub expect: Vec<u32>,
    /// Each size's timed window.
    pub window: Vec<Duration>,
    /// Each size's warm-up.
    pub warmup: Vec<Duration>,
    /// Options this harness does not know, as `(name, value)` pairs, for the entry itself.
    pub extra: Vec<(String, String)>,
}

/// Parses the protocol's command line.
///
/// # Errors
/// A message for stderr when an option is missing, malformed, or the lists differ in length.
pub fn parse(args: &[String]) -> Result<Options, String> {
    let mut threads = None;
    let (mut inputs, mut sizes, mut expect, mut window, mut warmup) = (None, None, None, None, None);
    let mut extra = Vec::new();
    let mut i = 0;
    while i < args.len() {
        // Every option takes exactly one value.
        let value = args.get(i + 1).ok_or_else(|| format!("{} needs a value", args[i]))?.clone();
        match args[i].as_str() {
            "--threads" => threads = Some(value.parse::<usize>().map_err(|e| format!("--threads: {e}"))?),
            "--inputs" => inputs = Some(value),
            "--sizes" => sizes = Some(list(&value, |s| s.parse::<usize>().ok())?),
            "--expect" => expect = Some(list(&value, |s| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok())?),
            "--window" => window = Some(list(&value, |s| s.parse::<f64>().ok().map(Duration::from_secs_f64))?),
            "--warmup" => warmup = Some(list(&value, |s| s.parse::<f64>().ok().map(Duration::from_secs_f64))?),
            name => extra.push((name.to_string(), value)),
        }
        i += 2;
    }
    let options = Options {
        threads: threads.filter(|&n| n > 0).ok_or("--threads N (N > 0) is required")?,
        inputs: inputs.ok_or("--inputs DIR is required")?,
        sizes: sizes.ok_or("--sizes is required")?,
        expect: expect.ok_or("--expect is required")?,
        window: window.ok_or("--window is required")?,
        warmup: warmup.ok_or("--warmup is required")?,
        extra,
    };
    let n = options.sizes.len();
    if options.expect.len() != n || options.window.len() != n || options.warmup.len() != n {
        return Err("--sizes, --expect, --window and --warmup need one item per size".into());
    }
    Ok(options)
}

/// Parses a comma-separated list.
///
/// # Errors
/// The item that `item` rejected.
fn list<T>(text: &str, item: impl Fn(&str) -> Option<T>) -> Result<Vec<T>, String> {
    text.split(',').map(|s| item(s.trim()).ok_or_else(|| format!("bad list item '{s}' in '{text}'"))).collect()
}

/// Turns a function that computes one checksum into the batch function the harness times: `count`
/// calls back to back on the same data, their XOR returned.
///
/// The loop is Rust's, monomorphized for `checksum`: given a function item (`per_call(crc32c)`),
/// the compiler sees the callee and may inline it into the loop, as any Rust program's loop over
/// many messages would; given a function pointer it cannot see through
/// (`per_call(std::hint::black_box(f as fn(&[u8]) -> u32))`), every checksum is an indirect call,
/// the shape this harness timed until 2026-12-01.
///
/// Successive checksums are independent, so the CPU may overlap them, as it would checksumming
/// many messages. `black_box` on each call's input keeps the compiler from computing the checksum
/// of the unchanged buffer once and reusing it: every call must really run.
///
/// # Arguments
/// * `checksum` - the CRC-32C of a whole slice, a new checksum each call.
///
/// # Returns
/// The batch function: `(data, count) -> XOR of count checksums of data` (0 when `count` is 0).
pub fn per_call<F>(checksum: F) -> impl Fn(&[u8], u64) -> u32 + Copy + Send + 'static
where
    F: Fn(&[u8]) -> u32 + Copy + Send + 'static,
{
    move |data: &[u8], count: u64| {
        let mut sink = 0u32;
        for _ in 0..count {
            sink ^= checksum(std::hint::black_box(data));
        }
        sink
    }
}

/// CRC-32C's polynomial, bit-reflected, for the self-test's reference.
const POLY: u32 = 0x82F6_3B78;

/// The byte-wise table of the self-test's reference: entry `b` is the register after byte `b`
/// from 0. Built here from the polynomial, independent of every entry's own code.
///
/// # Returns
/// The 256 entries.
fn reference_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    for (b, slot) in table.iter_mut().enumerate() {
        let mut r = b as u32;
        for _ in 0..8 {
            // One step of the bitwise CRC: shift right, fold P back in when a bit falls off.
            r = (r >> 1) ^ (POLY & 0u32.wrapping_sub(r & 1));
        }
        *slot = r;
    }
    table
}

/// Checks a batch function before anything is timed: CRC-32C's check value ("123456789" gives
/// 0xE3069283), the CRC-32C of every length from 0 to 4,096 bytes, starting at each of 8
/// alignments, against a table-driven reference, then the XOR rule for counts 0, 2 and 3 at the
/// lengths where the kernels change path.
///
/// The reference checksum of each prefix is carried forward one byte at a time, so the 32,776
/// expected values cost 32,768 table steps; the batch function computes each from scratch. The
/// data is splitmix64 output with a fixed seed of its own, not the timed inputs. All of it takes
/// a few milliseconds, so every process runs it.
///
/// # Arguments
/// * `batch` - the batch function the process is about to time.
///
/// # Returns
/// `Ok(())` when every result matched.
///
/// # Errors
/// A message naming the first length, alignment and count that gave a wrong result, or the
/// reference itself failing CRC-32C's check value (a bug here, never in the entry).
pub fn selftest<B>(batch: B) -> Result<(), String>
where
    B: Fn(&[u8], u64) -> u32,
{
    let table = reference_table();
    let step = |reg: u32, byte: u8| (reg >> 8) ^ table[((reg ^ u32::from(byte)) & 0xFF) as usize];
    let check = !b"123456789".iter().fold(!0u32, |reg, &b| step(reg, b));
    if check != 0xE306_9283 {
        return Err(format!("the self-test's own reference gives 0x{check:08x} for \"123456789\""));
    }
    // CRC-32C's standard check value, from the entry itself, before the random lengths.
    let entry_check = batch(b"123456789", 1);
    if entry_check != 0xE306_9283 {
        return Err(format!("check value: 0x{entry_check:08x}, expected 0xe3069283"));
    }
    // 4,096 bytes from each of 8 starting offsets, so every alignment of the start is tried.
    const LONGEST: usize = 4096;
    let mut state: u64 = 0x5EED_C3C3_2026_1201;
    let data: Vec<u8> = (0..LONGEST + 8)
        .map(|_| {
            // splitmix64, one byte of each output.
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            (z ^ (z >> 31)) as u8
        })
        .collect();
    // The lengths where a 3-way kernel changes path (192- and 1,536-byte blocks, 64-byte groups,
    // quadwords, bytes) and their neighbours, for the counts other than 1.
    const EDGES: [usize; 14] = [0, 1, 7, 8, 63, 64, 65, 191, 192, 193, 1535, 1536, 1537, 4096];
    for offset in 0..8 {
        let mut reg = !0u32;
        for len in 0..=LONGEST {
            let slice = &data[offset..offset + len];
            let expected = !reg;
            let got = batch(slice, 1);
            if got != expected {
                return Err(format!("{len} bytes at offset {offset}: 0x{got:08x}, expected 0x{expected:08x}"));
            }
            if EDGES.contains(&len) {
                // The XOR of an even count of equal checksums is 0, of an odd count the checksum.
                for (count, want) in [(0u64, 0u32), (2, 0), (3, expected)] {
                    let got = batch(slice, count);
                    if got != want {
                        return Err(format!("{len} bytes at offset {offset}, count {count}: 0x{got:08x}, expected 0x{want:08x}"));
                    }
                }
            }
            if len < LONGEST {
                reg = step(reg, data[offset + len]);
            }
        }
    }
    Ok(())
}

/// One thread's share of a cell: its calls and its own measure of its window.
pub struct Stream {
    /// Checksums completed inside the window.
    pub calls: u64,
    /// From the barrier's release to the end of the thread's last call.
    pub seconds: f64,
}

/// Times one cell: `threads` threads run `batch` over their own copy of `input` until the window
/// closes.
///
/// `batch(data, count)` computes `count` checksums of `data`, each a new one, and returns their
/// XOR ([`per_call`] makes one from a single-checksum function). The threads call it back to back
/// on the same buffer, `count` chosen so the stop flag is read every few microseconds, so
/// independent checksums may overlap in the CPU, as they would in a loop over many messages. A
/// thread checks its buffer's checksum (`batch(own, 1)`) before the warm-up and after the window.
///
/// # Arguments
/// * `batch` - the entry's batch function; copied into every thread.
/// * `input` - the bytes to checksum; each thread copies them into a buffer of its own.
/// * `expected` - their CRC-32C, from the driver's reference.
/// * `threads` - worker threads, one per core the process may use.
/// * `window` - how long the timed window stays open.
/// * `warmup` - how long each thread runs before the barrier.
///
/// # Returns
/// Each thread's stream (its calls and its own window) and the bytes allocated by the whole
/// process while the windows were open.
///
/// # Errors
/// A message when a thread's checksum differs from `expected`, before or after the window, or
/// when a thread panicked; no partial result is returned then.
pub fn run_cell<B>(
    batch: B,
    input: &[u8],
    expected: u32,
    threads: usize,
    window: Duration,
    warmup: Duration,
) -> Result<(Vec<Stream>, u64), String>
where
    B: Fn(&[u8], u64) -> u32 + Copy + Send + 'static,
{
    let barrier = Arc::new(Barrier::new(threads + 1));
    let stop = Arc::new(AtomicBool::new(false));
    // A batch takes microseconds at 64 bytes and is one call from 64 KiB up, so the stop flag is
    // read often enough to close the window within one batch, and rarely enough to cost nothing.
    let batch_size = (65_536 / input.len().max(1)).max(1) as u64;
    let shared: Arc<Vec<u8>> = Arc::new(input.to_vec());
    let mut handles = Vec::with_capacity(threads);
    for _ in 0..threads {
        // Each thread gets its own copy of the batch function (B is Copy: a function item, or a
        // closure holding a function pointer).
        let (barrier, stop, shared, batch_fn) = (barrier.clone(), stop.clone(), shared.clone(), batch);
        handles.push(std::thread::spawn(move || -> Result<Stream, String> {
            // The thread's own copy, allocated and written by the thread itself, so each core
            // checksums its own memory, as each request on a server would be its own buffer.
            let own: Vec<u8> = shared.as_slice().to_vec();
            // A batch of one is the buffer's checksum itself.
            let first = batch_fn(&own, 1);
            if first != expected {
                // Still take part in the barrier, so the other threads and the main thread are
                // not left waiting; the error is reported after the window.
                barrier.wait();
                return Err(format!("checksum 0x{first:08x}, expected 0x{expected:08x}"));
            }
            let warm_end = Instant::now() + warmup;
            while Instant::now() < warm_end {
                std::hint::black_box(batch_fn(std::hint::black_box(own.as_slice()), batch_size));
            }
            barrier.wait();
            let start = Instant::now();
            let mut calls = 0u64;
            let mut sink = 0u32;
            while !stop.load(Ordering::Relaxed) {
                // black_box hides the buffer from the compiler at each batch; per_call's loop
                // hides it again at each checksum, so no checksum of the unchanged buffer is
                // computed once and reused: every one must really run.
                sink ^= batch_fn(std::hint::black_box(own.as_slice()), batch_size);
                calls += batch_size;
            }
            let seconds = start.elapsed().as_secs_f64();
            std::hint::black_box(sink);
            let last = batch_fn(&own, 1);
            if last != expected {
                return Err(format!("checksum after the window 0x{last:08x}, expected 0x{expected:08x}"));
            }
            Ok(Stream { calls, seconds })
        }));
    }
    // Everything this thread needs after the window is allocated before it, so the count below
    // holds only what the timed loops allocate.
    let mut streams = Vec::with_capacity(threads);
    let mut problem = None;
    // Read after the barrier: every thread has finished its setup (its own copy of the input is
    // the one allocation each makes), and the timed loops that run from here allocate nothing
    // unless the checksum itself does, which is what the count is for.
    barrier.wait();
    let before = ALLOCATED.load(Ordering::SeqCst);
    std::thread::sleep(window);
    stop.store(true, Ordering::Relaxed);
    for handle in handles {
        match handle.join() {
            Ok(Ok(stream)) => streams.push(stream),
            Ok(Err(message)) => problem = problem.or(Some(message)),
            Err(_) => problem = problem.or(Some("a thread panicked".to_string())),
        }
    }
    let allocated = ALLOCATED.load(Ordering::SeqCst) - before;
    match problem {
        Some(message) => Err(message),
        None => Ok((streams, allocated)),
    }
}

/// Checks `batch` ([`selftest`]), then runs every cell of the command line with it and prints the
/// protocol's lines.
///
/// # Arguments
/// * `options` - the parsed command line.
/// * `header` - the entry's own description (its name, kernel, how it is called and anything it
///   detected), written as JSON members without braces, for example
///   `"entry":"rust","kernel":"3-way"`. The header line adds the self-test, the thread count and
///   the affinity mask.
/// * `batch` - the entry's batch function ([`run_cell`] says what it computes).
///
/// # Returns
/// `Ok(())` once every cell's line is printed.
///
/// # Errors
/// A message for stderr when the self-test fails (nothing is printed on stdout then), an input
/// cannot be read or has the wrong size, or a cell fails.
pub fn run_all<B>(options: &Options, header: &str, batch: B) -> Result<(), String>
where
    B: Fn(&[u8], u64) -> u32 + Copy + Send + 'static,
{
    // Before the header, so a process whose code is wrong prints no line the driver could take
    // for a result.
    selftest(batch).map_err(|e| format!("self-test failed: {e}"))?;
    println!(
        "{{\"type\":\"header\",{header},\"selftest\":\"every length 0-4096 at 8 offsets, counts 0-3\",\"threads\":{},\"affinity\":\"{}\"}}",
        options.threads,
        affinity()
    );
    for (i, &size) in options.sizes.iter().enumerate() {
        let path = std::path::Path::new(&options.inputs).join(format!("{size}.bin"));
        let input = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if input.len() != size {
            return Err(format!("{} holds {} bytes, not {size}", path.display(), input.len()));
        }
        let (streams, allocated) = run_cell(batch, &input, options.expect[i], options.threads, options.window[i], options.warmup[i])
            .map_err(|e| format!("{size} bytes on {} threads: {e}", options.threads))?;
        let mut line = format!("{{\"type\":\"cell\",\"size\":{size},\"threads\":{},\"streams\":[", options.threads);
        for (j, s) in streams.iter().enumerate() {
            let _ = write!(line, "{}{{\"calls\":{},\"seconds\":{:.6}}}", if j > 0 { "," } else { "" }, s.calls, s.seconds);
        }
        // The mask as of this cell, after its warm-up: the driver applies it right after starting
        // the process, so the header's reading can predate it, but a cell's never does.
        let _ = write!(line, "],\"allocatedBytes\":{allocated},\"affinity\":\"{}\"}}", affinity());
        println!("{line}");
    }
    Ok(())
}

/// The process's affinity mask in hex, so the driver can check it confined the process as asked;
/// "unknown" where the OS gives none.
fn affinity() -> String {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentProcess() -> isize;
            fn GetProcessAffinityMask(process: isize, process_mask: *mut usize, system_mask: *mut usize) -> i32;
        }
        let (mut process_mask, mut system_mask) = (0usize, 0usize);
        // SAFETY: both out-pointers are valid locals, and GetCurrentProcess's pseudo-handle needs
        // no closing.
        if unsafe { GetProcessAffinityMask(GetCurrentProcess(), &mut process_mask, &mut system_mask) } != 0 {
            return format!("0x{process_mask:x}");
        }
    }
    "unknown".to_string()
}
