; =============================================================================
; crc32c_fast.asm - CRC-32C written for speed: the benchmarks' assembly entry
; (the owner's pick "Asm written for speed", 2026-12-01). x86-64, any OS the
; SDK builds for; the benchmark runs it on Windows.
;
; Same algorithm as AsmSdk's Crc32C sample (../lib/crc32c.asm, vendored
; unchanged): three crc32 chains per block, merged with PCLMULQDQ, on
; 1,536-byte blocks, then 192-byte blocks, then a single chain. What differs is
; only how the code is laid out, each change measured on its own in the
; benchmark's ladder:
;   - the single chain runs eight crc32 per loop step (64 bytes), where the
;     sample runs one: at 64 bytes the sample's checksum took 15 taken branches
;     from the caller's call to its return, Rust's compiled one 7;
;   - the three lanes run seven steps per loop iteration (21 crc32), so the
;     192-byte block is straight-line code and the 1,536-byte one loops 9
;     times instead of 63;
;   - a checksum that is a whole number of 64-byte groups takes no taken
;     branch inside the kernel: the 3-way blocks and the 1-63-byte tail sit out
;     of line, after the function's return;
;   - no dispatcher: each export IS the path. crc32c_fast_supported() tells
;     the caller once whether this CPU can run it; the exports check nothing.
;
; Exports (crc32c_fast.map):
;     uint32_t crc32c_fast_append(uint32_t crc, const uint8_t* data, size_t length);
;     uint32_t crc32c_fast_repeat(const uint8_t* data, size_t length, uint64_t count);
;     int32_t  crc32c_fast_supported(void);
; crc32c_fast_repeat is the benchmark's "loop in assembly" (the owner's pick
; "Loops in own language"): count checksums of the same data, each from a new
; checksum, their XOR returned, as the C# entry's batch function returns the
; XOR of its checksums. Every checksum is computed in full from memory: no
; result is reused or hoisted, so successive checksums only overlap in the
; CPU, as they do in every other entry's loop.
;
; Footgun: calling crc32c_fast_append or crc32c_fast_repeat on a CPU without
; SSE4.2 and PCLMULQDQ faults (an illegal-instruction exception on Windows,
; SIGILL elsewhere). Call crc32c_fast_supported() first.
;
; Register use inside the kernel is the sample's private convention: eax the
; raw (inverted) CRC register, r10 the data, r11 the bytes left; rcx, rdx, r8,
; r9 and xmm0-xmm2 as scratch. All of these are volatile in both the Microsoft
; x64 and the System V conventions, so crc32c_fast_append saves nothing.
; =============================================================================

default rel
bits 64

%include "asmsdk.inc"

; CRC-32C's polynomial, bit-reflected (Castagnoli 0x1EDC6F41 written backwards).
%define CRC32C_POLY             0x82F63B78

; cpuid leaf 1, ECX: the feature bits the kernel needs.
%define CPUID_ECX_PCLMULQDQ     1
%define CPUID_ECX_SSE42         20

; -----------------------------------------------------------------------------
; X_POW n - assigns CRC32C_XPOW the polynomial x^n mod P, bit-reflected (bit 31
; holds x^0), computed at assembly time: n steps of the bitwise CRC (shift
; right, fold P back in when a bit falls off). The sample's macro, unchanged.
; @param  %1  the exponent n (n >= 0)
; -----------------------------------------------------------------------------
%macro X_POW 1
    %assign CRC32C_XPOW 0x80000000
    %rep %1
        %assign CRC32C_XPOW (CRC32C_XPOW >> 1) ^ (CRC32C_POLY & -(CRC32C_XPOW & 1))
    %endrep
%endmacro

; -----------------------------------------------------------------------------
; THREE_WAY lane - runs the 3-lane kernel over every whole block of 3 * lane
; bytes left, then falls through with the rest. The sample's algorithm and
; merge (see ../lib/crc32c.asm for the derivation):
;     crc = crc32_u64(c2, last8 xor clmul(c0, K_2lane) xor clmul(c1, K_lane))
; with the lanes' steps unrolled seven at a time.
;
; @param  %1      lane: bytes per lane; (lane / 8 - 1) must be a multiple of 7
;                 (true for 512 and 64, the two lanes used)
; in/out  eax     the raw CRC register (upper half of rax zero)
; in/out  r10     the data; advanced past the blocks processed
; in/out  r11     bytes left; reduced by the blocks processed
; Clobbers rcx, rdx, r8, r9, xmm0, xmm1, xmm2 (all volatile on every OS).
; Needs the constant k_lane<lane> (two quadwords: K for two lanes, K for one).
; -----------------------------------------------------------------------------
%macro THREE_WAY 1
    %if ((%1 / 8 - 1) % 7) != 0 || (%1 % 8) != 0
        %error "THREE_WAY: lane / 8 - 1 must be a multiple of 7"
    %endif
    cmp     r11, 3 * %1
    jb      %%done
    movdqa  xmm0, [rel k_lane%1]
