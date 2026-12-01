# CRC-32C, 12 paired rounds, 2026-12-01 11:23 to 12:10 UTC

13th Gen Intel(R) Core(TM) i9-13900K; cores = processes confined to logical CPUs 2,4,6,8, the first N for N cores, siblings 3,5,7,9 guarded.
Tools: dotnet 11.0.100; cargo cargo 1.97.1 (c980f4866 2026-06-30); rustc rustc 1.97.1 (8bab26f4f 2026-07-14); go go version go1.27.4 windows/amd64; node v22.14.0; python Python 3.12.12.

Medians over the rounds. Throughput is all cores together; "per call" is one call's time on its core while the others run; "vs asm" is the median of the per-round ratios to the assembly (above 1: faster than the assembly); "x1 core" the median of the per-round ratios to the same entry on one core; allocated is bytes per call (n/a: the runtime keeps no count).

## 64 B

| Entry | Cores | Calls/s | GB/s | Per call | Lowest to highest round, calls/s | vs asm | x1 core | Allocated per call |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Assembly, written for speed, loop in assembly | 1 | 358M | 22.9 | 2.79 ns | 355M to 359M | 1.000x |  | 0 B |
| C#, simple loop | 1 | 234M | 15.0 | 4.27 ns | 233M to 234M | 0.653x |  | 0 B |
| C#, at its best | 1 | 175M | 11.2 | 5.73 ns | 162M to 181M | 0.491x |  | 0 B |
| Rust, loop in Rust | 1 | 358M | 22.9 | 2.80 ns | 356M to 359M | 1.000x |  | 0 B |
| Go | 1 | 86.4M | 5.53 | 11.6 ns | 85.8M to 86.6M | 0.241x |  | 2.46E-06 B |
| JavaScript (Node.js) | 1 | 22.6M | 1.45 | 44.2 ns | 21.4M to 22.7M | 0.063x |  | 16.1 B |
| Python | 1 | 210k | 0.0134 | 4.77 us | 194k to 211k | 0.001x |  | n/a |
| Ladder 0: AsmSdk's sample through the Rust wrapper (as published 2026-11-27) | 1 | 110M | 7.05 | 9.08 ns | 105M to 111M | 0.308x |  | 0 B |
| Ladder 1: the sample's crc32c_append, called directly | 1 | 131M | 8.41 | 7.61 ns | 129M to 132M | 0.367x |  | 0 B |
| Ladder 2: the sample's 3-way export, no dispatcher | 1 | 142M | 9.09 | 7.04 ns | 140M to 142M | 0.397x |  | 0 B |
| Ladder 3: written for speed, one call per checksum | 1 | 358M | 22.9 | 2.80 ns | 357M to 359M | 0.999x |  | 0 B |
| Rust through a function pointer (as published 2026-11-27) | 1 | 302M | 19.3 | 3.31 ns | 300M to 303M | 0.845x |  | 0 B |
| Assembly, written for speed, loop in assembly | 4 | 1.40G | 89.6 | 2.86 ns | 1.29G to 1.43G | 1.000x | 3.91x | 0 B |
| C#, simple loop | 4 | 921M | 58.9 | 4.34 ns | 880M to 962M | 0.670x | 3.94x | 0 B |
| C#, at its best | 4 | 713M | 45.6 | 5.61 ns | 667M to 741M | 0.504x | 4.15x | 0 B |
| Rust, loop in Rust | 4 | 1.38G | 88.5 | 2.89 ns | 1.33G to 1.43G | 0.994x | 3.86x | 0 B |
| Go | 4 | 340M | 21.7 | 11.8 ns | 282M to 345M | 0.241x | 3.94x | 6.41E-07 B |
| JavaScript (Node.js) | 4 | 89.7M | 5.74 | 44.6 ns | 84.3M to 90.5M | 0.064x | 3.97x | 16.1 B |
| Python | 4 | 808k | 0.0517 | 4.95 us | 721k to 828k | 0.001x | 3.88x | n/a |
| Ladder 0: AsmSdk's sample through the Rust wrapper (as published 2026-11-27) | 4 | 424M | 27.2 | 9.42 ns | 386M to 442M | 0.310x | 3.84x | 0 B |
| Ladder 1: the sample's crc32c_append, called directly | 4 | 509M | 32.6 | 7.86 ns | 451M to 523M | 0.363x | 3.88x | 0 B |
| Ladder 2: the sample's 3-way export, no dispatcher | 4 | 559M | 35.8 | 7.16 ns | 521M to 569M | 0.399x | 3.94x | 0 B |
| Ladder 3: written for speed, one call per checksum | 4 | 1.38G | 88.5 | 2.89 ns | 1.26G to 1.43G | 0.997x | 3.87x | 0 B |
| Rust through a function pointer (as published 2026-11-27) | 4 | 1.17G | 75.1 | 3.41 ns | 1.04G to 1.22G | 0.846x | 3.88x | 0 B |

