type StoragePort=Pick<Storage,'getItem'|'setItem'|'removeItem'>;
export type RewriteJournal={baseContent:string;extra:string;selected:string[]};
export function journalKey(project:string,base:string,goal:string){return `cowrite-rewrite-notes:${JSON.stringify([project,base,goal])}`;}
export function readJournal(storage:StoragePort,key:string,baseContent:string,allowed:string[]):RewriteJournal|null{
 const raw=storage.getItem(key);if(!raw)return null;
 try{const v=JSON.parse(raw);if(v.baseContent!==baseContent||typeof v.extra!=='string'||!Array.isArray(v.selected)||!v.selected.every((id:unknown)=>typeof id==='string'))return null;return {baseContent,extra:v.extra,selected:v.selected.filter((id:string)=>allowed.includes(id))};}catch{return null;}
}
export function saveJournal(storage:StoragePort,key:string,value:RewriteJournal){storage.setItem(key,JSON.stringify(value));}
export function clearJournal(storage:StoragePort,key:string){storage.removeItem(key);}
