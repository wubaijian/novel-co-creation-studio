import {distinctDeferredQuestions} from './questionDisplay';
import {invoke} from '@tauri-apps/api/core';
import {useCallback,useEffect,useRef,useState} from 'react';
import type {Artifact,CharacterProfile,OutlineSession,PreparationArea,Project,SettingQuestion,SettingSession} from './App';
import CharacterNaming from './CharacterNaming';
import PreparationOverview from './PreparationOverview';
import Brainstorm from './Brainstorm';
import ConflictDiscussion from './ConflictDiscussion';
import {useDiscussionInput} from './useDiscussionInput';
import {integrationStamp,pendingSettingItems,preparationReviewHeading,proposalPreview,provenance,reviewEdit,shortText} from './preparationReview';
import type {ReviewEdit,ReviewItem} from './preparationReview';
import './PreparationRoom.css';
import {discussionDisplay,discussionRecap} from './discussionDisplay';

const areas:[PreparationArea,string,string][]=[
 ['book','全书走向','聊故事大致往哪走，不必提前定死每卷、每章。'],
 ['premise','故事核心','从一个人物、爽点或画面开始，理清你最想写的故事。'],
 ['ending','结局方向','可以只有一种感受，也可以暂时不决定结局。'],
 ['world','世界与规则','只澄清会影响当前故事的规则，没用到的以后补。'],
 ['character','人物与关系','选中谁，就接着聊谁。也可以指定另一个人来聊他们的关系。'],
 ['arrangements','各卷、各章的安排','选中哪一段就聊哪一段；只准备现在需要写的部分。'],
 ['continuity','伏笔与时间线','分清已发生的事、未来计划和未决定的线索，不强迫安排回收章节。'],
];
const meta=(a:Artifact)=>{try{return JSON.parse(a.metadataJson);}catch{return {};}};
const usable=(a:Artifact)=>!['trashed','rejected','deprecated'].includes(a.status);
const outlineLabels:Record<string,string>={book:'全书走向',volume:'卷',phase:'阶段',chapter:'章节',scene:'场景',storyline:'故事线'};
type Props={project:Project;initialArea?:PreparationArea;onWrite:()=>void;onLegacy:()=>void};

