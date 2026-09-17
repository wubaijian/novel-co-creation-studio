import fs from 'node:fs';import vm from 'node:vm';import assert from 'node:assert/strict';import {createRequire} from 'node:module';import {createElement} from 'react';import {renderToStaticMarkup} from 'react-dom/server';import ts from 'typescript';
const exports={};const require=createRequire(import.meta.url);
vm.runInNewContext(ts.transpileModule(fs.readFileSync(new URL('../src/MemoryAlerts.tsx',import.meta.url),'utf8'),{compilerOptions:{module:ts.ModuleKind.CommonJS,jsx:ts.JsxEmit.ReactJSX}}).outputText,{exports,require});
const render=items=>renderToStaticMarkup(createElement(exports.default,{items,busy:false,onReview(){},onHide(){}}));
assert.equal(render([]),'');
const done=render([{id:'a',input:'已确认',status:'handled'},{id:'b',input:'手动关闭',status:'hidden'}]);
assert.ok(!done.includes('cowrite-memory-alert'));assert.ok(done.includes('已处理的提醒记录'));assert.ok(done.includes('恢复提醒'));
const pending=render([{id:'c',input:'未处理',status:'unresolved'}]);assert.ok(pending.includes('还有 1 次想法需要核对'));assert.ok(pending.includes('已处理，不再提醒'));
console.log('PASS: resolved reminders leave warning area, explicit hiding is reversible, empty state is absent.');
