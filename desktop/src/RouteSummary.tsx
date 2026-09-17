import {invoke} from '@tauri-apps/api/core';
import {useEffect,useState} from 'react';
import ChapterSummary from './ChapterSummary';
type Preview={summary:null|{legacy:boolean;staleText:boolean;staleBasis:boolean;result:{overview:string}}};
export default function RouteSummary({projectId,artifactId,label}:{projectId:string;artifactId:string;label:string}){
 const [data,setData]=useState<Preview|null>(null),[error,setError]=useState(''),[open,setOpen]=useState(false),[refresh,setRefresh]=useState(0);
 useEffect(()=>{let active=true;void invoke<Preview>('load_chapter_summary',{projectId,artifactId}).then(p=>{if(active){setData(p);setError('');}}).catch(e=>{if(active)setError(String(e));});return()=>{active=false;};},[projectId,artifactId,refresh]);
 const saved=data?.summary,stale=saved&&(saved.legacy||saved.staleText||saved.staleBasis);
 return <section className="route-summary"><small>{label} · AI 摘要，不是正式设定</small>
 {error?<p role="alert">摘要暂未载入：{error}</p>:!data?<p role="status">正在读取已有摘要……</p>:saved?<><p>{saved.result.overview}</p>{stale&&<p className="desk-warning">旧摘要：正文或依据已有变化，不能当作最新剧情。</p>}</>:<p>这份稿子还没有摘要，不会自动生成。</p>}
 <button onClick={()=>setOpen(true)}>{saved?'查看依据 / 更新摘要':'查看或生成本章摘要'}</button>
 {open&&<ChapterSummary projectId={projectId} artifactId={artifactId} versionLabel={label} returnLabel="回到故事路线" onClose={()=>{setOpen(false);setRefresh(n=>n+1);}}/>}
 </section>;
}
