# Checking for an NFT lock witness

The original [Edition 2027 source](../authoring-v16/source/src/contracts.cell)
implements three optional-byte checks in its Type script.
[The rewrite](compile.mjs) replaces the two local functions with
`use cellscript::checked_bytes::{lock_present};`. The call stays in the
loop that finds the first input with the same Lock. Presence accepts an
encoded empty lock. An absent lock, a missing witness and malformed
neighboring fields fail. The spending Lock still checks authorization.

## Reproduction

Prepare the dependencies from [the repository](../../README.md). Build
`cellc` at [compiler.rev](compiler.rev), select Node 22, set `CELLC` to
the absolute binary path and run `./replay.sh`. The driver extracts
[source.rev](source.rev) to a temporary tree, links the existing test
dependencies and [adapts the VM runner](measure.patch) for two CellScript
inputs. The original Rust comparison remains at its historical pin.
The [checked module](checked.cell) is copied from the compiler revision.
The replay independently checks six artifacts and compares the complete
per-case report to [measurements.json](measurements.json).

## Results

All 124 group exits and whole transaction acceptance outcomes matched,
including 41 successful cases. All selected EffectFacts agreed and there
were zero strict plan issues. The issuer, class and NFT plan counts went
from 50, 92 and 117 to 48, 90 and 115 respectively. The rewrite retains
the witness source through interval checks.

| Entry | Cases | Group cycles before / after | Instructions before / after | Peak stack bytes on both | ELF bytes before / after |
| --- | ---: | ---: | ---: | ---: | ---: |
| Issuer | 23 | 475,042 / 474,934 | 102,848 / 102,800 | 2,944 | 16,368 / 16,368 |
| Class | 27 | 1,044,264 / 1,044,162 | 246,565 / 246,531 | 4,192 | 11,968 / 11,968 |
| NFT | 74 | 2,848,784 / 2,848,590 | 606,863 / 606,743 | 4,368 | 16,416 / 16,424 |

The table sums group cycles and instructions over the indicated cases.
Measured stack, touched pages and transaction length stayed equal for
every pair. NFT code needs eight more occupied bytes under the same
fixture Lock. The following 22 NFT cases each cost two additional cycles.

- `aggron-mint`, `aggron-batch`, `aggron-u32`, `aggron-gap`, `aggron-order`,
  `aggron-duplicate`, `aggron-delta`, `aggron-no-growth`, `aggron-config`,
  `aggron-length`, `aggron-version`, `data2-parent`, `aggron-wrong-parent`,
  `aggron-no-output`, `short-args`, `unequal-families`, `only-new-id`,
  `absent`, `raw-empty`, `none`, `same-lock-last`, `other-lock-first`.

The per-case zero overhead target remains open. All three ELF digests,
all selected Script hashes and all transaction digests changed.
Deployment and signing would require fresh review. This comparison
covers local VM fixtures only.
