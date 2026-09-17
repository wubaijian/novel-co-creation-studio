import {useEffect,useRef,useState} from 'react';
import {ManualDraft} from './manualDraft';
import type {Draft,TextSelection} from './cowriteTypes';
import './ManualProse.css';

type Props={projectId:string;current:Draft;busy:boolean;reading:boolean;onActive:(active:boolean)=>void;onOpen:(id:string)=>Promise<void>;onSelection:(selection:TextSelection&{artifactId:string})=>void;onMaterials:()=>void};
export default function ManualProse({projectId,current,busy,reading,onActive,onOpen,onSelection,onMaterials}:Props){
  const [journal]=useState(()=>new ManualDraft(projectId));
  const [editing,setEditing]=useState(false),[saving,setSaving]=useState(false),[error,setError]=useState(journal.problem),[notice,setNotice]=useState(''),[discard,setDiscard]=useState(false);
  const [,render]=useState(0);const locked=useRef(false);const textarea=useRef<HTMLTextAreaElement>(null);
  const entry=journal.entry;
  useEffect(()=>{if(editing)textarea.current?.focus();},[editing]);
  useEffect(()=>{
    const warn=(e:BeforeUnloadEvent)=>{if(journal.entry){e.preventDefault();e.returnValue='';}};
    window.addEventListener('beforeunload',warn);return()=>window.removeEventListener('beforeunload',warn);
  },[journal]);
  function active(value:boolean){setEditing(value);onActive(value);}
  async function begin(){
    if(busy||locked.current)return;
    locked.current=true;setSaving(true);onActive(true);setNotice('');setError('');
    try{if(journal.entry){await onOpen(journal.entry.base.id);}else journal.start(current);active(true);}
    catch(e){setError(String(e));onActive(false);}
    finally{locked.current=false;setSaving(false);render(n=>n+1);}
  }
  function change(content:string){try{journal.edit(content);setError('');}catch{setError('本机暂存失败，请不要离开，先复制当前文字；腾出存储空间后再保存。');}render(n=>n+1);}
  function pause(){try{journal.persist();active(false);setDiscard(false);setError('');setNotice('手动修改已暂存在本机，还没有变成新版本。点“继续手动修改”可接着改。');}catch{setError('暂存失败，请先复制文字，不要离开。');}}
  function abandon(){try{journal.clear();active(false);setDiscard(false);setError('');setNotice('已放弃这次未保存修改，原稿保持不变。');}catch(e){setError(String(e));}}
  async function save(){
    if(locked.current)return;locked.current=true;setSaving(true);setError('');setNotice('');
    try{
      const changed=journal.entry?.content!==journal.entry?.base.content;
      const saved=await journal.save();
      await onOpen(saved.id);
      journal.clear();active(false);setDiscard(false);
      setNotice(changed?'手动修改已保存为新版本，旧稿保留。若要让后续章节按这稿接着写，请点“采用这稿”。':'正文没有变化，未增加版本。');
    }catch(e){setError(journal.entry?.phase==='saved'?`新版本已经保存，但页面未更新成功。点“打开已保存版本”即可，不需要再改一遍。${String(e)}`:`保存尚未确认，文字已保留；重试不会重复创建版本。${String(e)}`);}
    finally{locked.current=false;setSaving(false);render(n=>n+1);}
  }
  const pending=entry?.phase==='submitted';
  return <>
    <div className="manual-prose-tools">
      {editing?<><b>手动编辑正文</b><span>{Array.from(entry?.content||'').filter(c=>!c.match(/\s/u)).length} 字 · {entry?.phase==='saved'?'已保存，待载入':'未保存为版本'}</span><button className="cowrite-primary" disabled={saving||!!journal.problem} onClick={()=>void save()}>{saving?'正在保存…':entry?.phase==='saved'?'打开已保存版本':pending?'重试确认保存':'保存为新版本'}</button><button disabled={saving} onClick={pause}>暂存并退出编辑</button>{entry?.phase==='editing'&&<button disabled={saving} onClick={()=>setDiscard(true)}>放弃修改</button>}</>:<><button disabled={busy||saving||!!journal.problem} onClick={()=>void begin()}>{entry?'继续手动修改':'手动编辑'}</button><span>{entry?`《${entry.base.title}》有暂存的手动修改。`:'直接修改下方正文，保存时保留旧稿。'}</span></>}
    </div>
    {discard&&<div className="manual-prose-message" role="alert">确定放弃这次未保存的手动修改？原稿不会删除。<button onClick={abandon} disabled={saving}>确认放弃</button><button onClick={()=>setDiscard(false)}>继续编辑</button></div>}
    {error&&<div className="manual-prose-message cowrite-error" role="alert">{error}</div>}
    {notice&&<div className="manual-prose-message" role="status">{notice}</div>}
    <textarea ref={textarea} className={`cowrite-prose cowrite-selectable ${editing?'manual-prose-editing':''}`} readOnly={!editing||saving||entry?.phase!=='editing'} aria-label={editing?'手动编辑正文':'当前稿子，选中文字可局部修改'} value={editing?entry?.content||'':current.content} onChange={e=>change(e.target.value)} onSelect={e=>{if(busy||editing)return;const el=e.currentTarget;if(el.selectionEnd>el.selectionStart)onSelection({artifactId:current.id,start:el.selectionStart,end:el.selectionEnd,text:el.value.slice(el.selectionStart,el.selectionEnd)});}}/>
    <footer>{editing?'直接在正文里修改；保存前，AI仍只会读取原来的已保存版本。':reading?'选中文字后点“返回讨论”，告诉AI怎么改。':'自己改请点“手动编辑”；让AI改可以选中文字，再在右侧说怎么改。'}<button disabled={busy||editing||saving} onClick={onMaterials}>打开正文资料</button></footer>
  </>;
}
