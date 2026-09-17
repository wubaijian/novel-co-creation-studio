import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef, useState } from "react";

type Artifact = { id: string; projectId: string; kind: string; title: string; content: string; status: string; metadataJson: string; updatedAt: string };
type Source = { id: string; title: string; content: string; status: string; category?: string };
type Finding = { type: string; title: string; sourceId: string; evidence: string; evidenceVerified: boolean; reason: string; suggestion: string };
type Review = { id: string; kind: string; createdAt: string; result: { summary: string; findings: Finding[]; authorDecision?: string; proposal?: string; provider: string; model: string; checkedMaterial?: unknown } };
type Branch = { id: string; sourceId: string; title: string; artifact: Artifact; createdAt: string };
type State = { finalChapterCount: number; chaptersSinceReview: number; nextReviewIn: number; reviewDue: boolean; reviews: Review[]; branches: Branch[] };
const labels: Record<string,string> = { hard_conflict: "与正式设定矛盾", new_direction: "合理的新方向", plan_change: "与原计划不同", uncertain: "需要作者判断" };
function meta(a: Artifact) { try { return JSON.parse(a.metadataJson); } catch { return {}; } }

export default function CreativeMaintenance({ projectId, revisionKey = "" }: { projectId: string; revisionKey?: string }) {
  const [state,setState] = useState<State | null>(null);
  const [artifacts,setArtifacts] = useState<Artifact[]>([]);
  const [settings,setSettings] = useState<Source[]>([]);
  const [tab,setTab] = useState("review");
  const [busy,setBusy] = useState(false);
  const [notice,setNotice] = useState("");
  const [volume,setVolume] = useState("");
  const [source,setSource] = useState("");
  const [proposal,setProposal] = useState("");
  const [branchSource,setBranchSource] = useState("");
  const [branchTitle,setBranchTitle] = useState("");
  const [branchContent,setBranchContent] = useState("");
  const [decisions,setDecisions] = useState<Record<string,string>>({});
  const [auto,setAuto] = useState(() => localStorage.getItem(`review-auto-${projectId}`) === "on");
  const attempted = useRef("");
  const inFlight = useRef(false);
  const reload = useCallback(async () => {
    const [value,rows,studio] = await Promise.all([
      invoke<State>("load_maintenance",{projectId}),
      invoke<Artifact[]>("list_artifacts",{projectId,kind:null}),
      invoke<{memoryItems:Source[]}>("load_studio",{projectId}),
    ]);
    setState(value);setArtifacts(rows.filter(a=>a.status!=="trashed"));setSettings(studio.memoryItems.filter(a=>a.status==="confirmed"));
  },[projectId]);
  useEffect(()=>{const timer=window.setTimeout(()=>void reload().catch(e=>setNotice(String(e))),revisionKey ? 1800 : 0);return()=>window.clearTimeout(timer);},[reload,revisionKey]);
  const run = useCallback(async (kind:string) => {
    if(inFlight.current)return;
    inFlight.current=true;setBusy(true);setNotice("正在阅读已确认设定、相关大纲和定稿正文……");
    try {
      await invoke("run_creative_review",{projectId,kind,scopeId:kind==="volume"?volume:kind==="impact"?source:"",proposal:kind==="impact"?proposal:""});
      await reload();setNotice("检查已完成。请查看依据，再决定如何处理。");
    } catch(e) {setNotice(String(e));} finally {inFlight.current=false;setBusy(false);}
  },[projectId,volume,source,proposal,reload]);
  useEffect(()=>{
    if(!auto||!state?.reviewDue||busy)return;
    const key=`${projectId}-${state.finalChapterCount}-${state.reviews.length}`;
    if(attempted.current===key)return;
    attempted.current=key;void run("checkpoint");
  },[auto,state,busy,projectId,run]);
  async function act(action:()=>Promise<unknown>,message:string) {
    if(inFlight.current)return;inFlight.current=true;setBusy(true);
    try {await action();await reload();setNotice(message);}catch(e){setNotice(String(e));}finally{inFlight.current=false;setBusy(false);}
  }
  const volumes=artifacts.filter(a=>a.kind==="outline"&&meta(a).nodeType==="volume");
  const branchable=artifacts.filter(a=>["outline","chapter","continuity"].includes(a.kind));
  const selectedSource=settings.find(s=>s.id===source)||artifacts.find(a=>a.id===source);
  return <section className="creative-maintenance">
    <header><div><h2>创作检查与备用方案</h2><p>写出新方向是正常的。AI列出依据，由你决定故事往哪里走。</p></div><label><input type="checkbox" checked={auto} onChange={e=>{setAuto(e.target.checked);localStorage.setItem(`review-auto-${projectId}`,e.target.checked?"on":"off");}}/>每5章自动检查</label></header>
    <nav>{[["review","偏离检查"],["impact","修改影响"],["branch","备用方案"]].map(([id,label])=><button key={id} className={tab===id?"active":""} onClick={()=>setTab(id)}>{label}</button>)}</nav>
    {tab!=="branch"&&<p className="muted">使用 DeepSeek 官方接口检查时，会参考你已保存的历史处理意见，减少重复提醒；切换到其他接口后，这些意见仅在本机展示。处理意见不会自动改写正式设定。</p>}
    {notice&&<p role="status" className="maintenance-notice">{notice}</p>}
    {tab==="review"&&<div>
      <p>{state?`已定稿 ${state.finalChapterCount} 章，尚未检查 ${state.chaptersSinceReview} 章。${state.reviewDue?"已达到五章检查条件。":`再完成 ${state.nextReviewIn} 章进行下一次检查。`}`:"正在读取进度……"}</p>
      <p className="muted">同一大纲章节的多个定稿版本只计一章。每次检查5章；卷末由你点“本卷写完了”。点击检查会把相关小说材料发送给已配置的模型并产生相应API用量；开启自动检查后，每满足5章条件就会自动发送。</p>
      <div className="maintenance-actions"><button disabled={busy||!state?.reviewDue} onClick={()=>void run("checkpoint")}>检查接下来的5章</button><select aria-label="选择结束的卷" value={volume} onChange={e=>setVolume(e.target.value)}><option value="">选择已写完的卷</option>{volumes.map(v=><option key={v.id} value={v.id}>{v.title}</option>)}</select><button disabled={busy||!volume} onClick={()=>void run("volume")}>本卷写完了，检查整卷</button></div>
    </div>}
    {tab==="impact"&&<div className="maintenance-form"><p>准备修改设定或大纲时，先看看会影响哪些人物、章节与伏笔。</p><select aria-label="想修改的内容" value={source} onChange={e=>setSource(e.target.value)}><option value="">选择原设定或原大纲（也可直接描述）</option><optgroup label="正式设定">{settings.map(s=><option key={s.id} value={s.id}>{s.title}</option>)}</optgroup><optgroup label="大纲与正文">{artifacts.map(a=><option key={a.id} value={a.id}>{a.title}</option>)}</optgroup></select>{selectedSource&&<details><summary>查看原内容</summary><pre>{selectedSource.content}</pre></details>}<textarea aria-label="拟议修改" rows={4} placeholder="我想把什么改成什么？还没想好的地方可以留空。" value={proposal} onChange={e=>setProposal(e.target.value)}/><button disabled={busy||!proposal.trim()} onClick={()=>void run("impact")}>检查这项修改会影响什么</button></div>}
    {tab!=="branch"&&<div className="maintenance-reviews">{state?.reviews.filter(r=>tab==="impact"?r.kind==="impact":r.kind!=="impact").map(r=><article key={r.id}><header><b>{r.kind==="volume"?"卷末检查":r.kind==="impact"?"修改影响检查":"五章偏离检查"}</b><small>{new Date(r.createdAt).toLocaleString("zh-CN")} · {r.result.provider}</small></header><p>{r.result.summary}</p>{r.result.proposal&&<p>拟议修改：{r.result.proposal}</p>}{r.result.findings.map((f,index)=><section key={index} className="maintenance-finding"><b>{labels[f.type]||"需要判断"}：{f.title}</b><p>{f.reason}</p><blockquote>{f.evidence}</blockquote>{!f.evidenceVerified&&<small>引用未能与原文核对，请谨慎判断。</small>}<p>AI建议：{f.suggestion}</p></section>)}{r.result.findings.length===0&&<p>本次材料中未发现需要提醒的问题。</p>}<details><summary>查看本次实际检查的材料</summary><pre>{JSON.stringify(r.result.checkedMaterial,null,2)}</pre></details>{r.result.authorDecision&&<p>你的决定：{r.result.authorDecision}</p>}<textarea aria-label="作者处理意见" rows={2} placeholder="可以写：保留新方向，之后调整大纲；也可以完全自定义。" value={decisions[r.id]??r.result.authorDecision??""} onChange={e=>setDecisions({...decisions,[r.id]:e.target.value})}/><div className="maintenance-actions"><button onClick={()=>setDecisions({...decisions,[r.id]:"保留新方向，后续据此调整大纲。"})}>保留新方向</button><button onClick={()=>setDecisions({...decisions,[r.id]:"保留原设定，后续调整正文。"})}>保留原设定</button><button disabled={busy||!(decisions[r.id]??"").trim()} onClick={()=>void act(()=>invoke("resolve_creative_review",{projectId,reviewId:r.id,decision:decisions[r.id]}),"处理意见已记录。需要改动的内容可在原模块继续讨论和编辑。")}>记录我的决定</button></div></article>)}{state&&!state.reviews.some(r=>tab==="impact"?r.kind==="impact":r.kind!=="impact")&&<p className="muted">还没有这类检查记录。</p>}</div>}
    {tab==="branch"&&<div className="maintenance-form"><p>为某个大纲节点、章节或伏笔保留另一种写法。备用方案单独保存，采用后成为新修订稿。</p><select aria-label="备用方案原稿" value={branchSource} onChange={e=>{setBranchSource(e.target.value);setBranchContent(artifacts.find(a=>a.id===e.target.value)?.content||"");}}><option value="">选择要尝试另一种写法的内容</option>{branchable.map(a=><option key={a.id} value={a.id}>{a.title}</option>)}</select><input aria-label="方案名称" placeholder="方案名称，例如：先揭露真相" value={branchTitle} onChange={e=>setBranchTitle(e.target.value)}/><textarea aria-label="备用方案内容" rows={7} value={branchContent} onChange={e=>setBranchContent(e.target.value)} placeholder="在原稿基础上修改，或者写下全新的版本"/><button disabled={busy||!branchSource||!branchTitle.trim()||!branchContent.trim()} onClick={()=>void act(()=>invoke("save_creative_branch",{projectId,sourceId:branchSource,title:branchTitle,content:branchContent}),"备用方案已保存。")}>保留这个备用方案</button>{state?.branches.map(b=><article key={b.id}><b>{b.title}</b><small> · {b.artifact.title}</small><details><summary>对照原稿与备用方案</summary><div className="branch-comparison"><div><h3>当前原稿</h3><pre>{artifacts.find(a=>a.id===b.sourceId)?.content||"原稿已移入历史"}</pre></div><div><h3>备用方案</h3><pre>{b.artifact.content}</pre></div></div></details><div className="maintenance-actions"><button onClick={()=>{setBranchSource(b.sourceId);setBranchTitle(`${b.title} · 再修改`);setBranchContent(b.artifact.content);}}>继续修改这个方案</button><button disabled={busy} onClick={()=>void act(()=>invoke("adopt_creative_branch",{projectId,branchId:b.id}),"已另存为修订稿，可到大纲或正文模块继续使用。原稿仍保留。")}>采用为新修订稿</button></div></article>)}</div>}
  </section>;
}
