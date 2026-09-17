import {invoke} from '@tauri-apps/api/core';
import {useCallback,useEffect,useRef,useState} from 'react';
import {Modal} from './CoWritingReview';
import './CharacterNaming.css';

type Person={id:string;name:string;role:string;status:string;previousName:string};
type Candidate={name:string;reason:string};
type Request={requestId:string;characterId:string;preferences:string;previous:Candidate[];providerId:string};
type Draft={name:string;preferences:string;candidates:Candidate[];pending?:Request};
type Form={selected:string;drafts:Record<string,Draft>};
type State={characters:Person[];revision:number;provider:{id:string;label:string;model:string}|null};
const empty=():Draft=>({name:'',preferences:'',candidates:[]});
const labels:Record<string,string>={unnamed:'还没取名',existing:'沿用已有称呼',deferred:'暂缓取名',confirmed:'已确认'};

export default function CharacterNaming({projectId,initialCharacterId='',onClose,onSaved}:{projectId:string;initialCharacterId?:string;onClose:()=>void;onSaved:()=>Promise<unknown>}){
 const storage=`novel-naming-${projectId}`;
 const [form,setForm]=useState<Form>(()=>{try{const saved=JSON.parse(localStorage.getItem(storage)||'null');if(saved&&typeof saved.selected==='string'&&saved.drafts&&typeof saved.drafts==='object')return {...saved,selected:initialCharacterId||saved.selected};}catch{/* Never discard remote data on a local form failure. */}return {selected:initialCharacterId,drafts:{}};});
 const [data,setData]=useState<State|null>(null),[busy,setBusy]=useState(false),[error,setError]=useState(''),[notice,setNotice]=useState(''),[storageError,setStorageError]=useState('');
 const [preview,setPreview]=useState<{id:string;old:string;name:string}|null>(null);
 const [mustReload,setMustReload]=useState(false);
 const lock=useRef(false),alive=useRef(true);
 const load=useCallback(async()=>{const next=await invoke<State>('load_character_naming',{projectId});if(alive.current){setData(next);setPreview(null);setMustReload(false);}return next;},[projectId]);
 useEffect(()=>{alive.current=true;void load().catch(e=>setError(String(e)));return()=>{alive.current=false;};},[load]);
 useEffect(()=>{try{localStorage.setItem(storage,JSON.stringify(form));setStorageError('');}catch{setStorageError('取名输入暂未保存到本机，请不要关闭面板；可以重试保存。');}},[form,storage]);
 const person=data?.characters.find(p=>p.id===form.selected)||data?.characters.find(p=>p.status==='unnamed')||data?.characters[0];
 const draft=person?form.drafts[person.id]||empty():empty();
 function change(patch:Partial<Draft>){if(!person)return;setForm(f=>({...f,selected:person.id,drafts:{...f.drafts,[person.id]:{...(f.drafts[person.id]||empty()),...patch}}}));setPreview(null);}
 async function recommend(retry=false){
  if(lock.current||!data?.provider||!person||mustReload)return;
  const request=retry&&draft.pending?draft.pending:{requestId:crypto.randomUUID(),characterId:person.id,preferences:draft.preferences,previous:draft.candidates,providerId:data.provider.id};
  lock.current=true;setBusy(true);setError('');setNotice('');change({pending:request});
  try{const candidates=await invoke<Candidate[]>('suggest_character_names',{projectId,request});if(!alive.current)return;change({candidates,pending:undefined});setNotice('这些都只是候选。可以挑一个再修改，不喜欢就换一批；不会自动保存为姓名。');}
  catch(e){if(alive.current)setError(String(e));}finally{lock.current=false;if(alive.current)setBusy(false);}
 }
 async function save(defer=false){
  if(lock.current||!data||!person||mustReload||(!defer&&(!preview||preview.id!==person.id)))return;
  lock.current=true;setBusy(true);setError('');setNotice('');let saved=false;
  try{
   await invoke('confirm_character_name',{projectId,characterId:person.id,name:defer?'':preview!.name,defer,expectedRevision:data.revision,expectedName:person.name});saved=true;
   setPreview(null);await load();await onSaved();
   setNotice(defer?'已记住暂缓取名。回到写作区即可继续，用原称呼，不会反复催你取名。':'已确认在原人物档案中。旧讨论仍属于这个人物，旧正文和试写没有被替换。');
  }catch(e){setError(saved?'姓名选择已保存，但页面刷新失败。请重新载入，不必重复确认。':String(e));setMustReload(true);}
  finally{lock.current=false;if(alive.current)setBusy(false);}
 }
 const disabled=busy||mustReload;
 return <Modal title="人物取名" onClose={()=>{if(!lock.current&&!storageError)onClose();}}><div className="naming-panel">
  <p>名字由你决定。自己填写、让AI推荐，或先用称呼，都可以；选中候选不等于确认。</p>
  {error&&<p className="cowrite-error" role="alert">{error}</p>}{notice&&<p className="cowrite-notice" role="status">{notice}</p>}
  {storageError&&<p role="alert">{storageError}<button onClick={()=>setForm({...form})}>重试保存输入</button></p>}
  {(!data||mustReload)&&<button disabled={busy} onClick={()=>{void load().then(()=>onSaved()).then(()=>setError('')).catch(e=>{setMustReload(true);setError(String(e));});}}>重新载入人物</button>}
  {!data?<p>正在读取人物……</p>:!person?<p>还没有人物档案。先在“故事资料 → 查看人物”新增人物，暂时用身份称呼也可以。</p>:<>
   <label>给谁取名？<select aria-label="选择取名人物" disabled={disabled} value={person.id} onChange={e=>{setForm({...form,selected:e.target.value});setPreview(null);setNotice('');setError('');}}>{data.characters.map(p=><option value={p.id} key={p.id}>{p.name} · {labels[p.status]}</option>)}</select></label>
   <p>当前：{person.name} · {labels[person.status]}{person.previousName&&person.previousName!==person.name?`（旧称呼：${person.previousName}，仍是同一个人物）`:''}</p>
   {person.status==='confirmed'?<p>后续共创会读取这个确认姓名或称呼。若要改名，请先讨论对已有正文和设定的影响，不会在这里直接覆盖。</p>:<>
    <label>想叫什么？<input aria-label="人物姓名" disabled={disabled} maxLength={40} value={draft.name} onChange={e=>change({name:e.target.value})} placeholder="直接输入，或从下面的候选中挑选"/></label>
    <div className="naming-actions"><button className="cowrite-primary" disabled={disabled||!draft.name.trim()} onClick={()=>setPreview({id:person.id,old:person.name,name:draft.name.trim()})}>核对这个名字</button><button disabled={disabled} onClick={()=>{change({name:person.name});setPreview({id:person.id,old:person.name,name:person.name});}}>以后就用“{person.name}”这个称呼</button><button disabled={disabled} onClick={()=>void save(true)}>暂不取名，先用原称呼</button></div>
    {preview?.id===person.id&&<section className="naming-confirm" aria-label="确认人物姓名"><h3>确认：{preview.old} → {preview.name}</h3><p>更新的是原人物，不另建档案；以前讨论中的“{preview.old}”仍指他/她。保存后用于后续创作，不会批量替换已有正文、旧设定原话或文风试写。</p><p>如果旧正文已用了其他临时名字，需要回到对应稿件另行核对修改。</p><button className="cowrite-primary" disabled={disabled} onClick={()=>void save()}>确认保存到人物档案</button><button disabled={disabled} onClick={()=>setPreview(null)}>再想想</button></section>}
    <section><h3>没想好？让AI帮忙推荐</h3><label>想要什么感觉？（选填）<textarea aria-label="取名偏好或反馈" disabled={disabled} rows={3} maxLength={4000} value={draft.preferences} onChange={e=>change({preferences:e.target.value})} placeholder="留空也可以。比如：简短一些、别太文艺；上一批太像古风，换一种。"/></label><small>模型：{data.provider?`${data.provider.label} · ${data.provider.model}`:'尚未配置'}。推荐会发送本书已确认设定、人物称呼、故事起点、偏好和上一批候选，产生API用量；不发送旧作或文风试写。自己填名字或暂缓不调用模型。</small><div className="naming-actions"><button disabled={disabled||!data.provider} onClick={()=>void recommend()}>{busy?'正在处理…':draft.candidates.length?'不喜欢，按反馈换一批':'让AI推荐名字'}</button>{draft.pending&&<button disabled={disabled||!data.provider} onClick={()=>void recommend(true)}>找回或重试上次推荐</button>}</div>
     <div className="naming-candidates">{draft.candidates.map((c,i)=><article key={`${i}-${c.name}`}><b>{c.name}</b><p>{c.reason}</p><button disabled={disabled} onClick={()=>change({name:c.name})}>选入输入框，再核对</button></article>)}</div>
    </section>
   </>}
   <button disabled={busy||!!storageError} onClick={onClose}>回到创作，保留取名输入</button>
  </>}
 </div></Modal>;
}
