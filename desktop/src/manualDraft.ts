import { invoke } from '@tauri-apps/api/core';
import type { EditorArtifact } from './editorQueue';

export type ManualEntry = {operationId:string;base:EditorArtifact;content:string;phase:'editing'|'submitted'|'saved';saved?:EditorArtifact};
function artifact(value:unknown):value is EditorArtifact {
  return !!value && typeof value==='object' && ['id','projectId','kind','title','content','status','metadataJson','updatedAt'].every(k=>typeof (value as Record<string,unknown>)[k]==='string');
}

// An explicit-save journal: typing never writes a project version or calls a model.
export class ManualDraft {
  readonly key:string;
  readonly projectId:string;
  entry:ManualEntry|null=null;
  problem='';
  private running:Promise<EditorArtifact>|null=null;
  constructor(projectId:string){
    this.projectId=projectId;
    this.key=`novel-manual-draft-v1-${projectId}`;
    try {
      const raw=localStorage.getItem(this.key);
      if(raw){
        const e=JSON.parse(raw);
        if(!e||!artifact(e.base)||e.base.projectId!==projectId||e.base.kind!=='chapter'||!e.base.id||typeof e.content!=='string'||typeof e.operationId!=='string'||!['editing','submitted','saved'].includes(e.phase)||(e.phase==='saved'&&(!artifact(e.saved)||e.saved.projectId!==projectId)))throw Error('invalid');
        this.entry=e;
      }
    }catch {this.problem='未保存修改的恢复记录暂时无法读取，已保留原记录。请不要清理软件数据。';}
  }
  persist(){if(this.problem)throw Error(this.problem);localStorage.setItem(this.key,JSON.stringify(this.entry));}
  start(base:unknown){
    if(this.entry)throw Error('请先处理已有的手动修改。');
    if(!artifact(base)||base.projectId!==this.projectId||base.kind!=='chapter')throw Error('原稿快照不完整，请重新载入后再编辑。');
    this.entry={operationId:crypto.randomUUID(),base:{...base},content:base.content,phase:'editing'};
    this.persist();
  }
  edit(content:string){
    if(!this.entry||this.entry.phase!=='editing')throw Error('请先重试确认上次保存结果，再继续修改。');
    this.entry={...this.entry,content};
    this.persist(); // Keep the in-memory text even when storage is full.
  }
  clear(){if(this.problem)throw Error(this.problem);localStorage.removeItem(this.key);this.entry=null;}
  save():Promise<EditorArtifact>{
    if(this.running)return this.running;
    this.running=this.commit().finally(()=>{this.running=null;});return this.running;
  }
  private async commit(){
    if(!this.entry)throw Error('没有待保存的正文。');
    if(this.entry.phase==='saved')return this.entry.saved!;
    if(!this.entry.content.trim())throw Error('正文还是空的，请写入内容后再保存。');
    if(this.entry.phase==='editing'&&this.entry.content===this.entry.base.content)return this.entry.base;
    this.entry={...this.entry,phase:'submitted'};
    // Persist before sending; an uncertain response is retried with the exact same receipt.
    this.persist();
    const e=this.entry;
    const saved=await invoke<EditorArtifact>('save_editor_draft',{operationId:e.operationId,artifact:{...e.base,content:e.content},base:e.base});
    this.entry={...e,phase:'saved',saved};
    this.persist();
    return saved;
  }
}
