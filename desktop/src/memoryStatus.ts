import type {MemoryChange,Turn} from './cowriteTypes';

// Use saved records, not the model's claim that it has already remembered.
export function memoryStatus(turn:Turn,changes:MemoryChange[]){
 const ids=Array.isArray(turn.response.memoryChangeIds)?turn.response.memoryChangeIds:[];
 const records=changes.filter(c=>c.turnId===turn.id||ids.includes(c.id));
 const skipped=turn.response.memorySkipped;
 const missing=!!turn.response.memoryWarning&&(Array.isArray(skipped)&&skipped.length>0
  ?skipped.some(s=>!records.some(c=>c.title===s.title))
  :records.length===0);
 return {records,missing};
}
