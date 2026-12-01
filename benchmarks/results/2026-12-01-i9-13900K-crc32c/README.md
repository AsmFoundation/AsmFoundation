# CRC-32C, the assembly written for speed, every loop in its own language, 2026-12-01, Intel Core i9-13900K

The rerun after the owner's question of 2026-12-01: "How come our assembly impl is slower almost
everywhere, are you sure benchmarks are fair?" It was not fair to the assembly at 64 bytes:

- **What was timed as "assembly":** AsmSdk's Crc32C sample, a teaching kernel that runs one
  `crc32` per loop step.
- **Its loop:** it was the one entry timed from another language's loop.

The kernel's [machine-code.md](../../kernels/crc32c/machine-code.md) shows why, from the code. From
the options shown as pages, the owner picked "Asm written for speed", "Loops in own language" and
"Read the machine code". Against the run of 2026-11-27
([`2026-11-27-i9-13900K-crc32c`](../2026-11-27-i9-13900K-crc32c/README.md)):

- **The assembly entry** is the same algorithm written for speed (`kernels/crc32c/asm/fast`), its
  timing loop in assembly.
- **The Rust entry's timing loop** is Rust's own, so its compiler may inline the kernel.
- **Five more entries form a ladder:** from the two shapes timed on 2026-11-27 to today's, one change
  per rung.
- **Every entry the Rust harness times checks itself** at every length from 0 to 4,096 bytes, at 8
  alignments, before anything is timed.

Everything else (the protocol, the inputs, the cores, the guard, the windows) is unchanged. The
kernel's [README](../../kernels/crc32c/README.md) has the entries, the protocol and the ladder.

- `summary.md`: every figure, with each round's spread, the ratio to the assembly and the scaling
  from one core;
- `summary.json`: the same, which the website's charts copy;
- `raw.jsonl`: every line every entry printed, with its round and core count;
- `environment.json`: the tools, the CPUs and the windows;
- `clock.csv`: the timed cores' clock every 5 seconds.

## Setup

- **Machine:** Intel Core i9-13900K, Windows 11 25H2, natively. The timed cores ran at 2.9 GHz:
  1,570 of the 2,219 clock samples (four CPUs every 5 seconds) read 2,900 MHz, and all of them were
  between 2,872 and 2,919.
- **Load:** other Claude Code sessions were working on the machine, a QEMU virtual machine among
  them.
- **Cores:**
  - each run is one process confined to performance cores 1 to 4 (logical CPUs 2, 4, 6 and 8;
    the first one for one core), at High priority with power throttling off;
  - `tools/guard` held their other hyperthreads (3, 5, 7 and 9) with `tpause` waits for the whole
    session.
- **Code:** AsmFoundation 75b0caa.
- **Tools:**
  - the .NET SDK 11.0.100, running the C# entry on .NET 10;
  - Rust 1.97.1;
  - Go 1.27.4;
  - Node.js 22.14.0;
  - CPython 3.12.12;
  - AsmFoundation.Sdk 0.4.0, which built both assembly libraries.
