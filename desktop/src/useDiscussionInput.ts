import {useState} from 'react';
import type {SetStateAction} from 'react';

// Scope belongs to the selected person/section/node, never to its display name.
export function useDiscussionInput<T>(scope:string,initial:T):[T,(action:SetStateAction<T>)=>void]{
  const [cache,setCache]=useState<Record<string,T>>({});
  function read(){
    if(Object.hasOwn(cache,scope))return cache[scope];
    try{return JSON.parse(localStorage.getItem(`novel-discussion-input-v1-${scope}`)||'null')??initial;}catch{return initial;}
  }
  const value=read();
  function set(action:SetStateAction<T>){
    const next=typeof action==='function'?(action as (previous:T)=>T)(value):action;
    // Do not silently let navigation discard text if disk storage is unavailable.
    try{localStorage.setItem(`novel-discussion-input-v1-${scope}`,JSON.stringify(next));}
    catch{window.alert('本机暂存失败，请先复制这次输入，不要退出软件。');}
    setCache(previous=>({...previous,[scope]:next}));
  }
  return [value,set];
}
