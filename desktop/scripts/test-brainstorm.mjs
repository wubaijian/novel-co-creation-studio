import fs from 'node:fs';import vm from 'node:vm';import assert from 'node:assert/strict';import {createRequire} from 'node:module';import {createElement} from 'react';import {renderToStaticMarkup} from 'react-dom/server';import ts from 'typescript';
const require=createRequire(import.meta.url);const source=fs.readFileSync(new URL('../src/Brainstorm.tsx',import.meta.url),'utf8');
const code=ts.transpileModule(source,{compilerOptions:{module:ts.ModuleKind.CommonJS,jsx:ts.JsxEmit.ReactJSX,target:ts.ScriptTarget.ES2022}}).outputText;
function render(rows){const exports={};let stateIndex=0;vm.runInNewContext(code,{exports,require:id=>id==='react'?{...require('react'),useEffect(){},useState(initial){return [stateIndex++===0?rows:initial,()=>{}];}}:id==='./useDiscussionInput'?{useDiscussionInput:(key,initial)=>[initial,()=>{}]}:id==='./CoWritingReview'?{Modal:({children})=>children}:id==='@tauri-apps/api/core'?{invoke(){throw Error('Rendering must not call models');}}:id.endsWith('.css')?{}:require(id)});return renderToStaticMarkup(createElement(exports.default,{projectId:'p',section:'world',onClose(){},onBusy(){},onReview(){}}));}
const card={id:'a',kind:'race',title:'测试种族',content:'测试内容',relation:'环境关系',hook:'机会',risk:'需核对',status:'candidate',revision:0};
const html=render([card,{...card,id:'b',title:'留下的卡',status:'kept'},{...card,id:'c',title:'旧卡',status:'archived'}]);
for(const label of ['发送','继续讨论','留下这个','继续细化这份','不采用','恢复为候选','不会直接改设定或大纲'])assert.ok(html.includes(label),label);
assert.ok(render([]).includes('帮我构思'));assert.ok(render([]).includes('你想构思什么？直接说'));
for(const label of ['快捷提示','brain-shortcuts','种族与环境联动','为它设计居住地'])assert.ok(!html.includes(label),label);
assert.ok(source.includes("kind:'custom'"));assert.ok(!source.includes('setKind'));
const prompt=fs.readFileSync(new URL('../src-tauri/src/cowrite/brainstorm_prompt.txt',import.meta.url),'utf8');
assert.ok(prompt.includes('不使用预设题材分类'));assert.ok(prompt.includes('projectBrief'));assert.ok(!prompt.includes('第十条力量途径'));
assert.ok(source.includes("mode:'auto'"));assert.ok(prompt.includes('默认 action=draft'));assert.ok(prompt.includes('列举多个地形、种族、细节不等于要多套世界方案'));assert.ok(prompt.includes('cards为空'));assert.ok(render([card]).includes('确认这份内容'));assert.ok(render([card]).includes('正在讨论：'));assert.ok(render([card]).includes('brain-single'));
assert.ok(!html.includes('<select'),'free-form input is not constrained by a required category');
const free=render([{...card,kind:'custom'}]);assert.ok(free.includes('继续细化这份'));assert.ok(!free.includes('为它设计居住地'));assert.ok(free.includes('与已有内容的联系'));
assert.ok(html.includes('API 用量'));assert.ok(source.includes('expectedRevision:current?.revision'));
console.log('PASS: free-only conception, legacy cards, review boundary and no automatic model calls.');
