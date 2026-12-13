# WitnessArgs presence with a shared Boolean return

At [96c563732](compiler.rev), the [canonical module](checked.cell)
replaces the local WitnessArgs parser using `lock_present(i)`.
The [compiler driver](compile.mjs) requires identical entry effects,
independent artifact checks and strict ProofPlan coverage for both arms.
The [VM pairs](measurements.json) execute the original inline parser
and imported helper on the same fixture definitions. The complete run
matches 124 exits, 41 successes and 83 refusals. Peak stack, touched
bytes and transaction length agree in every pair.

| Entry | Cases | ELF change | Target group cycle change |
| --- | ---: | ---: | ---: |
| Issuer | 23 | −16 bytes | −49 to −4 |
| Class | 27 | −16 bytes | −19 to −4 |
| NFT | 74 | −8 bytes | −47 to +8 |

All 41 whole-transaction successes cost fewer cycles. One refusal costs
eight more cycles when all three programs are replaced together. In
`data2-parent`, the NFT Type must reject a local class as a substitute
for its configured Aggron parent. The configured code hash starts with
`095b`. The before and after local class hashes start with `4483` and
`0944`. The second comparison examines one extra byte.

[Crossed measurements](crossover.json) run both NFT programs with each
class held fixed. With the original class both run 1,021 instructions
and consume 11,851 and 11,849 cycles. With the replacement class both
run 1,026 instructions and consume 11,861 and 11,859 cycles. The
[checks](check.mjs) also require no instruction, cycle or stack increase
across all cases under each fixed parent. The code identities and
transaction hashes of the full replacement differ. These are fixture
measurements, without a production equivalence claim.

## Reproduce

Prepare the reference dependencies as in the [presence study](../witness-presence/).
Use Node 22.18 or newer, the pinned Rust toolchain and an absolute path
to `cellc` built from [compiler.rev](compiler.rev).

```sh
CELLC=/path/to/cellc research/tail-return/replay.sh
```

The driver extracts [source.rev](source.rev), applies the same
[measurement patch](measure.patch) and runs three 124-pair CKB-VM
series in a disposable directory. It compares both reports exactly.
