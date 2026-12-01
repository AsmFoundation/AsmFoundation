//! The assembly entries' harness: loads a CRC-32C library built by AsmFoundation.Sdk and times one
//! of its exports with the kernel's protocol (`common/harness.rs`, shared with the Rust entry).
//!
//! Two libraries are timed: `../lib`, AsmSdk's Crc32C sample vendored unchanged, and `../fast`, the
//! same algorithm written for speed (`crc32c_fast.asm`; the owner's pick "Asm written for speed",
//! 2026-12-01). Three ways of calling them, which the benchmark's ladder compares (`--call`):
//!
//! - `pointer`: the shape timed until 2026-12-01. The harness's loop calls a Rust wrapper through
//!   a function pointer it cannot see through; the wrapper reads the library's function from a
//!   `OnceLock` and tail-jumps to it. One more hop than any other entry made.
//! - `direct`: the harness's loop calls the export through its pointer, once per checksum: what any
//!   native program pays to call a library, and the shape the Rust entry had until 2026-12-01.
//! - `repeat`: the export is a batch function written in assembly (`crc32c_fast_repeat`): the
//!   timing loop itself is assembly, as the C# entry's is C# (the owner's pick "Loops in own
//!   language").
//!
//! No call crosses a foreign-function layer: no marshalling, no GC transition.
//!
//! Options besides the protocol's: `--library <path>` (required), `--function <export>` (default
//! `crc32c_append`, the sample's dispatcher) and `--call pointer|direct|repeat` (default `pointer`).
//! `pointer` and `direct` need an export with `crc32c_append`'s signature, `repeat` one with
//! `crc32c_fast_repeat`'s.

#[path = "../../../common/harness.rs"]
mod harness;

#[global_allocator]
static ALLOCATOR: harness::Counting = harness::Counting;

use std::ffi::{CString, c_void};
use std::sync::OnceLock;

/// `uint32_t f(uint32_t crc, const uint8_t* data, size_t length)`: the checksum of `data` continued
/// from `crc` (0 for a new one). The sample's `crc32c_append` and `crc32c_append_*` paths, and
/// `crc32c_fast_append`.
type Append = unsafe extern "C" fn(u32, *const u8, usize) -> u32;

/// `uint32_t crc32c_fast_repeat(const uint8_t* data, size_t length, uint64_t count)`: the XOR of
/// `count` checksums of `data`, each a new one, the loop written in assembly.
type Repeat = unsafe extern "C" fn(*const u8, usize, u64) -> u32;

/// `int32_t crc32c_implementation(void)`: the path the sample's dispatcher picked
/// (`include/crc32c.inc`: 1 portable, 2 one chain, 3 three-way), reported in the header.
type Implementation = unsafe extern "C" fn() -> i32;

/// The export the `pointer` shape's wrapper calls, set once before any thread starts.
static APPEND: OnceLock<Append> = OnceLock::new();

/// The `pointer` shape's wrapper, exactly the harness's checksum function until 2026-12-01.
///
/// # Arguments
/// * `data` - the bytes to checksum.
///
/// # Returns
/// The CRC-32C of `data`, a new checksum.
///
/// # Panics
/// When `main` has not set [`APPEND`], which it always does before any call.
fn crc32c(data: &[u8]) -> u32 {
    // OnceLock::get is a load and a branch the CPU predicts every time; main sets it first.
    let append = APPEND.get().expect("main loads the library before timing");
    // SAFETY: the export reads exactly data.len() bytes from data.as_ptr(), which the slice owns.
    unsafe { append(0, data.as_ptr(), data.len()) }
}

/// How the harness's loop reaches the checksum (`--call`).
#[derive(Clone, Copy)]
enum Call {
    /// Through an opaque pointer to [`crc32c`], which tail-jumps to the export.
    Pointer,
    /// Through the export's own pointer, once per checksum.
    Direct,
    /// Once per batch, into a loop written in assembly.
    Repeat,
}

impl Call {
    /// The option's spelling, for the header line.
    ///
    /// # Returns
    /// `pointer`, `direct` or `repeat`.
    fn name(self) -> &'static str {
        match self {
            Call::Pointer => "pointer",
            Call::Direct => "direct",
            Call::Repeat => "repeat",
        }
    }
}

/// Loads `path` and finds the export `name` in it.
///
/// The library stays loaded for the life of the process: nothing unloads it.
///
/// # Arguments
/// * `path` - the library file (crc32c.dll or crc32c_fast.dll).
/// * `name` - the export.
///
/// # Returns
/// The export's address, never null.
///
/// # Errors
/// A message naming the library that could not be loaded, or the export it lacks.
fn load(path: &str, name: &str) -> Result<*const c_void, String> {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn LoadLibraryW(name: *const u16) -> isize;
            fn GetProcAddress(module: isize, name: *const u8) -> *const c_void;
        }
        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: `wide` is a NUL-terminated UTF-16 path that outlives the call. Loading an
        // already loaded library returns the same module and only counts a reference.
        let module = unsafe { LoadLibraryW(wide.as_ptr()) };
        if module == 0 {
            return Err(format!("cannot load {path}"));
        }
        let cname = CString::new(name).map_err(|_| format!("the export name {name:?} holds a NUL"))?;
        // SAFETY: `cname` is NUL-terminated, and `module` is the library just loaded, which stays
        // loaded for the life of the process.
        let address = unsafe { GetProcAddress(module, cname.as_ptr().cast()) };
        if address.is_null() {
            return Err(format!("{path} has no export {name}"));
        }
        Ok(address)
    }
    #[cfg(not(windows))]
    {
        let _ = (path, name, CString::default());
        Err("this harness is written for Windows, where the benchmark runs".to_string())
    }
}

