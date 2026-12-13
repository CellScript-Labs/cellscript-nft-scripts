// SPDX-License-Identifier: MIT
import {strict as assert} from 'node:assert'
import {readFileSync, writeFileSync} from 'node:fs'

const read = key => JSON.parse(readFileSync('target/' + key + '.json'))
const rows = read('measurements')
assert.equal(rows.length, 124)
const checks = ['before','after'].map(side => read('parent-' + side))
const parents = {}
for (const [index, row] of rows.entries()) {
  const {entry, case:name, before, after, expected} = row
  assert.equal(before.exit, expected)
  assert.equal(after.exit, expected)
  assert.equal(after.elf_bytes - before.elf_bytes, entry === 'nft' ? -8 : -16)
  assert.equal(after.code_cell_shannons - before.code_cell_shannons, (after.elf_bytes - before.elf_bytes) * 100000000)
  for (const key of ['tx_bytes','stack_bytes','touched_bytes']) {
    assert(Number.isSafeInteger(after[key]))
    assert.equal(after[key], before[key])
  }
  assert.equal(before.whole_cycles !== null, expected === 0)
  assert.equal(after.whole_cycles !== null, expected === 0)
  if (expected === 0) assert(after.whole_cycles <= before.whole_cycles)
  const collision = entry === 'nft' && name === 'data2-parent'
  if (!collision) {
    assert(after.instructions <= before.instructions)
    assert(after.cycles <= before.cycles)
  } else {
    assert.equal(after.cycles - before.cycles, 8)
    assert.equal(after.instructions - before.instructions, 5)
  }
  for (const [i, side] of ['before','after'].entries()) {
    const pair = checks[i][index]
    assert.equal(pair.entry, entry)
    assert.equal(pair.case, name)
    assert.equal(pair.expected, expected)
    assert.equal(pair.before.exit, expected)
    assert.equal(pair.after.exit, expected)
    assert(pair.after.instructions <= pair.before.instructions)
    assert(pair.after.cycles <= pair.before.cycles)
    assert(pair.after.stack_bytes <= pair.before.stack_bytes)
    if (entry !== 'class') {
      assert.equal(pair.before.elf_sha256, before.elf_sha256)
      assert.equal(pair.after.elf_sha256, after.elf_sha256)
    }
    if (collision) {
      const code = JSON.parse(readFileSync('target/' + side + '/class-type.meta.json')).artifact_hash
      const expectedCode = '095b8c0b4e51a45f953acd1fcd1e39489f2675b4bc94e7af27bb38958790e3fc'
      assert.equal(code.slice(0, i * 2), expectedCode.slice(0, i * 2))
      assert.notEqual(code.slice(i * 2, i * 2 + 2), expectedCode.slice(i * 2, i * 2 + 2))
      assert.equal(pair.before.instructions, pair.after.instructions)
      assert.equal(pair.after.cycles - pair.before.cycles, -2)
      parents[side] = {code, expectedCode, pair}
    }
  }
}
assert.equal(Object.keys(parents).length, 2)
writeFileSync('target/crossover.json', JSON.stringify(parents, null, 2) + '\n')
console.log('Checked 124 deployment pairs and both fixed-parent series.')
