import {useCallback,useEffect,useRef,useState} from 'react';
import type {SetStateAction} from 'react';
import {editorQueue,type EditorArtifact} from './editorQueue';

export function useSafeEditor(projectId:string,module:string){
 const queue=editorQueue(`${projectId}-${module}`);
 const [current,render]=useState<EditorArtifact|null>(null);const value=useRef<EditorArtifact|null>(null);
 const base=useRef<EditorArtifact|null>(null);const key=useRef('');const [,refresh]=useState(0);const [error,setError]=useState('');
 const setCurrent=useCallback((action:SetStateAction<EditorArtifact|null>)=>{
   const edit=typeof action==='function';let next=edit?action(value.current):action;
   if(edit&&next&&value.current&&JSON.stringify(next)!==JSON.stringify(value.current)){
     try{queue.edit(key.current,next,base.current);setError('');}catch{setError('本机恢复草稿保存失败，请不要离开；先复制当前文字。');}
   }else if(!edit){const pending=next?.id?queue.list().find(e=>e.draft.id===next!.id):undefined;if(pending){next=pending.draft;base.current=pending.base;key.current=pending.key;}else{base.current=next?.id?next:null;key.current=next?.id||crypto.randomUUID();}}
   value.current=next;render(next);
 },[queue]);
 useEffect(()=>queue.subscribe(saved=>{refresh(n=>n+1);if(saved&&saved.key===key.current){base.current=saved.artifact;const next=saved.pending?{...value.current!,id:saved.artifact.id,updatedAt:saved.artifact.updatedAt}:saved.artifact;value.current=next;render(next);}}),[queue]);
 useEffect(()=>()=>{void queue.flush();},[queue]);
 async function save(){
   if(!value.current)return null;
   if(!queue.recover(key.current)&&(!base.current||JSON.stringify(value.current)!==JSON.stringify(base.current)))queue.edit(key.current,value.current,base.current);
   await queue.retry();const pending=queue.recover(key.current);if(pending)throw new Error(pending.error||'修改仍保留在恢复草稿中，尚未写入项目');
   return value.current;
 }
 function recover(id:string){const e=queue.recover(id);if(e){key.current=e.key;base.current=e.base;value.current=e.draft;render(e.draft);}}
 return {current,setCurrent,save,recover,retryAll:()=>queue.retry(),saveCopy:(id:string)=>queue.asCopy(id),pending:queue.list(),error:error||queue.problem};
}
