// SPDX-License-Identifier: MIT
import {strict as assert} from 'node:assert';
import {execFileSync} from 'node:child_process';
import {readFileSync, writeFileSync, mkdirSync, copyFileSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
const lab = dirname(fileURLToPath(import.meta.url));
const source = 'research/authoring-v16/source/src/contracts.cell';
const old = readFileSync(source,'utf8');
const start=old.indexOf('// The lock group starts');
const end=old.indexOf('fn witness_status(',start);
assert(start>0 && end>start);
const text=old.slice(0,start)+old.slice(end);
const candidate=text.replace('module nervina::collectibles;', 'module nervina::collectibles;\nuse cellscript::checked_bytes::{lock_present};');
assert.notEqual(candidate,text);
mkdirSync('target/candidate',{recursive:true});
copyFileSync(join(lab,'checked.cell'),'target/candidate/checked.cell');
writeFileSync('target/candidate/contracts.cell',candidate);
const meta = path=> JSON.parse(readFileSync(path+'.meta.json','utf8'));
const run=(...args)=>execFileSync(process.env.CELLC,args,{stdio:'inherit'});
for(const name of ['issuer','class','nft']){
  const build=(dir,path)=>{
    mkdirSync('target/'+dir,{recursive:true});
    const file=resolve('target/'+dir+'/'+name+'-type');
    run(path,'--entry-action',name,'--target','riscv64-elf','--target-profile','ckb','--artifact-assurance','independent','-o',file);
    run('verify-artifact',file);
    const record=meta(file);
    assert.equal(record.runtime.proof_plan_soundness.issue_count,0);
    assert.deepEqual(record.runtime.fail_closed_runtime_features??[],[]);
    console.log(name,dir,record.runtime.proof_plan.length,readFileSync(file).length);
    return record.actions.find(action=>action.name===name).effects;
  };
  assert.deepEqual(build('before',source),build('after','target/candidate/contracts.cell'));
}
