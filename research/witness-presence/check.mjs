// SPDX-License-Identifier: MIT
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
const cases = JSON.parse(readFileSync('target/measurements.json', 'utf8'));
assert.equal(cases.length,124);
const increases=[];
for (const {entry,case:name,expected,before,after} of cases) {
  for (const key of ['exit','tx_bytes','stack_bytes','touched_bytes']) {
    assert(Number.isSafeInteger(after[key]));
    assert.equal(before[key],after[key],entry+' '+name+' '+key);
  }
  assert.equal(after.exit,expected);
  assert.equal(after.whole_cycles!==null,expected===0);
  assert.equal(before.whole_cycles!==null,expected===0);
  for(const key of ['tx_sha256','elf_sha256','script_hash']) assert.notEqual(before[key],after[key]);
  assert(after.instructions<=before.instructions);
  const delta=entry==='nft'?8:0;
  assert.equal(after.elf_bytes-before.elf_bytes,delta);
  assert.equal(after.code_cell_shannons-before.code_cell_shannons,delta*100000000);
  if(after.cycles>before.cycles){
    assert.equal(entry,'nft');
    assert.equal(after.cycles-before.cycles,2);
    increases.push(name);
  }
}
assert.equal(increases.length,22);
console.log('Matched all 124 exits. NFT cases with two extra cycles:',increases);
