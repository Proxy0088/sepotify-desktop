import { useEffect, useRef, useState } from 'react';
export const call=(cmd,args={})=>window.__TAURI__.core.invoke(cmd,args);
function artworkUrl(url) {
 if(!url)return '/fallback-cover.svg';
 if(url.includes('mzstatic.com'))return url.replace(/\d+x\d+bb(?=\.)/, '1000x1000bb');
 if(url.includes('googleusercontent.com')||url.includes('ggpht.com'))
   return url.replace(/=w\d+-h\d+/, '=w1000-h1000');
 return url;
}
export const adapt=t=>({...t,cover:artworkUrl(t.coverUrl),duration:t.duration||180});
export function useDesktopPlayer(){
 const [loading,setLoading]=useState(true);
 const [tracks,setTracks]=useState([]),[prefs,setPrefs]=useState(null),[now,setNow]=useState(null),[playing,setPlaying]=useState(false),[position,setPosition]=useState(0),[volume,setVolume]=useState(75),[remote,setRemote]=useState([]),[lyrics,setLyrics]=useState(null),[error,setError]=useState('');
 const audio=useRef(null),generation=useRef(0),queue=useRef([]),current=useRef(null);
 useEffect(()=>{
  let live=true;
  const merge=xs=>setTracks(old=>[...new Map([...old,...xs.map(adapt)].map(t=>[t.id,t])).values()]);
  const tasks=[call('load_preferences').then(p=>{if(live){setPrefs(p);merge(p.recentPlayedTracksJson||[]);}}).catch(e=>{if(live)setError(String(e));})];
  for(const cmd of ['scan_local_library','get_youtube_recommended'])tasks.push(call(cmd).then(xs=>{if(live)merge(xs)}).catch(()=>{}));
  Promise.allSettled(tasks).then(()=>{if(live)setLoading(false);});
  return()=>{live=false;audio.current?.pause();};
 },[]);
 useEffect(()=>{if(!audio.current)return;audio.current.volume=volume/100;},[volume]);
 const play=async(t,list)=>{
  if(!t?.id)return;
  const token=++generation.current;
  audio.current?.pause();audio.current=null;setError('');setPlaying(false);setPosition(0);setNow(t);current.current=t;setLyrics(null);
  if(list?.length)queue.current=list;
  call('get_lyrics',{artist:t.artist,title:t.title,duration:t.duration}).then(l=>{if(token===generation.current)setLyrics(l)}).catch(()=>{});
  const start=async(forceRefresh)=>{
   const resolved=await call('resolve_and_proxy_track',{track:t,forceRefresh});
   if(token!==generation.current)return;
   if(!resolved.proxiedUrl)throw new Error('Audio stream URL missing');
   const a=new Audio(resolved.proxiedUrl);audio.current=a;a.volume=volume/100;
   const active=()=>token===generation.current&&audio.current===a;
   a.ontimeupdate=()=>{if(active())setPosition(a.currentTime);};
   a.onplay=()=>{if(active())setPlaying(true);};a.onpause=()=>{if(active())setPlaying(false);};
   a.onended=()=>{if(active()){setPlaying(false);window.dispatchEvent(new Event('sepotify-ended'));}};
   await a.play();
   if(active())call('record_play',{track:t}).catch(()=>{});
  };
  try{
   try{await start(false);}catch(e){
    if(token!==generation.current)return;
    if(e?.name==='NotAllowedError')throw e;
    audio.current?.pause();audio.current=null;
    await start(true);
   }
  }catch(e){if(token===generation.current){setPlaying(false);setError(String(e));}}
 };
 const toggle=()=>{const a=audio.current;if(!a||a.ended){if(current.current)play(current.current);return;}if(a.paused)a.play().catch(e=>setError(String(e)));else a.pause();};
 const seek=n=>{if(audio.current&&Number.isFinite(audio.current.duration)){audio.current.currentTime=Math.min(n,audio.current.duration);setPosition(n);}};
 const search=async (q,national=false)=>{try{return (await call('search_tracks',{query:q,isNationalNet:national})).map(adapt)}catch{return []}};
 return {tracks,loading,prefs,setPrefs,now,playing,position,volume,setVolume,play,toggle,seek,search,lyrics,error,setError,queue,call};
}
