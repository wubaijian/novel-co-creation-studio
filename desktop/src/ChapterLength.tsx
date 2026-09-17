import {invoke} from '@tauri-apps/api/core';
import {useRef,useState} from 'react';
import {Modal} from './CoWritingReview';
import type {CoWriteState,LengthTarget} from './cowriteTypes';
import './WritingControls.css';

export function LengthStatus({state,busy,onSettings,onAdjust,onKeep}:{state:CoWriteState;busy:boolean;onSettings:()=>void;onAdjust:(goal:string)=>void;onKeep:()=>void}){
 const [open,setOpen]=useState(false);
 const r=state.length;if(!r)return null;
 const warn=state.current&&r.target&&r.status!=='within'&&!r.accepted;
 return <section className="chapter-length chapter-length-compact" aria-label="章节字数"><b>{r.count} 字</b><span>{r.target?`目标 ${r.target.min}～${r.target.max}`:'独立片段'}</span><button className={warn?'length-alert-button':''} onClick={()=>setOpen(true)}>{warn?(r.status==='short'?'篇幅偏少':'篇幅偏多'):r.accepted?'已保留篇幅':'字数说明'}</button><button disabled={busy} onClick={onSettings}>设置章节字数</button>{open&&<Modal title="本章篇幅检查" onClose={()=>setOpen(false)}><div className="writing-control-panel"><p>正文 {r.count} 字。{r.target?`目标 ${r.target.min}～${r.target.max} 字 · ${r.target.source==='chapter'?'本章专用':r.target.source==='book'?'全书默认':'初始默认'}。`:'独立片段，不受章节目标限制。'}</p>{warn&&<div className="length-warning"><p>{r.status==='short'?`比目标下限少 ${r.target!.min-r.count} 字。`:`比目标上限多 ${r.count-r.target!.max} 字。`}可以调整，也可以保留自然结束的篇幅；不会自动凑字或删稿。</p><button disabled={busy} onClick={()=>{setOpen(false);onAdjust(r.status==='short'?'expand':'trim');}}>{r.status==='short'?'让AI补充有效内容':'让AI精简重复内容'}</button><button disabled={busy} onClick={()=>{setOpen(false);onKeep();}}>这稿就保留这个篇幅</button></div>}{r.accepted&&<p>已选择保留这份稿子的篇幅，不等于采用或定稿。新稿或目标变化后会重新检查。</p>}<p>统计正文中的汉字、字母和数字，每个字符计1；不计空白、标点及章名。不同发布平台口径可能不同。</p><button disabled={busy} onClick={()=>{setOpen(false);onSettings();}}>调整目标字数</button></div></Modal>}</section>;
}

export function LengthSettings({state,projectId,onClose,onSaved}:{state:CoWriteState;projectId:string;onClose:()=>void;onSaved:()=>Promise<unknown>}){
 const chapter=state.activeChapter?.id||'';
 const [scope,setScope]=useState(state.length?.local?chapter:'');
 const initial=state.length?.local||state.length?.book||{min:1500,max:2500};
 const [range,setRange]=useState<LengthTarget>(initial),[busy,setBusy]=useState(false),[error,setError]=useState('');const lock=useRef(false);
 async function save(reset=false){if(lock.current)return;lock.current=true;setBusy(true);setError('');let saved=false;try{await invoke('save_cowrite_length',{projectId,scope,min:range.min,max:range.max,reset,expectedRevision:state.revision});saved=true;await onSaved();onClose();}catch(e){setError(saved?'设置已保存，但刷新失败。关闭面板后重新载入即可，不必重复保存。':String(e));}finally{lock.current=false;setBusy(false);}}
 return <Modal title="章节目标字数" onClose={()=>{if(!lock.current)onClose();}}><div className="writing-control-panel"><p>这是目标范围，不是硬凑指标。只影响后续生成和篇幅提醒，不修改已有正文；聊天里临时提出的字数不会自动改变这里的长期设置。</p><label>应用范围<select aria-label="字数设置范围" disabled={busy} value={scope} onChange={e=>{const value=e.target.value;setScope(value);setRange(value?(state.length?.local||state.length?.book||initial):(state.length?.book||initial));}}><option value="">全书每章默认</option>{chapter&&<option value={chapter}>仅当前章</option>}</select></label><div className="length-inputs"><label>至少多少字<input aria-label="字数下限" disabled={busy} type="number" min="100" max="20000" value={range.min} onChange={e=>setRange({...range,min:Number(e.target.value)})}/></label><label>最多多少字<input aria-label="字数上限" disabled={busy} type="number" min="100" max="20000" value={range.max} onChange={e=>setRange({...range,max:Number(e.target.value)})}/></label></div><p>未单独设置的章节沿用全书默认；本章专用设置不会被全书默认覆盖。初始范围为1500～2500字。</p><button className="cowrite-primary" disabled={busy||!Number.isInteger(range.min)||!Number.isInteger(range.max)||range.min<100||range.max>20000||range.min>range.max} onClick={()=>void save()}>保存字数要求</button><button disabled={busy} onClick={()=>void save(true)}>{scope?'本章恢复全书默认':'全书恢复初始默认'}</button>{error&&<p role="alert" className="cowrite-error">{error}</p>}</div></Modal>;
}
