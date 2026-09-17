import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef, useState } from "react";
import "./CoWriting.css";
import "./ReadingLayout.css";
import "./CreativeDesk.css";
import ChapterOverview from './ChapterOverview';
import StoryRoute from './StoryRoute';
import {MemoryReview,VersionCompare,Modal} from './CoWritingReview';
import {DiscussionArchive,SourceCatalogue,SourceSnapshot} from './CoWritingMemory';
import VoiceStudio from './VoiceStudio';
import CharacterNaming from './CharacterNaming';
import RewriteReview from './RewriteReview';
import ReceivedReply from './ReceivedReply';
import RewriteOutcome from './RewriteOutcome';
import ProseRecords from './ProseRecords';
import ManualProse from './ManualProse';
import ChapterSummary from './ChapterSummary';
import WritingAdvice from './WritingAdvice';
import StageReviewEntry from './StageReview';
import {LengthStatus,LengthSettings} from './ChapterLength';
import ChapterShelf,{ChapterNext} from './CoWritingChapters';
import MemoryRecovery from './MemoryRecovery';
import MemoryAlerts from './MemoryAlerts';
import MemoryTurnStatus from './MemoryTurnStatus';
import LongMemory from './LongMemory';
import {chapterLabel,scopeLabel} from './cowriteTypes';
import type {CoWriteState as State,Reply,Turn,TextSelection,RewriteConfirmation} from './cowriteTypes';

