import fs from 'node:fs';import vm from 'node:vm';import assert from 'node:assert/strict';import ts from 'typescript';
const exports={};vm.runInNewContext(ts.transpileModule(fs.readFileSync(new URL('../src/questionDisplay.ts',import.meta.url),'utf8'),{compilerOptions:{module:ts.ModuleKind.CommonJS}}).outputText,{exports});
const row={id:'a',question:'同题',status:'deferred',authorAnswer:'',aiUnderstanding:'',candidates:[]};const copy={...row,id:'b'};
const fn=exports.distinctDeferredQuestions;assert.equal(fn([row,copy]).length,1);
for(const change of [{status:'open'},{authorAnswer:'保留回答'},{aiUnderstanding:'不同理解'},{candidates:[{title:'方案'}]},{question:'不同主题'}])assert.equal(fn([row,{...copy,...change}]).length,2);
assert.equal(row.status,'deferred');assert.equal(copy.id,'b');console.log('PASS: only empty deferred duplicates collapse; answers, candidates, active questions and originals are preserved.');
