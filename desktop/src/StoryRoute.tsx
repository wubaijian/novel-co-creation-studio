import {chapterLabel,type CoWriteState} from './cowriteTypes';
import {Modal} from './CoWritingReview';
import RouteSummary from './RouteSummary';
export default function StoryRoute({projectId,state,busy,onClose,onOpen,onPlan}:{projectId:string;state:CoWriteState;busy:boolean;onClose:()=>void;onOpen:(id:string)=>void;onPlan:()=>void}){
 const plans=state.sources.filter(s=>s.kind==='outline'&&s.authority!=='history');
 return <Modal title="故事路线" onClose={onClose}><div className="desk-panel"><p>按章节看故事进度。实线是已有正文，虚线是尚未写成正文的安排；规划可以变，不必提前填满。</p>
 <ol className="story-route">{[...state.chapters].sort((a,b)=>a.number-b.number).map(c=><li className={c.draftIds.length?'':'is-planned'} key={c.id}><small>{c.usedId?'已有采用稿':c.draftIds.length?'已有候选稿':'还没有正文'}{state.activeChapter?.id===c.id?' · 正在这里':''}</small><h3>{chapterLabel(c.number)} · {c.title||'尚未起章名'}</h3>{(c.currentId||c.usedId)&&<RouteSummary key={`${c.id}:${c.currentId||c.usedId}:${state.revision}`} projectId={projectId} artifactId={c.currentId||c.usedId} label={c.currentId&&c.currentId!==c.usedId?'当前候选稿':'已采用稿'}/>}<button disabled={busy} onClick={()=>onOpen(c.id)}>打开本章与讨论</button></li>)}</ol>
 {!state.chapters.length&&<p>还没有章节。回到创作页，说一个方向就能开始。</p>}
 <h3>未来的故事安排</h3><p className="desk-muted">以下是已有大纲资料，不代表正文已经发生，也不强制对应某一章。</p>
 <div className="story-route">{plans.map(s=><article className="is-planned" key={s.id}><small>{s.authority==='confirmed'?'已确认的规划 · 不是已发生剧情':'候选规划 · 尚未确认'}</small><h3>{s.title}</h3><details><summary>展开安排</summary><p>{s.content}</p></details></article>)}</div>
 {!plans.length&&<p>还没有未来安排也没关系，可以写着写着再想。</p>}<button disabled={busy} onClick={onPlan}>讨论接下来的走向</button><details><summary>详细规划</summary><p>原来的全书骨架、卷纲和场景节拍都保留在故事准备里，按需使用，不是必填步骤。</p><button disabled={busy} onClick={onPlan}>打开故事准备</button></details></div></Modal>;
}