export default function CoWriting({projectId,title,onExit,onMaterials,onPreparation}:{projectId:string;title:string;onExit:()=>void;onMaterials:(section:string)=>void;onPreparation?:()=>void}){
  const [state,setState]=useState<State|null>(null);
  const [input,setInput]=useState(()=>localStorage.getItem(`cowrite-input-${projectId}`)||"");
  const [working,setBusy]=useState(false);
  const [adviceOpen,setAdviceOpen]=useState(false);
  const [needsReload,setNeedsReload]=useState(false);
  const [manualActive,setManualActive]=useState(false);
  const busy=working||needsReload||manualActive;
  const [error,setError]=useState("");
  const [notice,setNotice]=useState("");
  const [materials,setMaterials]=useState(false);
  const [deskTab,setDeskTab]=useState<'chat'|'overview'|'pending'>('chat');
  const [routeOpen,setRouteOpen]=useState(false);
  const [chaptersOpen,setChaptersOpen]=useState(false);
  const [reading,setReading]=useState(false);
  const [voiceOpen,setVoiceOpen]=useState(false);
  const [namingOpen,setNamingOpen]=useState(false);
  const [lengthOpen,setLengthOpen]=useState(false);
  const [rewriteGoal,setRewriteGoal]=useState<string|null>(null);
  const [archiveArea,setArchiveArea]=useState<string|null>(null);
  const [requirementScope,setRequirementScope]=useState("auto");
  const [fragmentMode,setFragmentMode]=useState(()=>localStorage.getItem(`cowrite-fragment-${projectId}`)==='true');
  const [sourceFilter,setSourceFilter]=useState("recent");
  const [submitted,setSubmitted]=useState<{id:string;input:string}|null>(null);
  const [selection,setSelection]=useState<(TextSelection&{artifactId:string})|null>(()=>{try{const s=JSON.parse(localStorage.getItem(`cowrite-selection-${projectId}`)||'null');return s&&typeof s.artifactId==='string'&&typeof s.text==='string'&&Number.isInteger(s.start)&&Number.isInteger(s.end)&&s.start>=0&&s.end>s.start?s:null;}catch{return null;}});
  const [comparing,setComparing]=useState(false);
  const [reviewId,setReviewId]=useState('');
  const [receivedId,setReceivedId]=useState('');
  const [memoryRecoveryId,setMemoryRecoveryId]=useState('');
  const [summaryOpen,setSummaryOpen]=useState(false);
  const [summaryRefresh,setSummaryRefresh]=useState(0);
  const [longMemoryOpen,setLongMemoryOpen]=useState(false);
  const [proseOpen,setProseOpen]=useState(false);
  const alive=useRef(true);const inFlight=useRef(false);
  const composer=useRef<HTMLTextAreaElement>(null);const bottom=useRef<HTMLDivElement>(null);
  const reload=useCallback(async()=>{const next=await invoke<State>("load_cowrite",{projectId});if(alive.current){setState(next);setNeedsReload(false);}return next;},[projectId]);
  useEffect(()=>{alive.current=true;void reload().catch(e=>setError(String(e)));return()=>{alive.current=false;};},[reload]);
  useEffect(()=>{localStorage.setItem(`cowrite-input-${projectId}`,input);},[input,projectId]);
  useEffect(()=>{localStorage.setItem(`cowrite-fragment-${projectId}`,String(fragmentMode));},[fragmentMode,projectId]);
  useEffect(()=>{localStorage.setItem(`cowrite-selection-${projectId}`,JSON.stringify(selection));},[selection,projectId]);
  useEffect(()=>{bottom.current?.scrollIntoView({block:"nearest"});},[state?.turns.length,busy]);
  async function send(retry?:Turn,direction?:string,confirmation?:RewriteConfirmation,confirmedRevision?:number,fresh=false){
    if(inFlight.current||busy||!state)return false;
    if(!confirmation&&!retry&&selection&&(selection.artifactId!==state.current?.id||state.current?.content.slice(selection.start,selection.end)!==selection.text)){setError('之前选中的文字已发生变化，请取消选区或重新选中文字后再发送。');return false;}
    const content=retry?.input||direction||input.trim();if(!content)return false;
    inFlight.current=true;setBusy(true);setError("");setNotice("");
    let saved=false,hasNewDraft=false;
    try{
      let target=state;
      if(!retry&&!state.activeChapter&&!state.current&&!fragmentMode){await invoke('open_cowrite_chapter',{projectId,action:'first',chapterId:'',expectedRevision:state.revision});target=await reload();}
      const failed=selection||confirmation||fresh?undefined:[...target.turns].reverse().find(t=>t.status==='failed'&&t.input===content&&(t.baseId||'')===(target.current?.id||'')&&(t.chapterId||'')===(target.activeChapter?.id||''));
      const id=fresh?crypto.randomUUID():retry?.id||failed?.id||crypto.randomUUID();setSubmitted({id,input:content});
      const reply=await invoke<Reply>("send_cowrite",{projectId,requestId:id,input:content,expectedRevision:confirmedRevision??target.revision,discussionArea:"chapter",requirementScope,rewriteConfirmation:confirmation||null,retryFrom:fresh?retry?.id:null,selection:retry||confirmation?null:selection&&selection.artifactId===target.current?.id?selection:null});
      if(!alive.current)return false;
      saved=true;hasNewDraft=reply.action==="write";
      if(confirmation&&!hasNewDraft)setError(reply.namingRequired?'请先关闭确认页，到“人物取名”确认姓名后再试。补充意见仍暂存。':reply.reply);
      if((!confirmation||hasNewDraft)&&!reply.namingRequired&&(!retry||input.trim()===content))setInput("");
      if(reply.namingRequired&&!confirmation)setNamingOpen(true);
      setSelection(null);setRequirementScope("auto");
      await reload();
      setNotice(reply.rewriteIncomplete?"这次模型没有实际改动，改稿未完成。原稿与意见已保留，不需要你重新描述。":reply.savedAsAlternate?"生成期间原稿或工作目标变化了，新稿作为备用版保存，没有切换你的稿子。":reply.lengthRequirementMet===false?"候选稿已保存，但篇幅要求尚未完成；可以补充、精简或保留当前篇幅。":reply.action==="write"?"新版本已保存，旧稿保留。看过后可以采用，也可以继续改。":"你的原话已保存；提取出的设定仍需你确认。");
    }catch(e){if(alive.current){if(saved){setNeedsReload(true);setError('这次回复已经保存，但页面暂未载入结果。请重新载入，不需要再次生成。');}else{const message=String(e);if(message.startsWith('NAMING_REQUIRED:')){setNamingOpen(true);setNotice(message.replace('NAMING_REQUIRED:',''));}else setError(message);await reload().catch(()=>{setNeedsReload(true);});}}}
    finally{inFlight.current=false;if(alive.current){setBusy(false);setSubmitted(null);}}
    return saved&&(!confirmation||hasNewDraft);
  }
  function openRewrite(goal='rewrite'){if(busy||!state?.current)return;setError('');setRewriteGoal(goal);}
  function discussFeedback(t:Turn){if(input.trim()&&input.trim()!==t.input.trim()){setNotice('输入框里还有另一条未发送的想法，已保留。请先处理它，再接着讨论这条意见。');return;}void send(undefined,t.input+'\n\n请先结合原稿解释这些问题，给出具体改法，暂时不写正文。');}
  async function keepLength(){if(inFlight.current||!state?.current)return;inFlight.current=true;setBusy(true);setError('');try{await invoke('accept_cowrite_length',{projectId,artifactId:state.current.id,expectedRevision:state.revision});await reload();setNotice('已选择保留这份稿子的篇幅，没有采用、定稿或修改正文。');}catch(e){setError(String(e));}finally{inFlight.current=false;setBusy(false);}}
  function switchInput(next:State,carry=false){const old=state?.activeChapter?.id||'general';const target=next.activeChapter?.id||'general';if(old===target)return;localStorage.setItem(`cowrite-chapter-input-${projectId}-${old}`,input);if(!carry)setInput(localStorage.getItem(`cowrite-chapter-input-${projectId}-${target}`)||'');}
  async function openChapter(action:string,id=''){if(inFlight.current||!state)return;inFlight.current=true;setBusy(true);setError('');try{let revision=state.revision;if(action==='adopt-next'){await invoke('adopt_cowrite_version',{projectId,artifactId:state.current?.id,expectedRevision:revision});revision=(await reload()).revision;action='next';}await invoke('open_cowrite_chapter',{projectId,action,chapterId:id,expectedRevision:revision});const next=await reload();switchInput(next,action==='first'&&!state.chapters.length);setSelection(null);setFragmentMode(false);setNotice(next.current?`${chapterLabel(next.activeChapter!.number)}已打开，可以继续讨论、修改或续写本章。`:`${chapterLabel(next.activeChapter!.number)}已打开。说说方向，或点“让AI先写这一章”；不会改动上一章。`);composer.current?.focus();}catch(e){setError(String(e));}finally{inFlight.current=false;setBusy(false);}}
  async function selectDraft(id:string){if(inFlight.current)return;inFlight.current=true;setBusy(true);try{await invoke("select_cowrite_draft",{projectId,artifactId:id});const next=await reload();switchInput(next);setFragmentMode(!next.activeChapter);setSelection(null);setNotice(id?"已切换当前稿件；查看不等于采用。":"可以开始一个新的独立片段，之前的稿子仍在列表中。");}catch(e){setError(String(e));}finally{inFlight.current=false;setBusy(false);}}
  async function versionAction(command:string){if(inFlight.current||!state?.current)return;inFlight.current=true;setBusy(true);setError('');try{await invoke(command,{projectId,artifactId:state.current.id,expectedRevision:state.revision});await reload();setSelection(null);setNotice(command==='adopt_cowrite_version'?'已采用为工作稿。已整理且无待核对问题的正文资料会随稿沿用；不会覆盖你原来的设定。':'已撤回这次采用，所有稿件仍保留。');}catch(e){setError(String(e));}finally{inFlight.current=false;setBusy(false);}}
  function suggest(text:string,clearSelection=false){if(input.trim()){setNotice('输入框里还有未发送的想法，已为你保留。请先发送或自行修改，再使用快捷提示。');composer.current?.focus();return;}if(clearSelection)setSelection(null);setInput(text);setNotice('已填入提示，你可以补充自己的方向，再点“发送想法”。');composer.current?.focus();}
  const chapter=state?.activeChapter;
  const visibleTurns=(state?.turns||[]).filter(t=>(t.chapterId||"")===(chapter?.id||""));
  const last=visibleTurns.filter(t=>t.status==="completed"&&(state?.current?t.response.artifactId===state.current.id||!t.response.artifactId&&t.baseId===state.current.id:!t.response.artifactId&&!t.baseId)).at(-1);
  const recent=state?.recent;
  const summaries=state?.sources.filter(s=>s.kind==="setting_draft").slice(0,3)||[];
  const next=last?.response.nextStep|| (chapter&&!state?.current?`说说${chapterLabel(chapter.number)}的方向，或者让我先写这一章。`:state?.current?"说说这稿哪里想改，或点“继续写本章”往下发展。":recent?"接着这次想法聊，或者直接让我试写一个片段。":"说说你想写什么，也可以让我先写一版。");
  const pendingVisible=submitted&&!state?.turns.some(t=>t.id===submitted.id);
  const versions=state?.versions||[];const currentVersion=versions.find(v=>v.id===state?.current?.id);
  const pendingMemory=(state?.memoryChanges||[]).filter(c=>c.status==='pending');
  const currentLabel=state?.current?.status==='final'?'已有定稿（修改会另存）':currentVersion?`第${currentVersion.ordinal}版 · ${currentVersion.adoptedId===currentVersion.id?'已采用工作稿':'候选稿'}`:'草稿 · 尚未定稿';
  const chapterDrafts=chapter?(state?.drafts||[]).filter(d=>chapter.draftIds.includes(d.id)):(state?.drafts||[]).filter(d=>{const v=versions.find(v=>v.id===d.id);return state?.current&&(v?.rootId||d.id)===(currentVersion?.rootId||state.current.id);});
  const writeChapter=()=>void send(undefined,`${input.trim()?input.trim()+"\n\n":""}请根据已有设定${chapter&&chapter.number>1?"和前面章节的正文":""}，直接写${chapter?chapterLabel(chapter.number):"第一章"}的小说正文。还没确定的细节可以先试写，不要求先补大纲，不改变核心设定。`);
  return <main className={`cowrite-page cowrite-reading-layout ${reading?'is-reading':''} ${manualActive?'is-manual-edit':''}`}>
    <header className="cowrite-header"><div><span className="cowrite-badge">写正文 · 讨论与改稿</span><h1>{title}</h1></div><nav><button disabled={busy||!state} onClick={()=>setRouteOpen(true)}>故事路线</button>{onPreparation&&<div className="desk-switch" aria-label="创作空间"><button aria-current="page">写正文</button><button disabled={busy} onClick={onPreparation}>故事准备</button></div>}<button disabled={busy||!state} onClick={()=>setChaptersOpen(true)}>章节目录</button><button disabled={busy||!state} onClick={()=>setNamingOpen(true)}>人物取名</button><button disabled={busy||!state} onClick={()=>setVoiceOpen(true)}>文风与参考</button><button disabled={busy||!state} onClick={()=>setArchiveArea('__book__')}>本书讨论</button>{pendingMemory.length>0&&<button disabled={busy} onClick={()=>{setReading(false);setDeskTab('pending');}}>待确认 · {pendingMemory.length}</button>}<button onClick={()=>setMaterials(v=>!v)}>{materials?"收起故事资料":"故事资料"}</button><button disabled={busy} onClick={onExit}>返回原工作区</button></nav></header>

    <MemoryAlerts items={state?.memoryAlerts||[]} busy={busy} onReview={setMemoryRecoveryId} onHide={(id,hidden)=>{if(inFlight.current||busy)return;inFlight.current=true;setBusy(true);void invoke('set_cowrite_memory_alert_hidden',{projectId,turnId:id,hidden}).then(reload).catch(e=>setError(String(e))).finally(()=>{inFlight.current=false;setBusy(false);});}}/>
    <section className="desk-resume" aria-label="当前创作进度"><div><small>现在写到这里</small><strong>{chapter?chapterLabel(chapter.number):fragmentMode?'独立片段':'准备开篇'} · {state?.current?currentLabel:'还没有正文'}</strong><p>{!state?'正在找回进度……':pendingMemory.length?`有 ${pendingMemory.length} 条本书设定待核对，可以先写，之后再确认。`:'随时说一个方向，让 AI 帮你写；也可以自己动笔。'}</p></div><button className="cowrite-primary" disabled={!state||busy} onClick={()=>{setReading(false);setDeskTab('chat');requestAnimationFrame(()=>composer.current?.focus());}}>继续创作</button></section>
    <div className="cowrite-workspace">
    <div className={`cowrite-layout ${materials?"with-materials":""}`}>
      <section className="cowrite-manuscript" aria-label="当前稿子"><header><div><span>当前稿子</span><h2>{chapter?`${chapterLabel(chapter.number)}${state?.current?.title?" · "+state.current.title:""}`:state?.current?.title||(fragmentMode?"独立试写片段":"从第一章开始")}</h2></div><div className="cowrite-reading-actions"><span className="cowrite-status">{state?.current?currentLabel:"无需先安排卷章"}</span><button aria-pressed={reading} onClick={()=>setReading(v=>!v)}>{reading?"返回讨论":"专注阅读"}</button></div></header>
        <div className="cowrite-reading-meta">{state?.current&&<><button className="cowrite-summary-button" disabled={busy} onClick={()=>setSummaryOpen(true)}>本章讲了什么</button><button disabled={busy} onClick={()=>setAdviceOpen(true)}>看看哪里可以更好</button></>}{state?.current&&<button disabled={busy} onClick={()=>setProseOpen(true)}>本章新增资料</button>}<button disabled={busy||!state} onClick={()=>setLongMemoryOpen(true)}>前文记忆</button><StageReviewEntry key={projectId} projectId={projectId} revisionKey={state} disabled={busy||!state} onDiscuss={text=>{if(input.trim())return false;setSelection(null);setRequirementScope('turn');setInput(text);setNotice('阶段回看摘录已放入输入框，尚未发送。先讨论是否梳理，不会自动改正文或大纲。');return true;}}/>{state&&<LengthStatus state={state} busy={busy} onSettings={()=>setLengthOpen(true)} onAdjust={openRewrite} onKeep={()=>void keepLength()}/>}<button className="cowrite-voice-shortcut" disabled={busy||!state} title={state?.voiceSummary?.title||"未选用专用规则"} onClick={()=>setVoiceOpen(true)}>文风 · {state?.voiceSummary?.title||"未设置"}{state?.voiceSummary?.scope==="chapter"?"（本章）":""}</button></div>
        <div className="cowrite-reading-toolbar">{chapterDrafts.length>0&&<div className="cowrite-draft-picker"><span>{chapter?"本章版本":"片段版本"}</span><select aria-label="切换本章或片段的版本" disabled={busy} value={state?.current?.id||""} onChange={e=>void selectDraft(e.target.value)}>{!state?.current&&<option value="" disabled>请选择本章的一份稿子</option>}{chapterDrafts.map(d=>{const v=versions.find(v=>v.id===d.id);return <option value={d.id} key={d.id}>{d.title}{v?` · 第${v.ordinal}版${v.adoptedId===d.id?'（已采用）':''}`:''}</option>;})}</select></div>}
        {state?.current&&<div className="cowrite-version-actions"><button disabled={busy||(currentVersion?.adoptedId===state.current.id&&(!chapter||chapter.usedId===state.current.id))||currentVersion?.externallyChanged} onClick={()=>void versionAction('adopt_cowrite_version')}>采用这稿</button><button disabled={busy||!currentVersion} onClick={()=>setComparing(true)}>看看改了哪里</button><button disabled={busy} onClick={()=>openRewrite()}>按意见重写</button>{currentVersion?.adoptedId&&<button disabled={busy} onClick={()=>void versionAction('undo_cowrite_adoption')}>撤回上次采用</button>}</div>}</div>{state?.current?<><ManualProse projectId={projectId} current={state.current} busy={busy} reading={reading} onActive={value=>{setManualActive(value);if(value)setSelection(null);}} onOpen={async id=>{await invoke("select_cowrite_draft",{projectId,artifactId:id});const next=await reload();switchInput(next);setSelection(null);}} onSelection={setSelection} onMaterials={()=>onMaterials("drafting")}/></>:<div className="cowrite-empty"><span>不必先写完大纲</span><h2>{chapter?`${chapterLabel(chapter.number)}，从这里写。`:fragmentMode?"先试一个画面。":"从第一章，开始你的故事。"}</h2><p>{chapter?(chapter.number>1?`AI会读取前面各章明确采用的使用稿，承接情节另写${chapterLabel(chapter.number)}，不会把它接到上一章末尾。`:"说说开篇想发生什么；没有具体想法，也可以让AI先写一稿。"):fragmentMode?"自由试写，不计入正文章节。之后仍可回到章节创作。":"你说方向，AI帮你写第一章。之后按“开始下一章”往下写，不必先安排整本书。"}</p><button className="cowrite-primary" disabled={!state||busy} onClick={chapter?writeChapter:fragmentMode?()=>void send(undefined,`${input.trim()?input.trim()+"\n\n":""}根据已有想法，先帮我写一个独立片段。`):()=>void openChapter("first")}>{chapter?"让AI先写这一章":fragmentMode?"让AI试写片段":"开始写第一章"}</button>{summaries.length>0&&<div className="cowrite-remembered"><b>你之前说过的想法还在</b>{summaries.map(s=><p key={s.id}>{s.title}</p>)}</div>}</div>}
        <ChapterNext state={state} busy={busy} onOpen={(action,id)=>void openChapter(action,id)}/>
      </section>
      <section className="cowrite-chat" aria-label="本章创作助手">
        <nav className="desk-tabs" aria-label="本章助手视图">{([['chat','聊这一章'],['overview','本章概览'],['pending',`待确认 · ${pendingMemory.length}`]] as const).map(([id,label])=><button key={id} aria-pressed={deskTab===id} disabled={busy} onClick={()=>setDeskTab(id)}>{label}</button>)}</nav>
        {deskTab==='overview'&&<ChapterOverview key={`${state?.current?.id}:${state?.revision}:${summaryRefresh}:${state?.current?.content}`} projectId={projectId} artifactId={state?.current?.id} content={state?.current?.content} revision={(state?.revision||0)+summaryRefresh} onOpen={()=>setSummaryOpen(true)}/>}
        {deskTab==='pending'&&<div className="desk-panel"><h2>等你确认的想法</h2><p className="desk-muted">这里汇集本书待确认设定。聊天已保存不等于设定已确认；也不必清空这些提醒才能继续写。</p>{pendingMemory.map(c=><article key={c.id}><small>{c.targetId?'涉及已有设定 · 先核对影响':'新想法 · 尚未入档'}</small><h3>{c.title}</h3><p>{c.content}</p><button disabled={busy} onClick={()=>setReviewId(c.id)}>查看、修改并确认</button></article>)}{!pendingMemory.length&&<p>目前没有提取出的待确认设定。正文里出现的人物和物品，可以在下面单独核对。</p>}<button disabled={!state?.current||busy} onClick={()=>setProseOpen(true)}>核对本章新增人物与资料</button></div>}
        <div className={deskTab==='chat'?'desk-chat-body':'desk-hidden'}><header><button className="cowrite-history-open" disabled={busy||!state} onClick={()=>setArchiveArea(chapter?.id||'')}>找回讨论</button><h2>{chapter?`${chapterLabel(chapter.number)} · 和AI一起写`:"和AI一起写"}</h2><p>{chapter?"这里的讨论和修改属于本章。另起一章请打开“章节目录”。":"直接说想法，不用先填表或补全大纲。"}</p><details className="cowrite-progress"><summary>上次进展与建议</summary><section className="cowrite-resume"><div><span>{state?.current?"接着这份稿子":"接着上次的想法"}</span><p>{last?last.response.reply:state?.current?`正在查看《${state.current.title}》。旧讨论仍保留在右侧，修改会基于眼前这稿。`:recent?`${recent.title}：${recent.content.slice(0,180)}${recent.content.length>180?"……":""}`:state?"这个故事可以从任何一个想法开始。":"正在找回你的稿子与讨论……"}</p></div><div><span>接下来可以</span><p>{next}</p></div></section></details></header><div className="cowrite-messages" aria-live="polite">
        {!visibleTurns.length&&<article className="cowrite-ai"><b>从这里继续</b><p>我会参考已有设定和相关讨论。你可以接着上次的想法，也可以直接换个方向。</p></article>}
        {visibleTurns.map(t=><div key={t.id}><article className="cowrite-user"><b>你</b><p>{t.input}</p></article>{t.status==="completed"?<article className="cowrite-ai"><b>AI共创搭档</b><p>{t.response.reply}</p><MemoryTurnStatus alertStatus={state?.memoryAlerts?.find(a=>a.id===t.id)?.status} turn={t} changes={state?.memoryChanges||[]} busy={busy} onReview={setReviewId} onRecover={()=>setMemoryRecoveryId(t.id)}/><RewriteOutcome check={t.response.changeCheck}/>{t.response.modelCommentary&&<details><summary>AI对本次写作的说明（自述，不是验收结论）</summary><p>{t.response.modelCommentary}</p></details>}{t.response.rewritePlan&&<section><b>建议怎么改</b><p>{t.response.rewritePlan.summary}</p><ul>{t.response.rewritePlan.steps.map((s,i)=><li key={i}>{s}</li>)}</ul>{t.baseId===state?.current?.id&&<><button disabled={busy} onClick={()=>discussFeedback(t)}>先讨论这条意见</button><button disabled={busy} onClick={()=>openRewrite()}>查看改法并确认重写</button></>}</section>}{t.response.lengthWarning&&<p className="cowrite-length-result" role="status">{t.response.lengthWarning}</p>}{!!t.response.revisionFeedback?.length&&<details><summary>这次明确带入的修改意见</summary>{t.response.revisionFeedback.map(f=><p key={f.id}>{f.input}</p>)}</details>}{t.response.lengthCheck?.target&&<small>生成时：{t.response.lengthCheck.count} 字；当次目标 {t.response.lengthCheck.target.min}～{t.response.lengthCheck.target.max} 字。实际篇幅由程序统计。</small>}{t.response.artifactId&&<button disabled={busy} onClick={()=>void selectDraft(t.response.artifactId!)}>查看这次写的稿子</button>}{!!t.response.chapterSources?.length&&<details><summary>本轮承接的前文章节</summary>{t.response.chapterSources.map(c=><p key={c.artifactId}>{chapterLabel(c.number)} · {c.title}（发送时采用的使用稿）</p>)}</details>}{t.response.assumptions&&t.response.assumptions.length>0&&<details><summary>这稿里暂时试写的补充</summary>{t.response.assumptions.map((a,i)=><p key={i}>{a}</p>)}</details>}<SourceSnapshot reply={t.response} legacySources={state?.sources||[]}/>{t.response.requirementScope&&<small>本轮文字要求：{scopeLabel[t.response.requirementScope]||'仅这次'}；记要可在“本书讨论”修正。</small>}</article>:<article className="cowrite-retry">{t.status==='failed'&&t.error.includes('模型尝试整稿替换')?<><p>你这条意见已保存，但上次没有写入改稿。软件当时要求确认整章重写，不是要你自己改一遍。</p>{t.baseId===state?.current?.id?<><button disabled={busy} onClick={()=>discussFeedback(t)}>先讨论这条意见</button><button disabled={busy} onClick={()=>openRewrite()}>查看意见并确认重写</button></>:<p>这条意见针对另一份原稿，请切回对应版本继续处理。</p>}</>:<><p>{t.status==="failed"?t.error:working&&submitted?.id===t.id?"正在写……":"这次生成尚未完成，可以重试接续。"}</p><button disabled={busy} onClick={()=>void send(t)}>按原要求重试</button><button disabled={busy} onClick={()=>void send(t,undefined,undefined,undefined,true)}>按最新要求重试</button><small>原要求重试只在依据未变时进行；最新要求重试会用当前资料另发请求，仍保留原修改范围。</small></>}</article>}{(t.status==='failed'||t.response.action==='clarify')&&<button className="cowrite-raw-link" disabled={busy} onClick={()=>setReceivedId(t.id)}>查看收到的回复</button>}</div>)}
        {pendingVisible&&<article className="cowrite-user"><b>你</b><p>{submitted.input}</p></article>}{working&&<article className="cowrite-ai cowrite-working"><span/>正在参考已有内容，整理这次回复……</article>}<div ref={bottom}/></div>
        {selection&&<div className="cowrite-selection"><b>{selection.artifactId===state?.current?.id?'只改选中文字':'之前保存的选区，请重新核对'} · {selection.text.length}字</b><p>{selection.text.slice(0,65)}{selection.text.length>65?'……':''}</p><button disabled={busy} onClick={()=>setSelection(null)}>取消选区</button></div>}
        <form className="cowrite-composer" onSubmit={e=>{e.preventDefault();void send();}}><div className="cowrite-prompts"><button type="button" disabled={busy} onClick={()=>suggest("接着上次的想法先聊聊，暂时不写正文。")}>接着聊</button><button type="button" disabled={busy} onClick={()=>state?.current?openRewrite():chapter||!fragmentMode?writeChapter():void send(undefined,`${input.trim()?input.trim()+"\n\n":""}根据已有想法，先帮我写一个独立片段。`)}>{state?.current?"重写这稿":chapter||!fragmentMode?"让AI写这一章":"试写片段"}</button>{state?.current&&<button type="button" disabled={busy} onClick={()=>suggest("根据当前稿子和已有设定接着往下写。",true)}>{chapter?"继续写本章":"继续写片段"}</button>}</div><textarea ref={composer} aria-label="说说你的想法" rows={4} disabled={busy} value={input} onChange={e=>setInput(e.target.value)} placeholder={chapter?`说说${chapterLabel(chapter.number)}想写什么，或这稿哪里需要修改……`:"说说开篇的方向，也可以让我先写一稿……"}/><details className="cowrite-scope-control"><summary>文字要求范围：{requirementScope==='auto'?'自动判断':scopeLabel[requirementScope]}</summary><p>默认仅这次；明确说“本章”“全书”才沿用。可手动更正，不必每轮选择。</p><select aria-label="本轮文字要求范围" disabled={busy} value={requirementScope} onChange={e=>setRequirementScope(e.target.value)}><option value="auto">自动判断</option><option value="turn">仅这次</option>{chapter&&<option value="chapter">本章</option>}<option value="book">本书以后创作</option></select></details><div className="cowrite-send-row"><small>{state?.provider?`${state.provider.label} · ${state.provider.model}`:"请先配置模型"}<br/>发送后会把相关小说材料交给所配置的模型，产生API用量。</small><button className="cowrite-primary" disabled={busy||!state||!input.trim()}>{working?"正在生成…":needsReload?"请重新载入":"发送想法"}</button></div>{error&&<p className="cowrite-error" role="alert">{error}</p>}{(needsReload||!state&&!!error)&&<button type="button" disabled={working} onClick={()=>{setBusy(true);void reload().then(()=>{setError("");setNotice("已重新载入保存的结果，可以继续创作。");}).catch(e=>setError(String(e))).finally(()=>setBusy(false));}}>重新载入已保存结果</button>}{notice&&<p className="cowrite-notice" role="status">{notice}</p>}</form></div>
      </section>
      {materials&&<aside className="cowrite-materials"><h2>故事资料</h2><p>随时查看，不需要逐项填完。</p><nav>{[["recent","最近讨论"],["pending",`待确认 ${pendingMemory.length}`],["memory","正式设定"],["outline","故事安排"],["character","人物"],["voice","文风与参考"],["all","全部资料"]].map(([id,label])=><button className={sourceFilter===id?"selected":""} onClick={()=>setSourceFilter(id)} key={id}>{label}</button>)}</nav><div className="cowrite-source-list">{sourceFilter==='pending'?<>{pendingMemory.map(c=><article className="cowrite-pending-card" key={c.id}><small>{c.targetId?'可能涉及旧设定变化':'待核对的新想法'}</small><b>{c.title}</b><p>{c.content}</p><button disabled={busy} onClick={()=>setReviewId(c.id)}>核对并确认</button></article>)}{!pendingMemory.length&&<p>没有待确认的新设定，随时可以继续写。</p>}<details><summary>已处理记录</summary>{(state?.memoryChanges||[]).filter(c=>c.status!=='pending').map(c=><p key={c.id}>{c.title} · {c.status==='confirmed'?'已确认':'未入档'}</p>)}</details></>:<SourceCatalogue key={sourceFilter} sources={state?.sources||[]} filter={sourceFilter}/>}</div><footer>{[["setting","查看设定"],["character","查看人物"],["outline","查看大纲"],["timeline","查看时间线"]].map(([id,label])=><button key={id} disabled={busy} onClick={()=>onMaterials(id)}>{label}</button>)}</footer></aside>}
    </div>
    </div>
    {routeOpen&&state&&<StoryRoute projectId={projectId} state={state} busy={busy} onClose={()=>setRouteOpen(false)} onOpen={id=>{setRouteOpen(false);void openChapter('select',id);}} onPlan={()=>{setRouteOpen(false);if(onPreparation)onPreparation();else onMaterials('outline');}}/>}
    {chaptersOpen&&<Modal title="章节目录" onClose={()=>setChaptersOpen(false)}><div className="cowrite-chapter-drawer"><ChapterShelf state={state} busy={busy} onOpen={(action,id)=>{setChaptersOpen(false);void openChapter(action,id);}} onFragment={()=>{setChaptersOpen(false);void selectDraft("");}} onDraft={id=>{setChaptersOpen(false);void selectDraft(id);}}/></div></Modal>}
    {proseOpen&&state?.current&&<ProseRecords projectId={projectId} artifactId={state.current.id} onClose={()=>setProseOpen(false)} onSaved={reload} onDiscuss={text=>{if(input.trim())return false;setSelection(null);setInput(text);setNotice("待核对资料已放入输入框，尚未发送，不会自动改稿或改设定。");return true;}}/>}
    {summaryOpen&&state?.current&&<ChapterSummary key={state.current.id} projectId={projectId} artifactId={state.current.id} versionLabel={currentLabel} onClose={()=>{setSummaryOpen(false);setSummaryRefresh(v=>v+1);}} onDiscuss={text=>{if(input.trim())return false;setDeskTab('chat');setSelection(null);setInput(text);setNotice("总结中的问题已放入输入框，你可以补充自己的想法后发送。不会自动改稿。");return true;}}/>}
    {longMemoryOpen&&<LongMemory projectId={projectId} input={input} onClose={()=>setLongMemoryOpen(false)}/>}
    {adviceOpen&&state?.current&&<WritingAdvice key={`${projectId}:${state.current.id}`} projectId={projectId} artifactId={state.current.id} versionLabel={currentLabel} onClose={()=>setAdviceOpen(false)} onDiscuss={text=>{if(input.trim())return false;setSelection(null);setInput(text);setNotice("这条可选建议已放入输入框，尚未发送。可以补充你的看法，不会自动改稿。");return true;}}/>}
    {receivedId&&<ReceivedReply projectId={projectId} requestId={receivedId} onSaved={reload} onClose={()=>setReceivedId('')}/>}
    {memoryRecoveryId&&<MemoryRecovery projectId={projectId} requestId={memoryRecoveryId} onClose={()=>setMemoryRecoveryId('')} onSaved={reload} onReview={id=>{setMemoryRecoveryId('');setReviewId(id);}}/>}
    {voiceOpen&&state&&<VoiceStudio projectId={projectId} chapterId={chapter?.id||""} onClose={()=>setVoiceOpen(false)} onReload={reload}/>}
    {lengthOpen&&state&&<LengthSettings key={state.revision} state={state} projectId={projectId} onClose={()=>setLengthOpen(false)} onSaved={reload}/>}
    {rewriteGoal&&<RewriteReview projectId={projectId} goal={rewriteGoal} initialInput={input} externalError={error} onClose={()=>setRewriteGoal(null)} onConfirm={(text,confirmation,revision)=>send(undefined,text,confirmation,revision)}/>}
    {namingOpen&&<CharacterNaming projectId={projectId} onClose={()=>setNamingOpen(false)} onSaved={reload}/>}
    {archiveArea!==null&&state&&<DiscussionArchive projectId={projectId} state={state} initialArea={archiveArea} onClose={()=>setArchiveArea(null)} onReload={reload}/>}
    {comparing&&state?.current&&<VersionCompare current={state.current} versions={versions} onClose={()=>setComparing(false)}/>}
    {reviewId&&<MemoryReview projectId={projectId} changeId={reviewId} onClose={()=>setReviewId('')} onResolved={async()=>{await reload();setNotice('处理结果已保存，正文稿件保持不变。');}}/>}
  </main>;
}
