# CRC-32C: the machine code behind the figures

What each entry's compiler, runtime or author made of the checksum, read from the built entries of
AsmFoundation 374e3a2 (the owner's pick "Read the machine code", 2026-12-01). The owner had asked
why the assembly was slower almost everywhere. The figures alone could not say; the code can. It
explains every 64-byte figure of the runs, and why the native entries tie from 1 MiB up.

Read again when an entry, a compiler or a runtime changes: the counts below hold for these builds
only.

## How it was read

| Entry | Tool | What was read |
|---|---|---|
| assembly (both libraries), Rust, the asm harness | `dumpbin /disasm` (Visual Studio 2022, MSVC 14.44) | the built DLLs and executables |
| C# | .NET's own listing: `DOTNET_JitDisasm="LoopBatch BestBatch LoopCrc32C BestCrc32C"`, with the driver's `DOTNET_TC_CallCountingDelayMs=0` | the Tier-1 code each batch function runs in the window, after the entry's warm-up |
| Go | `go tool objdump` (Go 1.27.4) | `main.runCell.func1` and `hash/crc32` in the built entry |
| JavaScript | Node.js 22.14.0, `--print-opt-code --print-opt-code-filter=crc32c` | TurboFan's optimized `crc32c` |
| Python | CPython 3.12.12, `dis` | the bytecode of `crc32c` |

The C# and JavaScript entries ran on an efficiency core (logical CPU 16) to produce their code, away
from the cores the benchmark times; which core runs it does not change the code they compile.

"Taken branches" counts the jumps, calls and returns that are taken along the 64-byte path, from
the timing loop's call to the checksum's return (or through the checksum's code, where it is
inlined). The loop's own branch, when it has one, is not counted.

## 64 bytes: one checksum

| Entry | How the timing loop reaches the checksum | `crc32` per loop step | Taken branches (indirect) |
|---|---|---:|---:|
| `asm` (written for speed, its loop in assembly) | no call: the kernel is inside `crc32c_fast_repeat`'s loop | 8 | 0 |
| `asm-fast-direct` (written for speed) | an indirect call to `crc32c_fast_append` | 8 | 2 (1) |
| `asm-sample-3way` (the sample, no dispatcher) | an indirect call to `crc32c_append_hardware_3way` | 1 | 14 (1) |
| `asm-sample-direct` (the sample) | an indirect call to `crc32c_append`, then its dispatcher's indirect jump | 1 | 14 (2) |
| `asm-sample` (the sample as published 2026-11-27) | an indirect call to a Rust wrapper, its `jmp rax`, then the dispatcher's jump | 1 | 15 (3) |
| `rust` (its loop in Rust) | no call: the compiler inlined the kernel into the loop | 8 | 5 (0) |
| `rust-pointer` (as published 2026-11-27) | an indirect call to `crc32c_hw` | 8 | 7 (1) |
| `csharp-loop` | no call: the JIT inlined `LoopCrc32C` into `LoopBatch` | 1 | 8 (0) |
| `csharp-best` | a call through `BestCrc32C`'s slot, the span handed over through the stack | 1 | 9 (1) |
| `go` | three calls: `crc32.update`, `updateCastagnoli` through a function value, then the assembly `castagnoliSSE42` | 1 | about 20 (1) |
| `javascript` | V8's loop, optimized in the 64-byte cell's worker: no `crc32` instruction, 16 table lookups per 16 bytes | (none) | 173 instructions and 25 branches per 16 bytes |
| `python` | CPython's interpreter: 4 lookups in 16-bit tables per 8 bytes | (none) | 37 bytecodes per 8 bytes |

What the table shows:

- **The call was never the difference.** Rust's entry was called through a function pointer in the
  published run too (`rust-pointer`: one indirect call, 7 taken branches).
- **The difference was the sample's loop.** AsmSdk's sample runs one `crc32` per loop step and
  reaches that path through a jump, two size checks and its dispatcher. Its 64-byte checksum
  takes 15 taken branches, three of them indirect.
- **The kernel written for speed takes none of its own.** A whole 64-byte group falls through,
  eight `crc32` in a row. One `crc32` issues per cycle on the one port that runs it, so the floor
  is 8 cycles a checksum: 362.5 million a second at the 2.9 GHz these cores ran at.
  - Rust's compiler built the same thing from intrinsics: it unrolled the single chain eight
    times. With the timing loop in Rust, it also inlined the kernel into the loop, so no call is
    left.
- **C# at its best is slower than the simple C# loop at 64 bytes,** although both loop once per
  8 bytes. `LoopBatch` has its checksum inlined, while `BestBatch` calls `BestCrc32C` and passes
  the span through a stack slot, which the callee reads back.
- **The simple C# loop pays in its chain:** the JIT zero-extends the 32-bit register
  (`mov r9d, r9d`) before every `crc32`, inside the dependency chain, 4 cycles per 8 bytes
  instead of 3. That is why it runs at about 2 bytes a cycle at 1 MiB (5.75 GB/s at 2.9 GHz).
- **Go pays three calls per checksum,** one through a function value. Both Go functions on the
  way first check their stack. The assembly loop takes two branches per 8 bytes (`JL` not taken,
  `JMP` taken), and the tail ends in three bit tests.
- **JavaScript cannot reach `crc32`.** In the loop V8 optimized for the 64-byte cell, each of the
  16 table lookups is preceded by a bounds check (`cmpl index, 0x100` then `jnc` to a
  deoptimization). V8 keeps the check although every index provably fits: it is a byte, or the
  top 8 bits of a 32-bit word. The loop also checks the typed array's map and spills to the stack
  on every iteration.
  - Each cell runs in a worker of its own, and V8 optimized the 1 MiB cell's worker separately
    into a larger loop. Its instruction count does not fit that cell's measured speed at any
    possible rate, so it is not given here: that listing is not read well enough to count.
- **Python cannot reach `crc32` either.** Each of its 37 bytecodes is a dispatch through the
  interpreter, and every result above 256 is a new `int` object (CPython caches only the small
  ones).

## 1,536-byte blocks: the three lanes

From 1 MiB up the 3-way entries spend their time here:

| Entry | `crc32` per loop iteration | Iterations per block | Merge of the three lanes |
|---|---:|---:|---|
| `asm` (written for speed) | 21 (7 steps of 3 lanes) | 9 | 2 `pclmulqdq`, 2 `crc32`: the sample's merge |
| AsmSdk's sample | 3 | 63 | the same |
| `rust` | 27 (9 steps of 3 lanes) | 7 | the same, in intrinsics |
| `csharp-best` | 3 | 63 | the same, VEX-encoded (`vpclmullqlqdq`) |
| `go` (`castagnoliSSE42Triple`) | 9 (3 steps of 3 lanes) | lanes of 168 or 1,344 bytes, not 512 | lookups in shift tables (`castagnoliShift`), no carry-less multiply |

Every one of them issues one `crc32` per cycle on the one port that runs it. That is the ceiling:
8 bytes a cycle, 23.2 GB/s at 2.9 GHz. They all reach 21.3 to 21.6 GB/s; the merges and the
blocks' edges take the rest. Unrolling the lanes further (seven steps in the assembly, nine in
Rust) does not move it, because the loop's branches were never the limit there. Passing that
ceiling takes another algorithm, one the `crc32` port does not bound (the owner was offered
carry-less folding with VPCLMULQDQ on 2026-12-01 and did not pick it).