- **Windows:** 64 B and 1 MiB 0.5 s each, 64 MiB 2 s, after a warm-up of 2 s, 0.6 s and 1 s. The C#
  entry runs with `DOTNET_TC_CallCountingDelayMs=0` (the kernel's README says why).
- **Rounds:** 12 entries, each once on each core count per round, in a process of its own. The
  order of the core counts alternates and the entries' order rotates. Rounds took 228 to 260 s, from
  11:23 to 12:10 UTC on 2026-12-01.

## Results

Medians of the 12 rounds. Totals are all cores together; the ratios are to the assembly, round by
round. "Rust through a pointer" is the Rust entry in the shape timed on 2026-11-27.

**64 bytes** (millions of checksums a second):

| Entry | 1 core | 4 cores | vs assembly, 1 core | vs assembly, 4 cores | 4 cores ÷ 1 core | Bytes allocated per call |
|---|---:|---:|---:|---:|---:|---:|
| Assembly, written for speed, loop in assembly | 358 | 1,400 | 1.00x | 1.00x | 3.91x | 0 |
| C#, simple loop | 234 | 921 | 0.65x | 0.67x | 3.94x | 0 |
| C#, at its best | 175 | 713 | 0.49x | 0.50x | 4.15x | 0 |
| Rust, loop in Rust | 358 | 1,382 | 1.00x | 0.99x | 3.86x | 0 |
| Go | 86.4 | 340 | 0.24x | 0.24x | 3.94x | 0 |
| JavaScript (Node.js) | 22.6 | 89.7 | 0.06x | 0.06x | 3.97x | 16.1 |
| Python | 0.21 | 0.808 | 0.00x | 0.00x | 3.88x | not counted |
| Rust through a pointer (as 2026-11-27) | 302 | 1,174 | 0.84x | 0.85x | 3.88x | 0 |

**1 MiB** (GB/s):

| Entry | 1 core | 4 cores | vs assembly, 1 core | vs assembly, 4 cores | 4 cores ÷ 1 core |
|---|---:|---:|---:|---:|---:|
| Assembly, written for speed, loop in assembly | 21.5 | 83.3 | 1.000x | 1.000x | 3.86x |
| C#, simple loop | 5.74 | 22.7 | 0.266x | 0.271x | 3.96x |
| C#, at its best | 21.5 | 84.4 | 0.998x | 1.021x | 3.94x |
| Rust, loop in Rust | 21.4 | 83.2 | 0.999x | 1.002x | 3.92x |
| Go | 21.3 | 83.4 | 0.987x | 0.998x | 3.93x |
| JavaScript (Node.js) | 1.76 | 6.95 | 0.082x | 0.083x | 3.99x |
| Python | 0.00842 | 0.0299 | 0.000x | 0.000x | 3.58x |
| Rust through a pointer (as 2026-11-27) | 21.5 | 84.2 | 1.001x | 1.008x | 3.91x |

**64 MiB from RAM** (time per checksum on each core):

| Entry | 1 core | 4 cores, each | GB/s, 4 cores together | vs assembly, 4 cores |
|---|---:|---:|---:|---:|
| Assembly, written for speed, loop in assembly | 5.29 ms | 7.51 ms | 35.8 | 1.000x |
| C#, simple loop | 11.9 ms | 12.2 ms | 22.0 | 0.609x |
| C#, at its best | 5.21 ms | 7.17 ms | 37.5 | 1.017x |
| Rust, loop in Rust | 5.35 ms | 7.44 ms | 36.1 | 1.003x |
| Go | 5.11 ms | 7.33 ms | 36.6 | 1.000x |
| JavaScript (Node.js) | 70.4 ms | 71.7 ms | 3.74 | 0.103x |
| Python | 8.17 s | 8.89 s | 0.0302 | 0.001x |
| Rust through a pointer (as 2026-11-27) | 5.28 ms | 7.38 ms | 36.4 | 1.007x |

**The ladder** (64 bytes, millions of checksums a second; cycles per checksum at 2.9 GHz on one core):

| Rung | 1 core | Cycles per checksum | Step | 4 cores | 1 MiB, 1 core (GB/s) |
|---|---:|---:|---:|---:|---:|
| 0. AsmSdk's sample through the Rust wrapper (as 2026-11-27) | 110 | 26.3 |  | 424 | 21.5 |
| 1. The sample, called directly | 131 | 22.1 | 1.19x | 509 | 21.5 |
| 2. The sample without its dispatcher | 142 | 20.4 | 1.08x | 559 | 21.5 |
| 3. Written for speed, one call per checksum | 358 | 8.1 | 2.52x | 1,383 | 21.5 |
| 4. Its loop in assembly (`asm`) | 358 | 8.1 | 1.00x | 1,400 | 21.5 |
| Rust through a pointer (as 2026-11-27) | 302 | 9.6 | | 1,174 | 21.5 |
| Rust, loop in Rust | 358 | 8.1 | 1.18x | 1,382 | 21.4 |

**Four cores, each thread** (GB/s per thread, medians over the rounds):

| Entry | Size | Slowest thread | Fastest thread | Spread | One core |
|---|---|---:|---:|---:|---:|
| Assembly, written for speed, loop in assembly | 1 MiB | 20.05 | 21.34 | 5.6% | 21.53 |
| Rust, loop in Rust | 1 MiB | 20.36 | 21.37 | 4.4% | 21.45 |
| C#, at its best | 1 MiB | 20.42 | 21.47 | 4.1% | 21.50 |
| Go | 1 MiB | 20.54 | 21.17 | 3.1% | 21.28 |
| 3. Written for speed, one call per checksum | 1 MiB | 20.30 | 21.36 | 4.5% | 21.51 |
| 0. AsmSdk's sample through the Rust wrapper (as 2026-11-27) | 1 MiB | 20.09 | 21.37 | 5.2% | 21.49 |
| Rust through a pointer (as 2026-11-27) | 1 MiB | 20.69 | 21.30 | 3.4% | 21.54 |
| Assembly, written for speed, loop in assembly | 64 MiB | 8.80 | 9.17 | 3.3% | 12.69 |
| Rust, loop in Rust | 64 MiB | 8.83 | 9.27 | 4.6% | 12.53 |
| C#, at its best | 64 MiB | 9.15 | 9.59 | 3.5% | 12.87 |
| Go | 64 MiB | 9.01 | 9.29 | 1.9% | 13.14 |
| 3. Written for speed, one call per checksum | 64 MiB | 8.57 | 9.17 | 3.5% | 12.77 |
| 0. AsmSdk's sample through the Rust wrapper (as 2026-11-27) | 64 MiB | 8.66 | 8.99 | 2.4% | 12.75 |
| Rust through a pointer (as 2026-11-27) | 64 MiB | 8.81 | 9.28 | 4.6% | 12.72 |

## What they show

- **At 64 bytes the assembly and Rust both reach the floor.**
  - Both run 358 million checksums a second on one core, 8.1 cycles each at 2.9 GHz.
  - A 64-byte checksum is eight `crc32`, and one `crc32` issues per cycle on the one port that runs
    it. So the floor is 8 cycles (362.5 million a second), and with this algorithm neither entry can
    go faster.
  - On four cores they stay tied: the assembly 1,400 million, Rust 1,382 (paired 0.994x, ahead of
    the assembly in 4 of 12 rounds).
- **What each change was worth** (the ladder at 64 bytes, one core):
  - without the Rust wrapper, 1.19x (110 to 131 million);
  - without the dispatcher, 1.08x (to 142);
  - the code written for speed, 2.52x (to 358): eight `crc32` a step and no taken branch inside the
    kernel. By far the largest step;
  - the loop in assembly, 1.00x (358 to 358). With the kernel written for speed, a call per
    checksum costs nothing measurable at 64 bytes (on four cores 1,383 against 1,400 million).
  - Rust's loop in Rust, against Rust through a pointer: 1.18x (302 to 358). Its compiler had
    unrolled the chain already; inlining removed the call.
  - **So the assembly of 2026-11-27 was slower because it was the teaching sample** (rung 0, 110
    million, 26.3 cycles), not because of the language or the call.
- **C# stays where it was.**
  - The simple loop does 234 million: its checksum is inlined, but it runs one `crc32` a step,
    with a zero-extension in the chain.
  - C# at its best does 175: a call per checksum, the span through the stack, and a loop of one
    `crc32` a step below 192 bytes.
  - Go, 86.4 million, makes three calls per checksum. [machine-code.md](../../kernels/crc32c/machine-code.md)
    has the listings.
- **From 1 MiB up the native entries tie.**
  - On one core the assembly, C# at its best, Rust and Go run 21.3 to 21.5 GB/s; the `crc32` port
    allows 23.2 at 2.9 GHz.
  - Unrolling the lanes did not move the assembly at this size: one `crc32` a cycle was already the
    limit. Passing it would take another algorithm, which the owner was offered and did not pick.
- **The four-core gap of 2026-11-27 did not recur.**
  - Then the assembly trailed C# at its best and Go by 5% at 1 MiB, in 11 of 12 rounds, and the
    threads of the two Rust-harness entries lost speed that C#'s and Go's kept.
  - Now, at 1 MiB on four cores:
    - Rust and Go tie with the assembly (paired 1.002x and 0.998x, each ahead in 6 of 12 rounds);
    - C# at its best is ahead by 2.1% in the median, in 9 of 12 rounds, with rounds from 5% behind
      to 11% ahead;
    - at 64 MiB it is ahead by 1.7%, in 8 of 12.
  - The Rust-harness entries' threads now spread like the others' (slowest against fastest
    thread: assembly 5.6%, Rust 4.4%, C# at its best 4.1%, Go 3.1%; on 2026-11-27 11.2, 8.1, 5.6
    and 4.6).
  - Rung 0, the 2026-11-27 call shape timed from the reworked harness, reaches 82.6 GB/s, tied
    with the assembly (0.998x).
  - What closed the gap is not separated by this run: the reworked harness, or a machine that
    loaded differently.
- **From RAM every entry was slower than on 2026-11-27,** and by about the same share, so the order
  holds:
  - the assembly 5.29 against 4.82 ms per checksum on one core, and 35.8 against 40.5 GB/s together
    on four;
  - Python lost the most: 8.17 against 5.92 s at 64 MiB, and 8.4 against 11.3 MB/s at 1 MiB. Its
    10 MB of tables live in the L3, which other work shares. That is an inference from the sizes,
    not a measurement of the misses.
  - Compare entries within one run, not figures across runs.
- **Bytes allocated per call** are unchanged: JavaScript 16.1 at 64 bytes (V8 boxes the 32-bit
  result), every compiled entry 0, Python not counted.
- **Every entry scales 3.86 to 4.15 times from one core to four at 64 bytes.**

## Not comparable

- **With the run of 2026-11-27, figure for figure:**
  - its "Assembly" is rung 0 here and its "Rust" is "Rust through a pointer";
  - its figures from RAM came from a machine whose memory was less loaded.
  - The C#, Go, JavaScript and Python entries are the same code in both runs.
- **With AsmSdk's own Crc32C runs** (`samples/Crc32C.Bench/results` in AsmSdk): those called the
  assembly from C# through P/Invoke, pinned threads instead of whole processes, and held the
  siblings with a guard spinning on `pause`.
- **With the other charts on the Benchmarks page:** KvAsm's and GrpcAsm's runs were made in Linux
  containers.