%%block:
    xor     r8d, r8d                        ; lane 1 starts from 0
    xor     r9d, r9d                        ; lane 2 starts from 0
    mov     ecx, (%1 / 8 - 1) / 7           ; iterations of seven steps
%%lanes:
    ; Seven steps of the three independent chains: 21 crc32 that issue one a
    ; cycle, as in the sample, with one loop branch instead of seven.
    %assign CRC32C_OFF 0
    %rep 7
        crc32   rax, qword [r10 + CRC32C_OFF]               ; lane 0
        crc32   r8, qword [r10 + %1 + CRC32C_OFF]           ; lane 1
        crc32   r9, qword [r10 + 2 * %1 + CRC32C_OFF]       ; lane 2
        %assign CRC32C_OFF CRC32C_OFF + 8
    %endrep
    add     r10, 56
    dec     ecx
    jnz     %%lanes

    ; r10 = block + lane - 8: the last 8 bytes of lane 0.
    crc32   rax, qword [r10]                ; lane 0 complete: c0
    crc32   r8, qword [r10 + %1]            ; lane 1 complete: c1
    movq    xmm1, rax
    movq    xmm2, r8
    pclmulqdq xmm1, xmm0, 0x00              ; c0 * x^(8 * 2 lane - 33)
    pclmulqdq xmm2, xmm0, 0x10              ; c1 * x^(8 * lane - 33)
    pxor    xmm1, xmm2
    movq    rdx, xmm1
    xor     rdx, qword [r10 + 2 * %1]       ; folded into lane 2's last 8 bytes
    crc32   r9, rdx                         ; lane 2 complete: the block's CRC
    mov     eax, r9d

    add     r10, 2 * %1 + 8                 ; to the next block
    sub     r11, 3 * %1
    cmp     r11, 3 * %1
    jae     %%block
%%done:
%endmacro

; -----------------------------------------------------------------------------
; KERNEL_INLINE name - the checksum's in-line part: below 192 bytes the single
; chain, eight crc32 a step, falling through when no tail is left. Blocks of
; 192 bytes or more and a 1-63-byte tail jump to KERNEL_OUTLINE's code, which
; must follow (after the function's return) with the same name.
;
; Labels are "..@<name>_...": unique per expansion, and NASM keeps "..@" labels
; out of local-label scoping, so the function's own ".label"s still work. (A
; NASM context cannot be used here: FUNCTION/RETURN keep their state in one.)
; @param  %1      a name unique in the file, shared with KERNEL_OUTLINE
; in      eax     the raw CRC register (inverted checksum), upper half of rax zero
; in      r10     the data
; in      r11     its length in bytes
; out     eax     the raw CRC register after the data (not yet inverted)
; Clobbers rcx, rdx, r8, r9, r10, r11, xmm0-xmm2.
; -----------------------------------------------------------------------------
%macro KERNEL_INLINE 1
    cmp     r11, 3 * 64
    jae     ..@%1_blocks                    ; 192 bytes or more: 3-way first, out of line
..@%1_small:
    cmp     r11, 64
    jb      ..@%1_under64
..@%1_group:
    crc32   rax, qword [r10]
    crc32   rax, qword [r10 + 8]
    crc32   rax, qword [r10 + 16]
    crc32   rax, qword [r10 + 24]
    crc32   rax, qword [r10 + 32]
    crc32   rax, qword [r10 + 40]
    crc32   rax, qword [r10 + 48]
    crc32   rax, qword [r10 + 56]
    add     r10, 64
    sub     r11, 64
    cmp     r11, 64
    jae     ..@%1_group
..@%1_under64:
    test    r11, r11
    jnz     ..@%1_tail                      ; 1-63 bytes left: out of line
..@%1_done:
%endmacro

; -----------------------------------------------------------------------------
; KERNEL_OUTLINE name - the out-of-line parts of KERNEL_INLINE name: the tail
; (whole quadwords, then single bytes) and the 3-way blocks. Place it where no
; code falls into it: after the function's return.
; @param  %1      the name given to KERNEL_INLINE
; -----------------------------------------------------------------------------
%macro KERNEL_OUTLINE 1
..@%1_tail:
    mov     ecx, r11d
    shr     ecx, 3                          ; 0-7 whole quadwords
    jz      ..@%1_bytes
..@%1_qwords:
    crc32   rax, qword [r10]
    add     r10, 8
    dec     ecx
    jnz     ..@%1_qwords
..@%1_bytes:
    and     r11d, 7                         ; 0-7 bytes
    jz      ..@%1_done
