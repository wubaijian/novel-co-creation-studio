import type {Source} from './cowriteTypes';
import type {PreparationArea} from './App';
export function sourceArea(source:Source):PreparationArea|'other'{
 let metadata:{nodeType?:string;section?:string}={};try{metadata=JSON.parse(source.section);}catch{/* Plain section names are normal. */}
 const section=metadata?.section||source.section;
 if(source.kind==='outline')return metadata?.nodeType==='book'?'book':'arrangements';
 if(source.kind==='character'||source.kind==='character_profile'||section.startsWith('character_profile__')||section==='character')return 'character';
 if(source.kind==='continuity'||section==='continuity')return 'continuity';
 if(section==='world'||section==='rules')return 'world';
 if(section==='premise'||section==='ending')return section;
 if(section==='book'||section==='direction')return 'book';
 if(section==='plot')return 'arrangements';
 if(section==='theme')return 'premise';
 return 'other';
}
export function formalCards(sources:Source[]){
 const seen=new Set<string>();
 return sources.filter(s=>{
  if(s.authority!=='confirmed'||['pending_memory','proposal','author_note'].includes(s.kind))return false;
  const scope=s.section.startsWith('character_profile__')?s.section:sourceArea(s);
  const key=JSON.stringify([scope,s.title.trim(),s.content.replace(/\r\n/g,'\n').trim()]);
  if(seen.has(key))return false;seen.add(key);return true;
 });
}
