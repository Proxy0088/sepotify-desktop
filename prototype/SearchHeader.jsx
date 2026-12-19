import React, { useEffect, useRef, useState } from 'react';
import { Search, X, Sun, Moon, PanelLeftOpen, UserRound, Music2, ArrowUpRight, Globe2 } from 'lucide-react';
import LoadingReveal from './LoadingReveal';
import GlassCard from './src/components/liquid-glass/glass-card';

export default function SearchHeader({query,setQuery,inputRef,tracks,artists,onArtist,onTrack,sidebarHidden,onShowSidebar,fa,light,onLight,onLogin,pageLabel,searching,onSearch,national,onNational}){
 const [open,setOpen]=useState(false),[active,setActive]=useState(0);const container=useRef(null);
 const q=query.trim().toLowerCase();
 const results=q?[...artists.filter(a=>a.name.toLowerCase().includes(q)).map(a=>({...a,type:'artist'})),...tracks.filter(t=>(t.title+' '+t.artist).toLowerCase().includes(q)).slice(0,6).map(t=>({...t,type:'track'}))]:[];
 useEffect(()=>{setActive(0);},[query]);
 useEffect(()=>{
   const list=container.current?.querySelector('.search-suggestions');
   const option=list?.querySelector(`#suggestion-${active}`);
   if(!list||!option)return;
   const item=option.getBoundingClientRect(), box=list.getBoundingClientRect();
   if(item.bottom>box.bottom)list.scrollTop+=item.bottom-box.bottom;
   else if(item.top<box.top)list.scrollTop-=box.top-item.top;
 },[active,open]);
 useEffect(()=>{const outside=e=>{if(!container.current?.contains(e.target))setOpen(false);};document.addEventListener('pointerdown',outside);return()=>document.removeEventListener('pointerdown',outside);},[]);
 const select=result=>{if(result.type==='artist')onArtist(result.name);else onTrack(result);setOpen(false);setQuery('');inputRef.current?.blur();};
 return <header className="topbar search-header-v2">
  {sidebarHidden&&<button className="show-sidebar glass" aria-label="Show sidebar" onClick={onShowSidebar}><PanelLeftOpen size={19}/></button>}
  <div className="search-anchor" ref={container}>
   <div className={`search-input-v2 ${open&&q?'is-open':''}`}><Search size={18}/><input ref={inputRef} value={query} onChange={e=>{setQuery(e.target.value);setOpen(true);}} onFocus={()=>setOpen(true)} placeholder={fa?'آهنگ، هنرمند یا آلبوم…':'Search songs, artists, albums…'} aria-label="Search sample songs" role="combobox" aria-expanded={open&&!!q} aria-controls="search-suggestions" aria-activedescendant={open&&q&&results.length?`suggestion-${active}`:undefined} onKeyDown={e=>{if(e.key==='Escape'){setOpen(false);inputRef.current?.blur();}if(e.key==='ArrowDown'){e.preventDefault();setOpen(true);setActive(i=>(i+1)%Math.max(1,results.length));}if(e.key==='ArrowUp'){e.preventDefault();setActive(i=>(i-1+results.length)%Math.max(1,results.length));}if(e.key==='Enter'&&!e.nativeEvent.isComposing&&q){e.preventDefault();if(onSearch){onSearch(query);setOpen(false);inputRef.current?.blur();}else if(results[active])select(results[active]);}}}/>{q&&<button aria-label="Clear search" onClick={()=>{setQuery('');inputRef.current?.focus();}}><X size={15}/></button>}<button type="button" className={`national-toggle ${national?'active':''}`} aria-pressed={national} aria-label={fa?'جست‌وجوی نت ملی':'National Net search'} title={fa?'نت ملی · Ctrl K برای جست‌وجو':'National Net · Ctrl K to search'} onClick={()=>{onNational(!national);setOpen(true);inputRef.current?.focus();}}><Globe2 size={16}/><span>{fa?'نت ملی':'National Net'}</span></button></div>
   {open&&q&&<GlassCard tint={0.85} blur={10} className="search-suggestions glass" id="search-suggestions" role="listbox" aria-label="Search suggestions"><LoadingReveal loading={searching} count={3}>{results.length?results.map((r,i)=><button id={`suggestion-${i}`} role="option" aria-selected={active===i} className={active===i?'highlighted':''} key={r.type+(r.title||r.name)} onPointerMove={()=>setActive(i)} onClick={()=>select(r)}>{r.type==='artist'?<div className="suggestion-art artist"><img src={r.cover} alt=""/></div>:<div className="suggestion-art"><img src={r.cover} alt=""/></div>}<span><b>{r.name||r.title}</b><small>{r.type==='artist'?(fa?'هنرمند':'Artist'):r.artist}</small></span>{r.type==='artist'?<UserRound size={15}/>:<Music2 size={15}/>}<ArrowUpRight size={14}/></button>):<div className="no-suggestions">{fa?'نتیجه‌ای در مجموعه نیست':'No matches found'}</div>}</LoadingReveal></GlassCard>}
  </div>
  <span className="current-page-label">{pageLabel}</span><div className="header-utility"><button aria-label="Toggle light appearance" onClick={onLight}>{light?<Moon size={17}/>:<Sun size={17}/>}</button><button className="profile-dot" onClick={onLogin} aria-label="Open sign in">R</button></div>
 </header>;
}