## 1 MiB

| Entry | Cores | Calls/s | GB/s | Per call | Lowest to highest round, calls/s | vs asm | x1 core | Allocated per call |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Assembly, written for speed, loop in assembly | 1 | 20.5k | 21.5 | 48.7 us | 19.9k to 20.6k | 1.000x |  | 0 B |
| C#, simple loop | 1 | 5.47k | 5.74 | 183 us | 5.21k to 5.48k | 0.266x |  | 0 B |
| C#, at its best | 1 | 20.5k | 21.5 | 48.8 us | 20.0k to 20.6k | 0.998x |  | 0 B |
| Rust, loop in Rust | 1 | 20.5k | 21.4 | 48.9 us | 18.3k to 20.6k | 0.999x |  | 0 B |
| Go | 1 | 20.3k | 21.3 | 49.3 us | 20.1k to 20.3k | 0.987x |  | 0 B |
| JavaScript (Node.js) | 1 | 1.68k | 1.76 | 596 us | 1.62k to 1.68k | 0.082x |  | 24.5 B |
| Python | 1 | 8.03 | 0.00842 | 125 ms | 7.40 to 8.44 | 0.000x |  | n/a |
| Ladder 0: AsmSdk's sample through the Rust wrapper (as published 2026-11-27) | 1 | 20.5k | 21.5 | 48.8 us | 18.7k to 20.6k | 0.998x |  | 0 B |
| Ladder 1: the sample's crc32c_append, called directly | 1 | 20.5k | 21.5 | 48.7 us | 20.4k to 20.6k | 0.999x |  | 0 B |
| Ladder 2: the sample's 3-way export, no dispatcher | 1 | 20.5k | 21.5 | 48.7 us | 18.5k to 20.6k | 0.999x |  | 0 B |
| Ladder 3: written for speed, one call per checksum | 1 | 20.5k | 21.5 | 48.8 us | 20.3k to 20.6k | 0.999x |  | 0 B |
| Rust through a function pointer (as published 2026-11-27) | 1 | 20.5k | 21.5 | 48.7 us | 20.5k to 20.6k | 1.001x |  | 0 B |
| Assembly, written for speed, loop in assembly | 4 | 79.4k | 83.3 | 50.3 us | 70.7k to 81.4k | 1.000x | 3.86x | 0 B |
| C#, simple loop | 4 | 21.6k | 22.7 | 185 us | 20.3k to 21.9k | 0.271x | 3.96x | 0 B |
| C#, at its best | 4 | 80.5k | 84.4 | 49.7 us | 74.1k to 81.8k | 1.021x | 3.94x | 0 B |
| Rust, loop in Rust | 4 | 79.4k | 83.2 | 50.4 us | 75.4k to 81.6k | 1.002x | 3.92x | 0 B |
| Go | 4 | 79.6k | 83.4 | 50.3 us | 63.8k to 80.4k | 0.998x | 3.93x | 0.000379 B |
| JavaScript (Node.js) | 4 | 6.63k | 6.95 | 603 us | 6.11k to 6.74k | 0.083x | 3.99x | 24.7 B |
| Python | 4 | 28.6 | 0.0299 | 140 ms | 22.2 to 30.5 | 0.000x | 3.58x | n/a |
| Ladder 0: AsmSdk's sample through the Rust wrapper (as published 2026-11-27) | 4 | 78.8k | 82.6 | 50.8 us | 74.3k to 81.8k | 0.998x | 3.85x | 0 B |
| Ladder 1: the sample's crc32c_append, called directly | 4 | 76.3k | 80.0 | 52.4 us | 71.0k to 81.2k | 0.960x | 3.72x | 0 B |
| Ladder 2: the sample's 3-way export, no dispatcher | 4 | 79.0k | 82.8 | 50.6 us | 71.0k to 81.8k | 0.997x | 3.85x | 0 B |
| Ladder 3: written for speed, one call per checksum | 4 | 80.3k | 84.2 | 49.8 us | 75.2k to 81.4k | 1.014x | 3.94x | 0 B |
| Rust through a function pointer (as published 2026-11-27) | 4 | 80.3k | 84.2 | 49.8 us | 74.1k to 81.8k | 1.008x | 3.91x | 0 B |

