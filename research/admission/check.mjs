// SPDX-License-Identifier: MIT
// All entries read the existing transaction. Keep the existing Lock field intact.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'

const base = 'target/nft-review'
const json = file => JSON.parse(readFileSync(file, 'utf8'))
const sha = path => createHash('sha256').update(readFileSync(path)).digest('hex')
const ledger = json(base + '/evidence.json')
const receipts = json('docs/signed.json').cellscript
const baseline = json('docs/compiler.json')
assert.equal(ledger.receipt_sha256, '0x' + sha('docs/signed.json'))
assert.equal(ledger.compiler, readFileSync('compiler.rev', 'utf8').trim())
assert.equal(ledger.checked_bytes_sha256, '0x' + sha('src/checked.cell'))
assert.equal(ledger.source_sha256, '0x' + sha('src/contracts.cell'))
assert.deepEqual(ledger.artifacts.map(a => a.name), ['issuer', 'class', 'nft'])
assert.deepEqual(ledger.steps.map(s => s.step), ['create', 'register', 'revise', 'retire', 'increment', 'mint'])

for (const [index, artifact] of ledger.artifacts.entries()) {
  const name = artifact.name
  assert.equal(artifact.elf_sha256, receipts.code_sha256[index])
  assert.equal(artifact.elf_sha256, '0x' + sha(base + '/' + name + '-type'))
  assert.equal(artifact.public_elf_sha256, '0x' + baseline[index].elf_sha256)
  assert.equal(artifact.public_elf_sha256, artifact.elf_sha256)
  assert.deepEqual(artifact.effects, baseline[index].effects)
  const ordinary = json(base + '/' + name + '-developer.json')
  const independent = json(base + '/' + name + '-architect.json')
  assert.deepEqual(ordinary.runtime.proof_plan, independent.runtime.proof_plan)
  assert.equal(ordinary.runtime.proof_plan.length, artifact.proof_records)
  for (const mode of ['developer', 'architect']) {
    const sdk = await import('../../' + base + '/' + name + '-' + mode + '-sdk/src/index.ts')
    assert.deepEqual(sdk.entryWitnessContracts.entries, [{kind: 'action', name, params: []}])
    assert.equal(sdk.encodeEntryWitness('action', name, []).length, 0)
    assert.throws(() => sdk.encodeEntryWitness('lock', name, []), /no declared entry/)
  }
}

for (const {step, node_status, ...item} of ledger.steps) {
  const tx = step === 'mint' ? receipts.rejected[4].tx : receipts[step].tx
  assert.equal(node_status, step === 'mint' ? 'rejected-14' : 'committed')
  const witness = Buffer.from(tx.witnesses[0].slice(2), 'hex')
  assert.equal(tx.witnesses.length, 1)
  assert.equal(witness.length, 85)
  assert.deepEqual(item.developer.groups, item.architect.groups)
  for (const mode of ['developer', 'architect']) {
    assert.equal(item[mode].admitted, true)
    const manifest = json(base + '/' + step + '-' + mode + '.json')
    assert.equal(manifest.transaction.witnesses[0].lock_bytes, '0x' + witness.subarray(20).toString('hex'))
    for (const group of item[mode].groups) {
      assert.equal(group.execution, 'not-executed')
      const index = ledger.artifacts.findIndex(a => a.name === group.artifact)
      assert.equal(group.script_hash, ledger.artifacts[index].script_hash)
      assert.deepEqual(tx.cell_deps[group.code_cell_dep_index].out_point, {
        tx_hash: ledger.deployment, index: '0x' + index.toString(16)
      })
    }
  }
}
