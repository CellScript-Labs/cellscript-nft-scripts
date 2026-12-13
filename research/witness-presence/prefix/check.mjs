// SPDX-License-Identifier: MIT
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
const old=JSON.parse(readFileSync(new URL('previous.json',import.meta.url),'utf8'));
const current=JSON.parse(readFileSync('target/measurements.json','utf8'));
assert.equal(current.length,124);
assert.equal(old.length,current.length);
for(const [index,row] of current.entries()){
  const prior=old[index];
  assert.deepEqual(row.before,prior.before);
  assert.equal(row.case,prior.case);
  for(const key of ['exit','touched_bytes','tx_bytes'])assert.equal(row.after[key],prior.after[key]);
  assert.equal(row.after.elf_bytes,prior.after.elf_bytes+8);
  assert.equal(row.after.stack_bytes,prior.after.stack_bytes+16);
  const delta=row.after.cycles-prior.after.cycles;
  assert(delta>=2 && delta<=6);
}
console.log('Matched 124 verdicts at the shared prefix revision.');
