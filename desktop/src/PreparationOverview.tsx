import {invoke} from '@tauri-apps/api/core';
import {useEffect,useState} from 'react';
import type {PreparationArea} from './App';
import type {Source} from './cowriteTypes';
import {formalCards,sourceArea} from './preparationCards';
export default function PreparationOverview({projectId,areas,onChoose,onWrite}:{projectId:string;areas:[PreparationArea,string,string][];onChoose:(area:PreparationArea)=>void;onWrite:()=>void}){
 const [data,setData]=useState<Source[]|null>(null),[error,setError]=useState(''),[refresh,setRefresh]=useState(0);
 useEffect(()=>{let active=true;void invoke<Source[]>('load_story_catalogue',{projectId}).then(s=>{if(active){setData(s);setError('');}}).catch(e=>{if(active)setError(String(e));});return()=>{active=false;};},[projectId,refresh]);
 const confirmed=formalCards(data||[]),other=confirmed.filter(s=>sourceArea(s)==='other');
 const item=(s:Source)=><details key={s.sourceKey||s.id}><summary>{s.title}</summary><p>{s.content}</p>{s.evidence&&<details><summary>查看确认依据</summary><p>{s.evidence}</p></details>}</details>;
 return <section className="prep-overview"><header><h2>你的故事资料卡</h2><p>先看已经确定的内容，再选一张卡接着聊。不必填满，随时可以回去写。</p><button onClick={onWrite}>直接回去写正文</button></header>
 {error&&<p role="alert" className="prep-notice">资料未能完整载入：{error}<button onClick={()=>setRefresh(n=>n+1)}>重新载入</button></p>}
 {!data&&!error?<p role="status">正在读取已保存资料，不调用模型……</p>:data&&<>
 <div className="prep-card-grid">{areas.map(([id,label,hint])=>{const formal=confirmed.filter(s=>sourceArea(s)===id);const candidate=data.filter(s=>sourceArea(s)===id&&s.authority==='candidate');return <article key={id}><header><h3>{label}</h3><small>{formal.length} 条已确认{candidate.length?` · ${candidate.length} 份候选资料`:''}</small></header><p>{hint}</p><button onClick={()=>onChoose(id)}>接着聊{label}</button><section aria-label={label+'的已确认内容'}>{formal.length?formal.map(item):<p className="prep-card-empty">这里还没有已确认内容，可以先保留空白。</p>}</section>{candidate.length>0&&<details className="prep-card-candidates"><summary>候选资料 · 不是正式设定</summary>{candidate.map(item)}</details>}</article>;})}</div>
 {other.length>0&&<section className="prep-unclassified"><h3>其他已确认资料</h3><p>旧记录没有明确归属，先保留在这里，不擅自替你分类。</p>{other.map(item)}</section>}
 <p className="prep-card-note">这里展示已确认资料和候选整理，不把聊天原话当设定。完整讨论、待确认整理和人物选择仍在各自讨论页中。</p></>}
 </section>;
}