## The listings

Each listing follows the 64-byte path in the order it executes. Addresses are replaced by labels,
and comments are added; a jump's target may lie elsewhere in the code, shown here as the next label.

### The assembly written for speed: `crc32c_fast_append` at 64 bytes

From `asm/fast/bin/Release/freestanding/win-x64/crc32c_fast.dll`. `crc32c_fast_repeat` runs the
same instructions inside its loop, without the call:

```nasm
mov     eax, ecx
mov     r10, rdx
mov     r11, r8
not     eax
cmp     r11, 0C0h            ; 192 bytes or more?      no: falls through
jae     blocks
cmp     r11, 40h             ; under 64 bytes?          no: falls through
jb      under64
group:                       ; eight crc32 a step
crc32   rax, qword ptr [r10]
crc32   rax, qword ptr [r10+8]
crc32   rax, qword ptr [r10+10h]
crc32   rax, qword ptr [r10+18h]
crc32   rax, qword ptr [r10+20h]
crc32   rax, qword ptr [r10+28h]
crc32   rax, qword ptr [r10+30h]
crc32   rax, qword ptr [r10+38h]
add     r10, 40h
sub     r11, 40h
cmp     r11, 40h
jae     group                ; another group?           no: falls through
under64:
test    r11, r11
jne     tail                 ; 1-63 bytes left?         no: falls through
not     eax
ret
```

### AsmSdk's sample: `crc32c_append` at 64 bytes

