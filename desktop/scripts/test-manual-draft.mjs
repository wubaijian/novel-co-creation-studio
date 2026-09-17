import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';
import crypto from 'node:crypto';
import ts from 'typescript';
const memory=new Map();let full=false,calls=0,fail=false,loseReply=false,versions=0;
const receipts=new Map();
const localStorage={getItem:k=>memory.get(k)||null,setItem:(k,v)=>{if(full)throw Error('full');memory.set(k,v);},removeItem:k=>memory.delete(k)};
const invoke=async(command,p)=>{
  assert.equal(command,'save_editor_draft');calls++;
  if(fail)throw Error('offline');
  if(receipts.has(p.operationId)){assert.equal(receipts.get(p.operationId).request,JSON.stringify(p));return receipts.get(p.operationId).saved;}
  versions++;const saved={...p.artifact,id:crypto.randomUUID(),status:'revision',updatedAt:'later'};
  receipts.set(p.operationId,{request:JSON.stringify(p),saved});
  if(loseReply)throw Error('response lost');return saved;
};
const source=fs.readFileSync(new URL('../src/manualDraft.ts',import.meta.url),'utf8');
const compiled=ts.transpileModule(source,{compilerOptions:{module:ts.ModuleKind.CommonJS,target:ts.ScriptTarget.ES2022}}).outputText;
const exports={};vm.runInNewContext(compiled,{exports,require:()=>({invoke}),localStorage,crypto});const Journal=exports.ManualDraft;
const base={id:'old',projectId:'p',kind:'chapter',title:'测试章',content:'原稿',status:'final',metadataJson:'{}',updatedAt:'now'};
let q=new Journal('p');q.start(base);q.edit('手动修改');assert.equal(calls,0);assert(memory.get(q.key).includes('手动修改'));
q=new Journal('p');assert.equal(q.entry.content,'手动修改');assert.equal(q.entry.base.content,'原稿');
fail=true;await assert.rejects(q.save());assert.equal(q.entry.phase,'submitted');assert.throws(()=>q.edit('不可变请求'));fail=false;
loseReply=true;await assert.rejects(q.save());assert.equal(versions,1);
q=new Journal('p');loseReply=false;const saved=await q.save();assert.equal(versions,1);assert.notEqual(saved.id,base.id);const count=calls;await q.save();assert.equal(calls,count);q.clear();assert.equal(new Journal('p').entry,null);
q.start(base);assert.equal((await q.save()).id,base.id);assert.equal(calls,count);q.edit('   ');await assert.rejects(q.save());q.clear();
q.start(base);full=true;assert.throws(()=>q.edit('存储满仍保留内存'));assert.equal(q.entry.content,'存储满仍保留内存');await assert.rejects(q.save());assert.equal(calls,count);full=false;await q.save();q.clear();
memory.set(q.key,'{corrupt');q=new Journal('p');assert(q.problem);assert.throws(()=>q.start(base));assert.equal(memory.get(q.key),'{corrupt');
console.log('PASS: explicit save only, restart recovery, offline retry, lost-response idempotence, unchanged/blank drafts, full storage, corrupt journal protection.');
