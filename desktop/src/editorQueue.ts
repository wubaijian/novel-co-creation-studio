import {invoke} from '@tauri-apps/api/core';
export type EditorArtifact={id:string;projectId:string;kind:string;title:string;content:string;status:string;metadataJson:string;updatedAt:string};
type Entry={key:string;operationId:string;draft:EditorArtifact;base:EditorArtifact|null;error?:string};
type Saved={key:string;artifact:EditorArtifact;pending:boolean};
type Listener=(saved?:Saved)=>void;
const queues=new Map<string,EditorQueue>();
export function editorQueue(scope:string){let q=queues.get(scope);if(!q){q=new EditorQueue(scope);queues.set(scope,q);}return q;}

// Local write-ahead journal survives navigation and app exit. Acknowledgements
// only remove the exact operation saved; later typing is rebased, never erased.
export class EditorQueue {
 private entries:Entry[]=[];private running:Promise<void>|null=null;private timer:ReturnType<typeof setTimeout>|null=null;
 private listeners=new Set<Listener>();readonly storageKey:string;problem='';
 constructor(scope:string){this.storageKey=`novel-editor-outbox-v1-${scope}`;try{const raw=JSON.parse(localStorage.getItem(this.storageKey)||'[]');if(!Array.isArray(raw)||raw.some(e=>!e?.key||!e.operationId||!e.draft))throw Error('invalid');this.entries=raw;}catch{this.problem='恢复草稿暂时无法读取，旧恢复数据未覆盖。请先复制正在编辑的文字。';}}
 subscribe(listener:Listener){this.listeners.add(listener);return()=>{this.listeners.delete(listener);};}
 private notify(saved?:Saved){this.listeners.forEach(fn=>fn(saved));}
 private persist(){if(this.problem)throw Error(this.problem);localStorage.setItem(this.storageKey,JSON.stringify(this.entries));}
 list(){return this.entries.map(e=>({...e}));}
 edit(key:string,draft:EditorArtifact,base:EditorArtifact|null){
   const old=this.entries.find(e=>e.key===key);const next={key,operationId:crypto.randomUUID(),draft:{...draft},base:old?.base??base};
   const before=this.entries;this.entries=[...this.entries.filter(e=>e.key!==key),next];
   try{this.persist();}catch(e){this.entries=before;throw e;}
   this.notify();if(this.timer)clearTimeout(this.timer);this.timer=setTimeout(()=>{void this.flush();},700);
 }
 async flush():Promise<void>{
   if(this.timer){clearTimeout(this.timer);this.timer=null;}
   if(this.running){await this.running;return;}
   this.running=this.drain();await this.running;this.running=null;this.notify();
 }
 private async drain(){
   while(this.entries.length){
     const entry=this.entries[0];
     try{
       const saved=await invoke<EditorArtifact>('save_editor_draft',{operationId:entry.operationId,artifact:entry.draft,base:entry.base});
       const latest=this.entries.find(e=>e.key===entry.key);
       if(latest?.operationId===entry.operationId)this.entries=this.entries.filter(e=>e!==latest);
       else if(latest){latest.base=saved;latest.draft={...latest.draft,id:saved.id,updatedAt:saved.updatedAt};}
       this.persist();this.notify({key:entry.key,artifact:saved,pending:!!latest&&latest.operationId!==entry.operationId});
     }catch(e){const latest=this.entries.find(e=>e.key===entry.key);if(latest)latest.error=String(e);try{this.persist();}catch{/* Keep memory copy and show error. */}this.notify();return;}
   }
 }
 retry(){this.entries.forEach(e=>delete e.error);return this.flush();}
 recover(key:string){return this.entries.find(e=>e.key===key);}
 async asCopy(key:string){
   if(this.running)await this.running;
   const e=this.entries.find(e=>e.key===key);if(!e)return;
   let metadata:Record<string,unknown>;try{metadata=JSON.parse(e.draft.metadataJson);}catch{metadata={};}
   if(e.draft.kind==='chapter'&&e.base?.id)metadata.parentVersionId=e.base.id;
   e.draft={...e.draft,id:'',updatedAt:'',title:`${e.draft.title} · 恢复稿`,status:e.draft.kind==='chapter'?'revision':'provisional',metadataJson:JSON.stringify(metadata)};
   e.base=null;e.operationId=crypto.randomUUID();delete e.error;this.persist();this.notify();await this.flush();
 }
}