## 64 MiB

| Entry | Cores | Calls/s | GB/s | Per call | Lowest to highest round, calls/s | vs asm | x1 core | Allocated per call |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Assembly, written for speed, loop in assembly | 1 | 189 | 12.7 | 5.29 ms | 174 to 194 | 1.000x |  | 0 B |
| C#, simple loop | 1 | 83.9 | 5.63 | 11.9 ms | 83.2 to 84.1 | 0.442x |  | 0 B |
| C#, at its best | 1 | 192 | 12.9 | 5.21 ms | 182 to 197 | 1.017x |  | 0 B |
| Rust, loop in Rust | 1 | 187 | 12.5 | 5.35 ms | 176 to 192 | 0.992x |  | 0 B |
| Go | 1 | 196 | 13.1 | 5.11 ms | 187 to 198 | 1.032x |  | 0 B |
| JavaScript (Node.js) | 1 | 14.2 | 0.953 | 70.4 ms | 14.0 to 14.2 | 0.075x |  | 733 B |
| Python | 1 | 0.122 | 0.00821 | 8.17 s | 0.118 to 0.131 | 0.001x |  | n/a |
| Ladder 0: AsmSdk's sample through the Rust wrapper (as published 2026-11-27) | 1 | 190 | 12.7 | 5.26 ms | 182 to 194 | 0.996x |  | 0 B |
| Ladder 1: the sample's crc32c_append, called directly | 1 | 194 | 13.0 | 5.16 ms | 187 to 196 | 1.021x |  | 0 B |
| Ladder 2: the sample's 3-way export, no dispatcher | 1 | 192 | 12.9 | 5.20 ms | 177 to 196 | 1.010x |  | 0 B |
| Ladder 3: written for speed, one call per checksum | 1 | 190 | 12.8 | 5.25 ms | 178 to 193 | 1.004x |  | 0 B |
| Rust through a function pointer (as published 2026-11-27) | 1 | 190 | 12.7 | 5.28 ms | 183 to 193 | 0.995x |  | 0 B |
| Assembly, written for speed, loop in assembly | 4 | 533 | 35.8 | 7.51 ms | 509 to 573 | 1.000x | 2.87x | 0 B |
| C#, simple loop | 4 | 328 | 22.0 | 12.2 ms | 301 to 333 | 0.609x | 3.92x | 0 B |
| C#, at its best | 4 | 558 | 37.5 | 7.17 ms | 514 to 567 | 1.017x | 2.91x | 0 B |
| Rust, loop in Rust | 4 | 538 | 36.1 | 7.44 ms | 513 to 562 | 1.003x | 2.88x | 0 B |
| Go | 4 | 545 | 36.6 | 7.33 ms | 501 to 571 | 1.000x | 2.79x | 0 B |
| JavaScript (Node.js) | 4 | 55.8 | 3.74 | 71.7 ms | 53.0 to 56.9 | 0.103x | 3.93x | 370 B |
| Python | 4 | 0.45 | 0.0302 | 8.89 s | 0.419 to 0.469 | 0.001x | 3.63x | n/a |
| Ladder 0: AsmSdk's sample through the Rust wrapper (as published 2026-11-27) | 4 | 532 | 35.7 | 7.52 ms | 483 to 558 | 0.972x | 2.79x | 0 B |
| Ladder 1: the sample's crc32c_append, called directly | 4 | 539 | 36.1 | 7.43 ms | 493 to 575 | 1.000x | 2.81x | 0 B |
| Ladder 2: the sample's 3-way export, no dispatcher | 4 | 538 | 36.1 | 7.43 ms | 511 to 574 | 0.992x | 2.81x | 0 B |
| Ladder 3: written for speed, one call per checksum | 4 | 533 | 35.8 | 7.51 ms | 509 to 559 | 0.994x | 2.80x | 0 B |
| Rust through a function pointer (as published 2026-11-27) | 4 | 542 | 36.4 | 7.38 ms | 498 to 573 | 1.007x | 2.88x | 0 B |