..@%1_byte:
    crc32   eax, byte [r10]
    inc     r10
    dec     r11d
    jnz     ..@%1_byte
    jmp     ..@%1_done
..@%1_blocks:
    THREE_WAY 512                           ; 1,536-byte blocks
    THREE_WAY 64                            ; then 192-byte blocks
    jmp     ..@%1_small                     ; then the single chain for the rest
%endmacro

section .text

; -----------------------------------------------------------------------------
; crc32c_fast_append - the CRC-32C of data, continued from crc. zlib's
; convention, as the sample's crc32c_append: 0 starts a checksum, a previous
; result continues it.
; Needs SSE4.2 and PCLMULQDQ, not checked here (crc32c_fast_supported).
; @param  ARG1d  crc: 0 for a new checksum, or a previous result to continue
; @param  ARG2   data (may be anything when the length is 0)
; @param  ARG3   length in bytes
; @returns eax = the checksum
; -----------------------------------------------------------------------------
PROTO uint32_t crc32c_fast_append(uint32_t crc, const uint8_t* data, size_t length)
FUNCTION crc32c_fast_append, 3
    mov     eax, ARG1d
    mov     r10, ARG2
    mov     r11, ARG3
    not     eax                             ; the register runs inverted
    KERNEL_INLINE append
    not     eax
    RETURN
    KERNEL_OUTLINE append
ENDFUNCTION

; -----------------------------------------------------------------------------
; crc32c_fast_repeat - count checksums of data, each a new one (from 0), their
; XOR returned: the benchmark's timing loop written in assembly, with the
; kernel in it instead of a call per checksum.
; XOR of an even count of equal checksums is 0, of an odd count the checksum
; itself, which is how the harness checks this function's result.
; Needs SSE4.2 and PCLMULQDQ, not checked here (crc32c_fast_supported).
; @param  ARG1   data (may be anything when the length is 0)
; @param  ARG2   length in bytes
; @param  ARG3   count: how many checksums; 0 returns 0
; @returns eax = the XOR of the count checksums
; Saves rbx, r12, r13 and r14 (callee-saved on every OS), which hold the loop's
; state while the kernel uses the volatile registers.
; -----------------------------------------------------------------------------
PROTO uint32_t crc32c_fast_repeat(const uint8_t* data, size_t length, uint64_t count)
FUNCTION crc32c_fast_repeat, 3, rbx, r12, r13, r14
    ; Copied out first: on System V ARG3 is rdx, which the kernel clobbers.
    mov     rbx, ARG1
    mov     r12, ARG2
    mov     r13, ARG3
    xor     r14d, r14d                      ; the XOR of the checksums so far
    test    r13, r13
    jz      .done
.next:
    mov     eax, 0xFFFFFFFF                 ; a new checksum: crc 0, inverted
    mov     r10, rbx
    mov     r11, r12
    KERNEL_INLINE repeat
    not     eax
    xor     r14d, eax
    dec     r13
    jnz     .next
.done:
    mov     eax, r14d
    RETURN
    KERNEL_OUTLINE repeat
ENDFUNCTION

; -----------------------------------------------------------------------------
; crc32c_fast_supported - whether this CPU has what the other two exports need.
; @returns eax = 1 with SSE4.2 and PCLMULQDQ, else 0
; cpuid writes ebx, which FUNCTION saves (callee-saved on every OS).
; -----------------------------------------------------------------------------
PROTO int32_t crc32c_fast_supported(void)
FUNCTION crc32c_fast_supported, 0, rbx
    mov     eax, 1
    cpuid                                   ; ecx = feature flags
    xor     eax, eax
    bt      ecx, CPUID_ECX_SSE42
    jnc     .no
    bt      ecx, CPUID_ECX_PCLMULQDQ
    jnc     .no
    mov     eax, 1
.no:
    RETURN
ENDFUNCTION

section .rodata
align 16
; The merge constants of each lane size: x^(8 * 2 lane - 33) for lane 0's
; register (PCLMULQDQ's 0x00 picks the low quadword) and x^(8 * lane - 33) for
; lane 1's (0x10 picks the high one), computed at assembly time as the sample
; does, so a typo cannot make them disagree with the algorithm.
X_POW 8 * 2 * 512 - 33
%assign CRC32C_K2 CRC32C_XPOW
X_POW 8 * 512 - 33
k_lane512:  dq CRC32C_K2, CRC32C_XPOW
X_POW 8 * 2 * 64 - 33
%assign CRC32C_K2 CRC32C_XPOW
X_POW 8 * 64 - 33
k_lane64:   dq CRC32C_K2, CRC32C_XPOW

%ifdef LINUX
section .note.GNU-stack noalloc noexec nowrite progbits
%endif