From `asm/lib/crc32c.asm` (the instructions are the source's own), entered from the published
harness's Rust wrapper by `jmp rax`:

```nasm
crc32c_append:
    mov     eax, ecx
    mov     r10, rdx
    mov     r11, r8
    jmp     [rel dispatch]       ; indirect, taken
impl_hardware_3way:
    not     eax
    cmp     r11, 3 * 512
    jb      .done512             ; taken
    cmp     r11, 3 * 64
    jb      .done64              ; taken
    jmp     hardware_rest        ; taken
hardware_rest:
    mov     rcx, r11
    shr     rcx, 3
    jz      .bytes
.qwords:                         ; one crc32 a step
    crc32   rax, qword [r10]
    add     r10, 8
    dec     rcx
    jnz     .qwords              ; taken 7 times
.bytes:
    and     r11d, 7
    jz      .done                ; taken
.done:
    not     eax
    ret
```

### Rust, its loop in Rust: the inlined kernel at 64 bytes

From the built `crc32c-rust.exe`, which holds the kernel four times. One copy is a function of its
own, which the pointer shape (`rust-pointer`) calls. The other three are inlined where the
harness's loops call the kernel, and this is one of them. Each checksum starts by storing and
reloading the slice, which is what `black_box` asks for:

```nasm
mov     qword ptr [rbp+18h], rax     ; the slice, through memory (black_box)
mov     qword ptr [rbp+20h], rcx
mov     r11, qword ptr [rbp+18h]
mov     rdi, qword ptr [rbp+20h]
mov     r10d, 0FFFFFFFFh
cmp     rdi, 600h
jb      small192                     ; taken
small192:
cmp     rdi, 0C0h
jb      single                       ; taken
single:
mov     r15, rdi
shr     r15, 3
je      bytes
mov     esi, r15d
and     esi, 7
cmp     rdi, 40h
jae     unrolled                     ; taken
unrolled:
and     r15d, 18h
mov     r14, r11
group:
crc32   r10, qword ptr [r14]         ; eight crc32 a step
crc32   r10, qword ptr [r14+8]
...                                  ; +10h to +38h
add     r14, 40h
add     r15, -8
jne     group                        ; not taken at 64 bytes
test    rsi, rsi
je      words_done                   ; taken
words_done:
mov     esi, edi
and     esi, 0F8h
add     r11, rsi
and     rdi, 7
je      next_checksum                ; taken
```

### C#: `LoopBatch` (Tier 1), the simple loop inlined

```nasm
G_M000_IG04:                         ; one crc32 a step
       cmp      r10d, 8
       jl       SHORT G_M000_IG13
       mov      r9d, r9d             ; zero-extension inside the chain
       crc32    r9, qword ptr [r8]
       add      r8, 8
       add      r10d, -8
       cmp      r10d, 8
       jge      SHORT G_M000_IG04
```

### C#: `BestBatch` (Tier 1), one call per checksum

```nasm
G_M000_IG06:
       mov      bword ptr [rsp+0x20], rcx    ; the span, through the stack
       mov      dword ptr [rsp+0x28], eax
       lea      rcx, [rsp+0x20]
       call     [AsmFoundation.Benchmarks.Crc32C.Program:BestCrc32C(System.ReadOnlySpan`1[byte]):uint]
       xor      esi, eax
       dec      edi
       jne      SHORT G_M000_IG04
```

and inside `BestCrc32C`, below 192 bytes:

```nasm
G_M000_IG04:                         ; one crc32 a step
       crc32    rdx, qword ptr [rax]
       add      rcx, -8
       add      rax, 8
       cmp      rcx, 8
       jae      SHORT G_M000_IG04
```

### Go: `castagnoliSSE42`, the standard library's assembly, at 64 bytes

After `crc32.update` and the indirect call through `updateCastagnoli`; Go's assembler syntax:

```output
CMPQ CX, $0x8
JL   tail
CRC32 0(SI), AX          ; one crc32 a step
ADDQ $0x8, SI
SUBQ $0x8, CX
JMP  loop                ; taken every step
```

### JavaScript: one of the 16 lookups in V8's optimized loop

```output
movzxbl r9,rdi                   ; the byte
cmpl r9,0x100                    ; bounds check, although a byte always fits
jnc <deoptimize>
movl r9,[rbx+r9*4]               ; the table entry
```

### Python: the 8-byte loop's bytecode

```output
FOR_ITER STORE_FAST LOAD_FAST LOAD_FAST LOAD_CONST BINARY_OP BINARY_OP STORE_FAST LOAD_FAST
LOAD_CONST BINARY_OP STORE_FAST LOAD_FAST LOAD_FAST LOAD_CONST BINARY_OP BINARY_SUBSCR LOAD_FAST
LOAD_FAST LOAD_CONST BINARY_OP BINARY_SUBSCR BINARY_OP LOAD_FAST LOAD_FAST LOAD_CONST BINARY_OP
BINARY_SUBSCR BINARY_OP LOAD_FAST LOAD_FAST LOAD_CONST BINARY_OP BINARY_SUBSCR BINARY_OP STORE_FAST
JUMP_BACKWARD
```