export default function PreparationRoom({project,initialArea='book',onWrite,onLegacy}:Props){
 const [area,setArea]=useState(initialArea);
 const [overview,setOverview]=useState(true);
 const [profiles,setProfiles]=useState<CharacterProfile[]>([]);
 const [artifacts,setArtifacts]=useState<Artifact[]>([]);
 const [selection,setSelection]=useDiscussionInput<Record<string,string>>(`${project.id}-preparation-selection`,{});
 const [busy,setBusy]=useState(false);
 const [loading,setLoading]=useState(true);
 const [error,setError]=useState('');
 const [newOpen,setNewOpen]=useState(false);
 const [name,setName]=useState('');
 const [newType,setNewType]=useState('volume');
 const [parentId,setParentId]=useState('');
 const [naming,setNaming]=useState(false);
 const outline=area==='book'||area==='arrangements';
 const rows=artifacts.filter(a=>a.kind==='outline'&&usable(a)&&(area==='book'?meta(a).nodeType==='book':meta(a).nodeType!=='book'));
 const target=outline?(rows.find(a=>a.id===selection[area])||rows[0])?.id||'':area==='character'?(profiles.find(p=>p.id===selection.character)||profiles[0])?.id||'':area==='world'?(selection.world==='rules'?'rules':'world'):area;
 const selectedArtifact=outline?rows.find(a=>a.id===target):undefined;
 const selectedProfile=profiles.find(p=>p.id===target);
 const title=outline?selectedArtifact?.title:area==='character'?selectedProfile?.name:area==='world'?(target==='rules'?'特殊能力规则':'世界与秩序'):areas.find(a=>a[0]===area)?.[1];
 const section=area==='character'?`character_profile__${target}`:target;
 const refresh=useCallback(async()=>{
   const [a,p]=await Promise.all([invoke<Artifact[]>('list_artifacts',{projectId:project.id,kind:null}),invoke<CharacterProfile[]>('list_character_profiles',{projectId:project.id})]);
   setArtifacts(a);setProfiles(p.filter(p=>!['trashed','deprecated'].includes(p.status)));setError('');
 },[project.id]);
 useEffect(()=>{refresh().catch(e=>setError(String(e))).finally(()=>setLoading(false));},[refresh]);
 function choose(id:PreparationArea){setArea(id);setNewOpen(false);setOverview(false);}
 async function create(){
   if(!name.trim())return;
   const duplicate=area==='character'?undefined:artifacts.find(a=>a.kind==='outline'&&usable(a)&&!a.content.trim()&&a.title===name.trim()&&meta(a).nodeType===(area==='book'?'book':newType)&&(meta(a).parentId||'')===(area==='book'?'':parentId));
   if(duplicate){setSelection(v=>({...v,[area]:duplicate.id}));setNewOpen(false);setError('已经有一个同名的空白部分，已为你打开，没有重复创建。');return;}
   setBusy(true);setError('');
   try{
     const saved=area==='character'?await invoke<CharacterProfile>('create_character_profile',{projectId:project.id,name:name.trim(),role:profiles.length?'character':'protagonist'}):await invoke<Artifact>('save_artifact',{artifact:{id:'',projectId:project.id,kind:'outline',title:name.trim(),content:'',status:'provisional',metadataJson:JSON.stringify({nodeType:area==='book'?'book':newType,parentId:area==='book'?'':parentId,characterIds:[],storylineIds:[]}),updatedAt:''}});
     await refresh();setSelection(v=>({...v,[area]:saved.id}));setName('');setNewOpen(false);
   }catch(e){setError(String(e));}finally{setBusy(false);}
 }
 return <main className="simple-preparation">
  <header className="prep-header"><div><h1>{project.title}</h1><p>选一件事聊清楚。没想好的可以留着，随时回去写。</p></div><nav><button disabled={busy} onClick={onWrite}>回去写正文</button><details><summary>更多</summary><button disabled={busy} onClick={onLegacy}>完整工作区 · 历史版本与回收站</button></details></nav></header>
  {overview?<PreparationOverview key={project.id} projectId={project.id} areas={areas} onChoose={choose} onWrite={onWrite}/>:<div className="prep-shell"><aside className="prep-areas" aria-label="故事准备分类"><button disabled={busy} onClick={()=>setOverview(true)}>← 资料卡总览</button>{areas.map(([id,label])=><button key={id} disabled={busy} aria-current={id===area?'page':undefined} onClick={()=>choose(id)}>{label}</button>)}</aside>
  <section className="prep-work"><header><h2>{areas.find(a=>a[0]===area)?.[1]}</h2><p>{areas.find(a=>a[0]===area)?.[2]}</p></header>
   {error&&<div role="alert" className="prep-notice">{error}<button disabled={busy} onClick={()=>refresh().catch(e=>setError(String(e)))}>重新载入</button></div>}
   {loading?<p role="status">正在读取原有资料…</p>:<>
   <div className="prep-object-picker">
    {(outline||area==='character')&&<><label>{area==='character'?'正在讨论的人物':'正在讨论的部分'}<select disabled={busy} value={target} onChange={e=>setSelection(v=>({...v,[area]:e.target.value}))}>{!target&&<option value="">请新增一个{area==='character'?'人物':'部分'}</option>}{area==='character'?profiles.map(p=><option value={p.id} key={p.id}>{p.name}{p.role==='protagonist'?' · 主角':''}</option>):rows.map(a=><option value={a.id} key={a.id}>{a.title} · {outlineLabels[meta(a).nodeType]||'故事安排'}</option>)}</select></label><button disabled={busy} onClick={()=>setNewOpen(!newOpen)}>＋ 新增{area==='character'?'人物':'部分'}</button></>}
    {area==='character'&&target&&<button disabled={busy} onClick={()=>setNaming(true)}>取名与称呼</button>}
    {area==='world'&&<label>正在讨论<select disabled={busy} value={target} onChange={e=>setSelection(v=>({...v,world:e.target.value}))}><option value="world">世界与秩序</option><option value="rules">特殊能力规则</option></select></label>}
   </div>
   {newOpen&&<div className="prep-new" inert={busy}><label>名称<input value={name} onChange={e=>setName(e.target.value)} placeholder={area==='character'?'姓名或暂定称呼':'例如：第一卷 / 开场这一段'}/></label>{area==='arrangements'&&<><label>这一部分是<select value={newType} onChange={e=>{setNewType(e.target.value);setParentId('');}}>{['volume','phase','chapter','scene','storyline'].map(t=><option value={t} key={t}>{outlineLabels[t]}</option>)}</select></label><label>属于哪一部分<select value={parentId} onChange={e=>setParentId(e.target.value)}><option value="">暂不关联</option>{artifacts.filter(a=>a.kind==='outline'&&usable(a)&&({volume:['book'],phase:['book','volume'],chapter:['book','volume','phase'],scene:['chapter'],storyline:['book']}[newType]||[]).includes(meta(a).nodeType)).map(a=><option key={a.id} value={a.id}>{a.title}</option>)}</select></label></>}<button disabled={busy||!name.trim()} onClick={create}>建立并开始聊</button><button disabled={busy} onClick={()=>setNewOpen(false)}>取消</button></div>}
   {target?<Discussion key={`${project.id}-${outline?'outline':'setting'}-${section}`} project={project} kind={outline?'outline':'setting'} target={outline?target:section} title={title||'当前部分'} artifact={selectedArtifact} artifacts={artifacts} profiles={area==='character'?profiles:[]} profileId={area==='character'?target:''} onBusy={setBusy} onRefresh={refresh} onWrite={onWrite}/>:<p>先新增一个{area==='character'?'人物':'部分'}。只需要一个暂定名字，不必填完整资料。</p>}
   {area==='continuity'&&<details className="prep-history"><summary>原有伏笔与时间线资料</summary>{artifacts.filter(a=>a.kind==='continuity'&&usable(a)).map(a=><details key={a.id}><summary>{a.title} · {a.status==='confirmed'?'已确认':'历史参考，未确认'}</summary><pre>{a.content}</pre></details>)}</details>}
   </>}
  </section></div>}
  {naming&&<CharacterNaming projectId={project.id} initialCharacterId={target} onClose={()=>setNaming(false)} onSaved={refresh}/>}
 </main>;
}

