import {chapterLabel,type CoWriteState} from './cowriteTypes';

export function ChapterNext({state,busy,onOpen}:{state:CoWriteState|null;busy:boolean;onOpen:(action:string,id?:string)=>void}){
 const c=state?.activeChapter;if(!c||!state?.current)return null;
 const current=state.versions.find(v=>v.id===state.current!.id),used=state.versions.find(v=>v.id===c.usedId);
 const isUsed=c.usedId===state.current.id;
 const next=state.chapters.some(n=>n.number===c.number+1)?`打开${chapterLabel(c.number+1)}`:`开始${chapterLabel(c.number+1)}`;
 return <div className="cowrite-next-step" aria-label="本章完成后继续"><div><b>{isUsed?'这稿已采用，可接着写':`眼前${current?`第${current.ordinal}版`:'这稿'}还未采用`}</b><small>{isUsed?'采用不等于定稿，之后仍可修改。':c.usedId?`目前前文仍使用${used?`第${used.ordinal}版`:'另一份已采用稿'}，不是眼前这版。`:'满意后采用为前文，不要求定稿或补全大纲。'}</small></div><div><button className="cowrite-primary" disabled={busy||(!isUsed&&(!current||current.externallyChanged))} onClick={()=>onOpen(isUsed?'next':'adopt-next',c.id)}>{isUsed?next:`采用这稿并${next}`}</button>{c.usedId&&!isUsed&&<button disabled={busy} onClick={()=>onOpen('next',c.id)}>按原采用稿{next}</button>}</div></div>;
}

export default function ChapterShelf({state,busy,onOpen,onFragment,onDraft}:{state:CoWriteState|null;busy:boolean;onOpen:(action:string,id?:string)=>void;onFragment:()=>void;onDraft:(id:string)=>void}){
  const chapters=state?.chapters||[];
  const bound=new Set(chapters.flatMap(c=>c.draftIds));
  const seen=new Set<string>();
  const fragments=(state?.drafts||[]).filter(d=>{if(bound.has(d.id))return false;const root=state?.versions.find(v=>v.id===d.id)?.rootId||d.id;if(seen.has(root))return false;seen.add(root);return true;});
  const active=state?.activeChapter;
  return <aside className="cowrite-chapters" aria-label="小说章节">
    <header><h2>我的章节</h2><p>一章一章，把故事写出来。</p></header>
    <div className="cowrite-chapter-list">
      {!chapters.length&&<p className="cowrite-chapter-hint">还没有正文。无需先做大纲，可以从第一章开始。</p>}
      {chapters.map(c=><button key={c.id} aria-current={active?.id===c.id?'page':undefined} disabled={busy} onClick={()=>onOpen('select',c.id)}><b>{chapterLabel(c.number)}</b><span>{c.title||'还没起章名'}</span><small>{c.draftIds.length?`${c.draftIds.length}份修改版本`:'等待写第一稿'}</small></button>)}
    </div>
    <footer>
      {!chapters.length?<button className="cowrite-primary" disabled={busy||!state} onClick={()=>onOpen('first')}>开始写第一章</button>:active&&state?.current?<ChapterNext state={state} busy={busy} onOpen={onOpen}/>:active?<><small>先写出这一章，再继续下一章。</small>{active.usedId&&<button disabled={busy} onClick={()=>onOpen('next',active.id)}>按已采用稿进入{chapterLabel(active.number+1)}</button>}</>:<button disabled={busy} onClick={()=>onOpen('select',chapters.at(-1)!.id)}>回到章节创作</button>}
      <button disabled={busy||!state} onClick={onFragment}>随手试写片段</button>
      {!!fragments.length&&<details><summary>独立片段 / 旧稿 · {fragments.length}</summary>{fragments.map(d=><button key={d.id} disabled={busy} onClick={()=>onDraft(d.id)}>{d.title}</button>)}</details>}
    </footer>
  </aside>;
}