/// Exits with `code` after writing `message` to stderr.
///
/// # Arguments
/// * `message` - what went wrong.
/// * `code` - 2 for a wrong command line, 1 for anything else.
fn fail(message: &str, code: i32) -> ! {
    eprintln!("{message}");
    std::process::exit(code);
}

/// Loads the library, checks the CPU and the check value, then runs the protocol (whose self-test
/// checks every length before anything is timed).
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options = harness::parse(&args).unwrap_or_else(|e| fail(&e, 2));
    let (mut library, mut function, mut call) = (None, "crc32c_append".to_string(), Call::Pointer);
    for (name, value) in &options.extra {
        match name.as_str() {
            "--library" => library = Some(value.clone()),
            "--function" => function = value.clone(),
            "--call" => {
                call = match value.as_str() {
                    "pointer" => Call::Pointer,
                    "direct" => Call::Direct,
                    "repeat" => Call::Repeat,
                    other => fail(&format!("--call {other}: pointer, direct or repeat"), 2),
                }
            }
            other => fail(&format!("unknown option {other}"), 2),
        }
    }
    let library = library.unwrap_or_else(|| fail("the asm entry needs --library <path>", 2));
    // Only the sample's crc32c_append checks the CPU (its dispatcher); every other export runs
    // crc32 and pclmulqdq unchecked and would fault without them.
    if function != "crc32c_append" && !(is_x86_feature_detected!("sse4.2") && is_x86_feature_detected!("pclmulqdq")) {
        fail(&format!("{function} needs SSE4.2 and PCLMULQDQ"), 1);
    }
    let address = load(&library, &function).unwrap_or_else(|e| fail(&e, 1));
    let file = std::path::Path::new(&library).file_name().map_or(library.clone(), |f| f.to_string_lossy().into_owned());
    // The sample's dispatcher reports the path it picked; the other exports are a path themselves.
    let path = if function == "crc32c_append" {
        let implementation = load(&library, "crc32c_implementation").unwrap_or_else(|e| fail(&e, 1));
        // SAFETY: crc32c_implementation has exactly this C signature (the sample's PROTO line).
        let implementation = unsafe { std::mem::transmute::<*const c_void, Implementation>(implementation) };
        // SAFETY: a call with no arguments that only reads the CPU's features.
        match unsafe { implementation() } {
            3 => ", dispatcher path three-way",
            2 => ", dispatcher path one chain",
            1 => ", dispatcher path portable",
            _ => ", dispatcher path unknown",
        }
    } else {
        ""
    };
    let header = format!("\"entry\":\"asm\",\"kernel\":\"{file} {function}{path}\",\"call\":\"{}\"", call.name());

    let result = match call {
        Call::Pointer => {
            // SAFETY: the export has crc32c_append's C signature (checked by the self-test's first
            // call, which would return garbage otherwise).
            let append = unsafe { std::mem::transmute::<*const c_void, Append>(address) };
            if APPEND.set(append).is_err() {
                fail("the library was loaded twice", 1);
            }
            // black_box makes the pointer opaque, so the loop calls the wrapper indirectly, as the
            // harness's fn(&[u8]) -> u32 parameter made it do until 2026-12-01.
            let wrapper = std::hint::black_box(crc32c as fn(&[u8]) -> u32);
            harness::run_all(&options, &header, harness::per_call(wrapper))
        }
        Call::Direct => {
            // SAFETY: as above.
            let append = unsafe { std::mem::transmute::<*const c_void, Append>(address) };
            // SAFETY (inside): the export reads exactly data.len() bytes from data.as_ptr().
            let checksum = move |data: &[u8]| unsafe { append(0, data.as_ptr(), data.len()) };
            harness::run_all(&options, &header, harness::per_call(checksum))
        }
        Call::Repeat => {
            // SAFETY: the export has crc32c_fast_repeat's C signature (checked by the self-test,
            // which also checks the XOR rule of counts 0, 2 and 3).
            let repeat = unsafe { std::mem::transmute::<*const c_void, Repeat>(address) };
            // SAFETY (inside): the export reads data.len() bytes from data.as_ptr(), count times.
            let batch = move |data: &[u8], count: u64| unsafe { repeat(data.as_ptr(), data.len(), count) };
            harness::run_all(&options, &header, batch)
        }
    };
    if let Err(e) = result {
        fail(&e, 1);
    }
}