type ReviewState={sessionId:string;lastMessageId:string;baseArtifact?:Artifact;items:Record<string,ReviewEdit>;questions:string[];outlineText:string;manualOutline:boolean;checked:boolean;integrationId?:string;integrationStamp?:string;integrationSummary?:string;integrationIssues?:IntegrationIssue[]};
type IntegrationIssue={itemIds:string[];message:string};
type IntegrationRequest={requestId:string;projectId:string;targetId:string;sessionId:string;lastMessageId:string;baseArtifact:Artifact;entries:ReviewEdit[]};
type IntegrationResult={content:string;summary:string;issues:IntegrationIssue[]};
type Session=SettingSession|OutlineSession;
function Discussion({project,kind,target,title,artifact,artifacts,profiles,profileId,onBusy,onRefresh,onWrite}:{project:Project;kind:'setting'|'outline';target:string;title:string;artifact?:Artifact;artifacts:Artifact[];profiles:CharacterProfile[];profileId:string;onBusy:(v:boolean)=>void;onRefresh:()=>Promise<void>;onWrite:()=>void}){
 const scope=`${project.id}-${kind}-${target}`;
 const [text,setText]=useDiscussionInput<string>(`${scope}-text`,'');
 const [answers,setAnswers]=useDiscussionInput<Record<string,string>>(`${scope}-answers`,{});
 const [review,setReview]=useDiscussionInput<ReviewState|null>(`${scope}-simple-review`,null);
 const [submitted,setSubmitted]=useDiscussionInput<Record<string,unknown>|null>(`${scope}-review-request`,null);
 const [feedback,setFeedback]=useDiscussionInput<Record<string,string>>(`${scope}-feedback`,{});
 const [partner,setPartner]=useDiscussionInput<string>(`${scope}-partner`,'');
 const [integrationRequest,setIntegrationRequest]=useDiscussionInput<IntegrationRequest|null>(scope+'-integration-request',null);
 const [session,setSession]=useState<Session|null>(null);
  const [busy,setBusy]=useState(false);
 const [loading,setLoading]=useState(true);
 const [notice,setNotice]=useState('');
 const [reviewOpen,setReviewOpen]=useState(false);
 const [brainOpen,setBrainOpen]=useState(false),[brainBusy,setBrainBusy]=useState(false);
 const [conflictId,setConflictId]=useState('');
 const [conflictReviewBackup,setConflictReviewBackup]=useDiscussionInput<ReviewState|null>(scope+'-before-conflict-review',null);
 const modalRef=useRef<HTMLDialogElement>(null);
 useEffect(()=>{if(reviewOpen&&modalRef.current&&!modalRef.current.open)modalRef.current.showModal();},[reviewOpen]);
 const [historyOpen,setHistoryOpen]=useState(false);
 const [showQuestions,setShowQuestions]=useState(false);
 const alive=useRef(true);
 const args={projectId:project.id,...(kind==='setting'?{section:target}:{artifactId:target})};
 const reload=useCallback(async()=>{
   const data=await invoke<Session>(`load_${kind}_session`,{projectId:project.id,...(kind==='setting'?{section:target}:{artifactId:target})});
   if(alive.current)setSession(data);
   return data;
 },[kind,target,project.id]);
 useEffect(()=>{alive.current=true;reload().catch(e=>setNotice(String(e))).finally(()=>{if(alive.current)setLoading(false);});return()=>{alive.current=false;};},[reload]);
 useEffect(()=>{onBusy(busy||brainBusy);},[busy,brainBusy,onBusy]);
 const setting=session&&'draftItems'in session?session:null;
 const outline=session&&'changes'in session?session:null;
 const formal=setting?.memoryItems.filter(m=>m.status==='confirmed')||[];
 const items:ReviewItem[]=setting?pendingSettingItems(setting.draftItems,formal).map(d=>({...d,conflict:d.conflicts.map(c=>`${c.description} ${c.impact}`).join('\n')})):outline?.changes.filter(c=>['pending','deferred'].includes(c.status)).map(c=>({...c,conflict:c.conflictText}))||[];
 const questions=session?.questions||[];
 const openQuestions=questions.filter(q=>q.status==='open');
 const pendingQuestions=questions.filter(q=>q.status==='pending_confirmation');
 const pendingCount=items.length+pendingQuestions.length;
 const hasConfirmed=kind==='outline'?artifact?.status==='confirmed':setting?.draftItems.some(d=>d.status==='confirmed')||false;
 const ready=session?.lastTurn?.sectionReady;
 const lastAuthor=session?.messages.filter(m=>m.role==='user').at(-1);
 const blocked=busy||brainBusy||loading||!!submitted;
 const lastMessageId=session?.messages.at(-1)?.id||'';
 const parent=artifact?artifacts.find(a=>a.id===meta(artifact).parentId):undefined;
 async function action(fn:()=>Promise<void>){if(busy)return;setBusy(true);setNotice('');try{await fn();}catch(e){setNotice(String(e));}finally{setBusy(false);}}
 async function ensureActive(){
   if(!session)return;
   if(session.status==='completed')await invoke(`start_${kind}_supplement`,args);
   else if(session.status==='review')await invoke(`resume_${kind}_session`,args);
 }
 async function send(extra?:string){
   if(blocked||!session)return;
   const answerRows=openQuestions.filter(q=>answers[q.id]?.trim()).map(q=>({questionId:q.id,answer:answers[q.id].trim()}));
   const content=extra||text.trim();if(!content&&!answerRows.length)return;
   await action(async()=>{
     await ensureActive();
     const other=profiles.find(p=>p.id===partner);
     try{
       await invoke(`generate_${kind}_turn`,{...args,answers:extra?[]:answerRows,content:other?`本次重点讨论“${title}”与“${other.name}”的关系，设定仍归入当前人物讨论。\n${content}`:content});
       if(!extra){setText('');setAnswers({});}
       await reload();setNotice('这次对话已保存。提取结果在右侧，尚未成为正式设定。');
     }catch(e){await reload().catch(()=>{});throw new Error(`${e}\n你的输入仍保留。若下方对话已有这句话，说明原话已记录，请先核对再决定是否重发。`);}
   });
 }
 async function questionAction(q:SettingQuestion,actionName:string){await action(async()=>{await invoke(`update_${kind}_question_status`,{...args,questionId:q.id,action:actionName});await reload();setNotice(actionName==='defer'?'已留到以后，可以在“以后再聊的问题”中找回。':'已重新打开这个问题。');});}
 async function candidates(q:SettingQuestion,variation=false){await action(async()=>{await ensureActive();await invoke(kind==='setting'?'generate_setting_candidates':'generate_outline_candidates',{...args,questionId:q.id,feedback:feedback[q.id]||(variation?'这些方案不合适，请换一个思路，不要仅改措辞。':'')});await reload();setShowQuestions(true);});}
 function openReview(){
   if(!session)return;
   if(!review||review.sessionId!==session.sessionId)setReview({sessionId:session.sessionId,lastMessageId,baseArtifact:artifact,items:Object.fromEntries(items.map(i=>[i.id,reviewEdit(i)])),questions:[],outlineText:artifact?.content||'',manualOutline:false,checked:false});
   setReviewOpen(true);
 }
 async function returnFromConflict(){
   if(review&&(review.manualOutline||Object.values(review.items).some(e=>{const i=items.find(v=>v.id===e.id);return i&&(e.title!==i.title||e.content!==i.content);})))setConflictReviewBackup(review);
   const data=await reload();
   const fresh:ReviewItem[]='draftItems'in data?pendingSettingItems(data.draftItems,data.memoryItems.filter(m=>m.status==='confirmed')).map(d=>({...d,conflict:d.conflicts.map(c=>c.description+' '+c.impact).join('\n')})):data.changes.filter(c=>['pending','deferred'].includes(c.status)).map(c=>({...c,conflict:c.conflictText}));
   setReview(previous=>previous?{...previous,lastMessageId:data.messages.at(-1)?.id||'',checked:false,items:Object.fromEntries(fresh.map(i=>[i.id,previous.items[i.id]?.expectedUpdatedAt===i.updatedAt?previous.items[i.id]:reviewEdit(i)]))}:{sessionId:data.sessionId,lastMessageId:data.messages.at(-1)?.id||'',baseArtifact:artifact,items:Object.fromEntries(fresh.map(i=>[i.id,reviewEdit(i)])),questions:[],outlineText:artifact?.content||'',manualOutline:false,checked:false});
   setConflictId('');setReviewOpen(true);setNotice('已返回同一条整理。调整稿仍需确认；其他手动审阅内容保留，请核对完整大纲。');
 }
 function editItem(item:ReviewItem,patch:Partial<ReviewEdit>){
   if(!review)return;setReview({...review,checked:false,items:{...review.items,[item.id]:{...(review.items[item.id]||reviewEdit(item)),...patch}}});
 }
 function refreshReview(){if(!session)return;setReview({sessionId:session.sessionId,lastMessageId,baseArtifact:artifact,items:Object.fromEntries(items.map(i=>[i.id,reviewEdit(i)])),questions:[],outlineText:artifact?.content||'',manualOutline:false,checked:false});}
 const preview=review?.manualOutline?review.outlineText:proposalPreview(review?.baseArtifact?.content||'',items,review?.items||{});
 const stale=!!review&&(review.sessionId!==session?.sessionId||review.lastMessageId!==lastMessageId||(kind==='outline'&&JSON.stringify(review.baseArtifact)!==JSON.stringify(artifact))||Object.values(review.items).some(e=>{const i=items.find(i=>i.id===e.id);return !i||i.updatedAt!==e.expectedUpdatedAt;}));
 const integrationEntries=items.map(i=>review?.items[i.id]||{...reviewEdit(i),decision:'later' as const});
 const currentStamp=integrationStamp(review?.baseArtifact,review?.sessionId||'',review?.lastMessageId||'',integrationEntries);
 const integrationCurrent=review?.integrationStamp===currentStamp;
 const integrationIssues=integrationCurrent?review?.integrationIssues||[]:[];
 const needsManual=kind==='outline'&&(integrationEntries.some(e=>e.decision==='confirm')||!!review?.integrationId)&&(!integrationCurrent||integrationIssues.length>0);
 const hasConflicts=items.some(i=>i.conflict&&review?.items[i.id]?.decision==='confirm');
 async function integrate(retry=false){
   if(!review?.baseArtifact||!session||blocked)return;
   const request=retry?integrationRequest:{requestId:crypto.randomUUID(),projectId:project.id,targetId:target,sessionId:review.sessionId,lastMessageId:review.lastMessageId,baseArtifact:review.baseArtifact,entries:integrationEntries};
   if(!request)return;
   await action(async()=>{
     setConflictReviewBackup(review);setIntegrationRequest(request);
     const result=await invoke<IntegrationResult>('integrate_preparation_outline',{request});
     const stamp=integrationStamp(request.baseArtifact,request.sessionId,request.lastMessageId,request.entries);
     setReview(previous=>previous?{...previous,checked:false,integrationId:request.requestId,integrationStamp:stamp,integrationSummary:result.summary,integrationIssues:result.issues,...(!result.issues.length?{outlineText:result.content,manualOutline:true}:{})}:previous);
     setIntegrationRequest(null);setNotice(result.issues.length?'还有具体问题需要处理，已列在完整大纲上方。旧稿未改变。':'已按你的选择整合，请阅读完整稿后确认；尚未写入正式大纲。');
   });
 }
 const confirmationReason=busy||brainBusy?'正在处理，请稍候。':loading?'正在载入资料。':submitted?'请先核实上次保存结果。':stale?'讨论或原大纲已变化，请载入最新整理。':hasConflicts?'本次采用的条目仍有冲突，请处理对应条目。':integrationRequest?'上次整合尚未完成，请找回或重试，或结束这次请求。':integrationIssues.length?'请处理完整大纲上方列出的具体问题。':needsManual?(review?.integrationId?'选择或内容已变化，请重新按选择整合大纲。':'下一步：点击“按我的选择整合大纲”，得到落实修改后的完整稿。'):kind==='outline'&&!preview.trim()?'完整大纲还是空的，请先补充内容。':!review?.checked?'请核对内容，然后勾选下方“我已核对”。':'可以确认保存；不采用和以后再想的条目不会阻止确认。';
 async function confirm(){
   if(!session||!review||stale||hasConflicts||needsManual||integrationRequest||!review.checked)return;
   const request=submitted||{operationId:crypto.randomUUID(),projectId:project.id,kind,targetId:target,sessionId:session.sessionId,lastMessageId:review.lastMessageId,entries:items.map(i=>review.items[i.id]||{...reviewEdit(i),decision:'later'}),questions:pendingQuestions.filter(q=>review.questions.includes(q.id)).map(q=>({id:q.id,expectedUpdatedAt:q.updatedAt})),baseArtifact:kind==='outline'?review.baseArtifact:null,outlineContent:kind==='outline'?preview:null,integrationId:kind==='outline'&&integrationCurrent?review.integrationId:null};
   await submit(request);
 }
 async function submit(request:Record<string,unknown>){
   await action(async()=>{
     // Persist the exact request before sending: uncertain results can only retry this same operation.
     localStorage.setItem(`novel-discussion-input-v1-${scope}-review-request`,JSON.stringify(request));setSubmitted(request);
     try{await invoke('confirm_preparation_review',{request});}
     catch(e){if(String(e).startsWith('未保存：'))setSubmitted(null);throw e;}
     await reload();await onRefresh();
     setSubmitted(null);setReview(null);setReviewOpen(false);
     setNotice('已保存：采用的内容已经确定，其余仍留在本次整理中。可以继续聊，也可以直接写正文。');
   });
 }
 return <div className="prep-discussion">
  {conflictId&&<ConflictDiscussion key={conflictId} projectId={project.id} kind={kind} targetId={target} itemId={conflictId} onBusy={setBrainBusy} onClose={()=>void returnFromConflict().catch(e=>setNotice(String(e)))} onUpdated={returnFromConflict}/>}
  <div className="prep-resume"><h3>接着聊「{title}」</h3><div><b>已经确定</b><p>{kind==='outline'?(artifact?.status==='confirmed'?shortText(artifact.content):'目前是未确认的故事草案。'):formal.length?formal.slice(0,3).map(m=>shortText(m.content,85)).join('；'):'还没有正式确定的内容，从你已有的想法开始就好。'}</p></div><div><b>上次聊到</b><p>{lastAuthor?discussionRecap(lastAuthor.content):'这段会话还没有开始；右侧可以查看之前保存的资料。'}{items.length?` 还有 ${items.length} 条整理待你决定。`:''}</p></div><div><b>接下来可以</b><p>{ready?`这一部分已够继续写了。${session?.lastTurn?.readyReason||'其他细节可以以后补。'}`:openQuestions[0]?`可以聊聊：${openQuestions[0].question}`:'说说你想新增或修改什么；没有新想法也可以回去写正文。'}</p></div></div>
  {notice&&<div className="prep-notice" role="status">{notice}</div>}
  {submitted&&<div className="prep-warning" role="alert">上次确认的结果尚未核实。为避免重复保存，先核实同一次提交。<button disabled={busy} onClick={()=>submit(submitted)}>核实上次保存</button></div>}
  <div className="prep-room-columns"><section className="prep-conversation">
   {parent&&<details className="prep-parent"><summary>上层方向：{parent.title} · {parent.status==='confirmed'?'已确认':'仅供参考，尚未确认'}</summary><pre>{parent.content}</pre></details>}
   {profiles.length>1&&<label className="prep-partner">这次想聊谁与谁的关系？<select disabled={blocked} value={partner} onChange={e=>setPartner(e.target.value)}><option value="">只聊{title}自己</option>{profiles.filter(p=>p.id!==profileId).map(p=><option key={p.id} value={p.id}>{title} ↔ {p.name}</option>)}</select></label>}
   {loading?<p role="status">正在接上这段讨论…</p>:!session?<button onClick={()=>reload().catch(e=>setNotice(String(e)))}>重新载入讨论</button>:<>
   <div className="prep-chat-log" aria-label="当前讨论记录">{(historyOpen?session.messages:session.messages.slice(-4)).map(m=><article key={m.id} className={m.role==='user'?'is-author':''}><b>{m.role==='user'?'你':'共创助手'}</b><p>{discussionDisplay(m.content)}</p></article>)}{!session.messages.length&&<p>直接说你的想法。不必按顺序回答，也不必一次想完整。</p>}</div>
   {session.messages.length>4&&<button className="prep-text-button" onClick={()=>setHistoryOpen(!historyOpen)}>{historyOpen?'收起较早对话':`查看这段会话的全部 ${session.messages.length} 条记录`}</button>}
   <div className="prep-question-heading">{<button className="primary" disabled={blocked} onClick={()=>setBrainOpen(true)}>帮我构思</button>}<button disabled={blocked} onClick={()=>setShowQuestions(!showQuestions)}>{showQuestions?'收起':'看看'}可以聊的问题（{openQuestions.length}）</button><small>可一次回答多个，也可以不答。</small></div>
   {showQuestions&&openQuestions.map(q=><article className="prep-question" key={q.id}><h4>{q.question}</h4>{q.answerHint&&<p>{q.answerHint}</p>}<textarea aria-label={q.question} rows={2} disabled={blocked} placeholder="直接用自己的话说；没想好可以留空" value={answers[q.id]||''} onChange={e=>setAnswers(v=>({...v,[q.id]:e.target.value}))}/><div className="prep-actions"><button disabled={blocked} onClick={()=>candidates(q)}>帮我想想</button><button disabled={blocked} onClick={()=>questionAction(q,'defer')}>这个以后再说</button><button disabled={blocked} onClick={()=>action(async()=>{await invoke(`rephrase_${kind}_question`,{...args,questionId:q.id});await reload();})}>换个好懂的问法</button></div>{q.candidates.filter(c=>c.status==='active').map(c=><div className="prep-candidate" key={c.id}><b>AI 建议 · {c.title}</b><p>{c.content}</p>{c.impact&&<p>影响：{c.impact}</p>}<button disabled={blocked} onClick={()=>action(async()=>{await invoke(kind==='setting'?'adopt_setting_candidate':'adopt_outline_candidate',{...args,candidateId:c.id,modification:''});await reload();setNotice('已放进本次整理，尚未成为正式设定。');})}>放进本次整理</button></div>)}{q.candidates.some(c=>c.status==='active')&&<><input aria-label={`换方向的意见：${q.question}`} disabled={blocked} value={feedback[q.id]||''} onChange={e=>setFeedback(v=>({...v,[q.id]:e.target.value}))} placeholder="不喜欢哪里？可不填，也可以直接说自己的方向"/><button disabled={blocked} onClick={()=>candidates(q,true)}>都不合适，换个方向</button></>}</article>)}
   <form className="prep-compose" onSubmit={e=>{e.preventDefault();void send();}}><label htmlFor={`thought-${target}`}>你的想法</label><textarea id={`thought-${target}`} disabled={blocked} rows={5} value={text} onChange={e=>setText(e.target.value)} placeholder="补充一个想法、修改之前的内容，或说‘我没想好，帮我提个方向’…"/><div className="prep-actions"><button className="primary" disabled={blocked||(!text.trim()&&!Object.values(answers).some(v=>v.trim()))}>{busy?'正在处理…':'继续聊'}</button>{(pendingCount>0||kind==='outline')&&<button type="button" disabled={blocked} onClick={openReview}>{pendingCount?`整理给我看（${pendingCount}）`:artifact?.status==='confirmed'?'查看或修改已确认大纲':'查看并确认大纲'}</button>}<button type="button" disabled={blocked} onClick={()=>{if(openQuestions[0])void candidates(openQuestions[0]);else void send('我还没想好，请根据已有正式设定，为当前讨论部分提出一个可以继续修改的方向，不要定死后面的细节。');}}>帮我想想</button></div><small>输入会在本机暂存；发送后的对话会保存。只有你确认的整理才是正式设定。</small></form>
   {(ready||session.status==='review'||session.roundCount>=session.roundLimit)&&<div className="prep-enough">{ready?'这一部分已够继续写了。':'已经聊了一段，可以先看看整理，不必继续追问细节。'}<button disabled={blocked} onClick={onWrite}>回去写正文</button></div>}
   <details className="prep-history"><summary>以后再聊的问题与其他记录</summary>{distinctDeferredQuestions(questions.filter(q=>['deferred','later'].includes(q.status))).map(q=><p key={q.id}>{q.question}<button disabled={blocked} onClick={()=>questionAction(q,'reopen')}>继续聊这个</button></p>)}{kind==='outline'&&outline?.snapshots.map(s=><details key={s.id}><summary>{s.title}</summary><pre>{s.content}</pre></details>)}<small>相同且未回答的延后问题已合并显示，原记录保留。更早的历史版本与回收站仍在顶部“更多”中。</small></details>
   </>}
  </section><aside className="prep-records"><section><h3>已确定</h3><small>写正文会参考这里；旧内容不因讨论而改变。</small>{kind==='outline'?<details open><summary>{artifact?.title} · {artifact?.status==='confirmed'?'已确认':'未确认草案'}</summary><pre>{artifact?.content||'还没有内容。'}</pre></details>:formal.length?formal.map(m=><details key={m.id}><summary>{m.title}</summary><pre>{m.content}</pre><small>依据：{m.sourceText||'历史确认记录'}</small></details>):<p>还没有确认内容。</p>}</section><section><h3>{preparationReviewHeading(pendingCount,hasConfirmed)}</h3><small>{pendingCount?`还有 ${pendingCount} 项待你处理；聊天保存不等于正式确认。`:hasConfirmed?'采用的内容已保存，可在上方“已确定”查看，无需重复确认。':'没有待确认的新整理，可以继续聊，也可以直接写正文。'}</small>{items.map(i=><article key={i.id}><b>{i.title}</b><p>{shortText(i.content,180)}</p><small>{provenance(i.sourceText)}</small>{i.conflict&&<p className="prep-conflict">与旧内容可能冲突，需要先讨论</p>}</article>)}{pendingQuestions.length>0&&<p>另有 {pendingQuestions.length} 条回答理解待核对，一起放在整理页。</p>}{(pendingCount>0||kind==='outline')&&<button disabled={blocked||!session} onClick={openReview}>{pendingCount?'整理给我看':artifact?.status==='confirmed'?'查看或修改已确认大纲':'查看并确认大纲'}</button>}</section>{setting&&setting.memoryItems.some(m=>["provisional","unresolved"].includes(m.status))&&<details><summary>以前留下的想法 · 尚未确定</summary>{setting.memoryItems.filter(m=>["provisional","unresolved"].includes(m.status)).map(m=><article key={m.id}><b>{m.title}</b><p>{m.content}</p><button disabled={blocked} onClick={()=>setText(`我想接着讨论之前留下的“${m.title}”：${m.content}`)}>接着聊这条</button></article>)}</details>}{setting?.proseRecords?.length?<details><summary>正文中出现的资料 · 单独核对</summary>{setting.proseRecords.map(r=><article key={r.id}><b>{r.title}</b><p>{r.content}</p></article>)}</details>:null}</aside></div>
  {reviewOpen&&review&&<dialog ref={modalRef} className="prep-review-backdrop" onCancel={e=>{e.preventDefault();if(!busy)setReviewOpen(false);}}><section className="prep-review-dialog" role="dialog" aria-modal="true" aria-labelledby="prep-review-title"><header><div><h2 id="prep-review-title">这次聊出的内容</h2><p>修改后，一次确认。留到以后与不采用的条目不会成为正式设定。</p></div><button disabled={busy} onClick={()=>setReviewOpen(false)}>暂时收起</button></header><div className="prep-review-body">
   {notice&&<div className="prep-notice" role="alert">{notice}{submitted&&<button disabled={busy} onClick={()=>submit(submitted)}>核实上次保存</button>}</div>}
   {stale&&<div className="prep-warning">讨论已经变化，旧的审阅修改仍保留。请先展开并复制需要保留的文字，再载入最新整理。<details><summary>查看之前修改的文字</summary><pre>{Object.values(review.items).map(e=>`${e.title}\n${e.content}`).join("\n\n")}{review.manualOutline?`\n\n${review.outlineText}`:""}</pre></details><button disabled={blocked} onClick={refreshReview}>重新载入最新整理</button></div>}
   {!items.length&&<p>还没有待决定的新整理。{kind==='setting'?'可以继续聊，不需要为了完成准备而凑设定。':'你也可以直接在下面修改现有大纲。'}</p>}
   {conflictReviewBackup&&<details><summary>冲突讨论前的手动审阅草稿 · 保留供对照</summary><pre>{Object.values(conflictReviewBackup.items).map(e=>e.title+'\n'+e.content).join('\n\n')}{conflictReviewBackup.manualOutline?'\n\n完整大纲：\n'+conflictReviewBackup.outlineText:''}</pre></details>}
   {items.length>0&&<p>本次采用 {integrationEntries.filter(e=>e.decision==='confirm').length} 条 · 采用中需处理 {items.filter(i=>i.conflict&&review.items[i.id]?.decision==='confirm').length} 条。不采用和以后再想的条目不会阻止其他内容确认。</p>}
   <details><summary>已解决或已结束的调整</summary>{(outline?.changes.filter(c=>['accepted','rejected'].includes(c.status)&&c.reason.startsWith('冲突讨论后的待确认调整'))||setting?.draftItems.filter(d=>['confirmed','rejected'].includes(d.status)&&d.reason.startsWith('冲突讨论后的待确认调整'))||[]).map(i=><div key={i.id}><b>{i.title} · {['accepted','confirmed'].includes(i.status)?'已解决':'未采用'}</b><button disabled={blocked} onClick={()=>{setConflictId(i.id);setReviewOpen(false);}}>查看处理记录</button></div>)}</details>
   {items.map(i=>{const edit=review.items[i.id]||{...reviewEdit(i),decision:'later' as const};return <article className="prep-review-item" key={i.id}><header><small>{provenance(i.sourceText)}{i.changeKind?` · ${{add:'新增',update:'修改',remove:'删除',defer:'暂缓'}[i.changeKind]||'变化'}`:''}</small><select aria-label={`${i.title}的处理方式`} disabled={blocked} value={edit.decision} onChange={e=>editItem(i,{decision:e.target.value as ReviewEdit['decision']})}><option value="confirm" disabled={!!i.conflict}>采用</option><option value="later">以后再想</option><option value="reject">不采用</option></select></header><input aria-label="整理标题" disabled={blocked} value={edit.title} onChange={e=>editItem(i,{title:e.target.value})}/><textarea aria-label={`${i.title}的整理内容`} rows={3} disabled={blocked} value={edit.content} onChange={e=>editItem(i,{content:e.target.value})}/><details><summary>查看原话与整理依据</summary><p>{i.sourceText||'原始记录没有标明来源，请谨慎核对。'}</p><p>{i.reason}</p></details>{i.conflict&&<div className="prep-conflict"><b>还需讨论：矛盾、提醒或尚未决定的地方</b><p>{i.conflict}</p><button disabled={blocked} onClick={()=>{setConflictId(i.id);setReviewOpen(false);}}>继续讨论这处</button><small>也可以选择不采用来保留旧设定，或留到以后。</small></div>}{!i.conflict&&i.reason.startsWith("冲突讨论后的待确认调整")&&<div><b>待你确认 · 已更新原条目</b><button disabled={blocked} onClick={()=>{setConflictId(i.id);setReviewOpen(false);}}>查看这条的讨论与改前改后</button></div>}</article>;})}
   {pendingQuestions.map(q=><article key={q.id} className="prep-review-item"><b>{q.question}</b><p>你说：{q.authorAnswer}</p><p>整理理解：{q.aiUnderstanding||q.authorAnswer}</p><label><input type="checkbox" disabled={blocked} checked={review.questions.includes(q.id)} onChange={e=>setReview({...review,checked:false,questions:e.target.checked?[...review.questions,q.id]:review.questions.filter(id=>id!==q.id)})}/>这个理解正确，不必再问我（仅标记问题已答，不自动新增设定）</label><button disabled={blocked} onClick={()=>{setText(`关于“${q.question}”，我想修正之前的理解：`);setReviewOpen(false);}}>回去说清楚</button></article>)}
   {kind==='outline'&&<section className="prep-outline-preview"><h3>确认后使用的完整大纲</h3>
    <p>采用的修改会落实到全文；不采用保留原设定，以后再想的建议暂不写入。不要求现在想清所有细节。</p>
    <button className="primary" disabled={blocked||stale||hasConflicts||!!integrationRequest} onClick={()=>integrate()}>按我的选择整合大纲</button>
    <small>点击整合会调用大纲模型并产生 API 用量；不会自动确认或覆盖原大纲。</small>
    {integrationRequest&&<div className="prep-warning"><p>本次请求和原稿已保留。找回时优先读取已收到的结果；如尚未收到回复，重试可能再次产生模型用量。</p><button disabled={blocked} onClick={()=>integrate(true)}>找回或重试整合</button><button disabled={blocked} onClick={()=>setIntegrationRequest(null)}>保留原稿，结束这次请求</button></div>}
    {review.integrationSummary&&<div className="prep-notice"><b>这次改了什么{!integrationCurrent?' · 选择已变化，需重新整合':''}</b><p>{review.integrationSummary}</p></div>}
    {integrationIssues.map((issue,n)=><article className="prep-warning" key={n}><b>需要你决定：{issue.message}</b>{issue.itemIds.map(id=>{const item=items.find(i=>i.id===id);return item&&<div key={id}><p>{review.items[id]?.title||item.title}</p><button disabled={blocked} onClick={()=>{setConflictId(id);setReviewOpen(false);}}>讨论这处</button><button disabled={blocked} onClick={()=>editItem(item,{decision:'later'})}>以后再想</button><button disabled={blocked} onClick={()=>editItem(item,{decision:'reject'})}>不采用这条</button></div>;})}</article>)}
    <p role="status">{confirmationReason}</p>
    <textarea aria-label="确认后的完整大纲" disabled={blocked} rows={20} value={preview} onChange={e=>setReview({...review,outlineText:e.target.value,manualOutline:true,checked:false})}/>
    <p>确认时原样保存这里的全文，也可以手动修改。更改上方条目或采用选择后，需要重新整合。</p>
    {outline?.lastTurn?.draftRevision&&<details><summary>以前的 AI 建议稿 · 只供对照，不代表本次选择</summary><pre>{outline.lastTurn.draftRevision}</pre></details>}
    <details><summary>对照原大纲 · 确认前会自动保留历史版本</summary><pre>{artifact?.content}</pre></details></section>}
  </div><footer><p role="status">{confirmationReason}</p><label><input type="checkbox" disabled={blocked} checked={review.checked} onChange={e=>setReview({...review,checked:e.target.checked})}/>我已核对采用的内容{kind==='outline'?'和上方完整大纲（包括对旧内容的修改）':''}</label><button className="primary" disabled={blocked||stale||needsManual||hasConflicts||!!integrationRequest||(kind==='outline'&&!preview.trim())||!review.checked||(kind==='setting'&&!items.length&&!review.questions.length)} onClick={confirm}>确认这些内容</button></footer></section></dialog>}
 {brainOpen&&<Brainstorm projectId={project.id} section={kind==='outline'?`outline:${target}`:target} onBusy={setBrainBusy} onClose={()=>setBrainOpen(false)} onReview={async()=>{const data=await reload();if('draftItems' in data){const pending=pendingSettingItems(data.draftItems,data.memoryItems.filter(m=>m.status==='confirmed')).map(d=>({...d,conflict:d.conflicts.map(c=>c.description).join('；')}));setReview(previous=>previous?.sessionId===data.sessionId?previous:{sessionId:data.sessionId,lastMessageId:data.messages.at(-1)?.id||'',items:Object.fromEntries(pending.map(i=>[i.id,reviewEdit(i)])),questions:[],outlineText:'',manualOutline:false,checked:false});}else{setReview(previous=>previous?.sessionId===data.sessionId?previous:{sessionId:data.sessionId,lastMessageId:data.messages.at(-1)?.id||'',baseArtifact:artifact,items:Object.fromEntries(data.changes.filter(c=>['pending','deferred'].includes(c.status)).map(c=>[c.id,reviewEdit({...c,conflict:c.conflictText})])),questions:[],outlineText:artifact?.content||'',manualOutline:false,checked:false});}setBrainOpen(false);setReviewOpen(true);setNotice('已进入集中核对，候选不会自动成为正式设定。');}}/>}
 </div>;
}
