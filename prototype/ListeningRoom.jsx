import React, { useEffect, useRef, useState } from 'react';
import LoadingReveal from './LoadingReveal';
import { Play, Pause, ChevronLeft, ChevronRight, ArrowUpRight, Heart, Music2, Disc3, Headphones, X } from 'lucide-react';

// Original placeholder lines for demonstrating lyric timing, not song lyrics.
const demoLines=['The evening settles into gold','A little quiet in the room','We leave the busy world outside','And let the record find its groove','There is a light along the water','There is a rhythm in the rain','Stay for another little moment','And let the music start again'];
const demoFa=['شب آرام از راه می‌رسد','سکوتی کوچک در این اتاق','دنیا را پشت در می‌گذاریم','و با موسیقی همراه می‌شویم','نوری روی آب می‌رقصد','باران ریتم تازه‌ای دارد','کمی دیگر اینجا بمان','بگذار موسیقی دوباره آغاز شود'];
export const artists=[{name:'Betty Felicio',genre:'Indie pop',key:'betty'},{name:'Bad Bunny',genre:'Latin / Reggaeton',key:'bunny'}];
const paletteCache = new Map();

function readPalette(src) {
  return new Promise((resolve, reject) => {
    const image = new Image();
    image.crossOrigin = 'anonymous';
    image.onload = () => {
      try {
        const canvas = document.createElement('canvas');
        canvas.width = canvas.height = 32;
        const ctx = canvas.getContext('2d', { willReadFrequently: true });
        ctx.drawImage(image, 0, 0, 32, 32);
        const data = ctx.getImageData(0, 0, 32, 32).data;
        let r = 0, g = 0, b = 0, weight = 0;
        for (let i = 0; i < data.length; i += 4) {
          if (data[i + 3] < 128) continue;
          const max = Math.max(data[i], data[i+1], data[i+2]);
          const min = Math.min(data[i], data[i+1], data[i+2]);
          const w = 1 + (max - min) / 60;
          r += data[i] * w; g += data[i+1] * w; b += data[i+2] * w; weight += w;
        }
        if (!weight) throw new Error('Empty artwork');
        resolve([r, g, b].map(v => Math.round(v / weight)).join(' '));
      } catch (error) { reject(error); }
    };
    image.onerror = reject;
    image.src = src;
  });
}

function artworkPalette(src) {
  if (!paletteCache.has(src)) {
    const task = readPalette(src).catch(async () => {
      if (!src.startsWith('https://') || !window.__TAURI__) throw new Error('Artwork unavailable');
      const data = await window.__TAURI__.core.invoke('artwork_data', { url: src });
      return readPalette(data);
    }).catch(() => {
      paletteCache.delete(src);
      return '90 96 110';
    });
    if (paletteCache.size >= 100) paletteCache.delete(paletteCache.keys().next().value);
    paletteCache.set(src, task);
  }
  return paletteCache.get(src);
}

export function useArtworkPalette(src) {
  const [rgb, setRgb] = useState('90 96 110');
  useEffect(() => {
    let active = true;
    if (src) artworkPalette(src).then(color => { if (active) setRgb(color); });
    return () => { active = false; };
  }, [src]);
  return rgb;
}
function Art({src,className=''}){return <div className={`cover ${className}`}><img src={src} alt=""/></div>;}
export function ArtistsDirectory({portrait,banner,onArtist,fa}){return <section className="artists-directory"><h1>{fa?'هنرمندان':'Artists'}</h1><div className="artist-directory-grid">{artists.map(a=><button key={a.key} className="directory-artist" onClick={()=>onArtist(a.name)}><Art src={a.key==='betty'?portrait:banner}/><div><h2>{a.name}</h2><p>{a.genre}</p></div><ArrowUpRight size={19}/></button>)}</div></section>;}
export function ArtistDetail({name,tracks,portrait,banner,onPlay,onBack,fa}){const image=name==='Bad Bunny'?banner:portrait;return <div className="artist-detail-v2"><section className="artist-detail-banner"><img src={image} alt={`${name} — illustrative portrait`}/><button className="detail-back glass" onClick={onBack}><ChevronLeft size={16}/>{fa?'هنرمندان':'Artists'}</button><h1>{name}</h1><button className="detail-play glass" onClick={()=>onPlay(tracks[0])}><Play size={18} fill="currentColor"/>{fa?'پخش نمونه':'Play'}</button></section><section className="artist-detail-sheet"><div><h2><Music2 size={18}/>{fa?'آهنگ‌ها':'Top tracks'}</h2>{tracks.map((t,i)=><button className="detail-track" key={t.title} onClick={()=>onPlay(t)}><span>{String(i+1).padStart(2,'0')}</span><Art src={t.cover}/><div><b>{t.title}</b><small>{t.artist}</small></div><Play size={14}/></button>)}</div><aside><h3>{fa?'آلبوم‌ها':'Albums'}</h3>{tracks.slice(0,3).map(t=><button className="detail-release" onClick={()=>onPlay(t)} key={t.title}><Art src={t.cover}/><div><b>{t.album}</b><small>{t.artist}</small></div></button>)}</aside></section></div>;}
export default function ListeningRoom({tracks,lyrics,now,playing,position,onPlay,onToggle,onSeek,focus,onFocus,fa,onArtist,searchTerm='',resultsLoading=false}){
 const resultsScroll=useRef(null);
 const [moreBelow,setMoreBelow]=useState(false);
 useEffect(()=>{
   const el=resultsScroll.current;
   if(!el)return;
   const update=()=>setMoreBelow(el.scrollHeight-el.clientHeight-el.scrollTop>2);
   el.scrollTop=0;
   update();
   const observer=new ResizeObserver(update);
   observer.observe(el);
   if(el.firstElementChild)observer.observe(el.firstElementChild);
   el.addEventListener('scroll',update,{passive:true});
   return()=>{observer.disconnect();el.removeEventListener('scroll',update);};
 },[searchTerm,tracks,resultsLoading,focus]);
 const [showLyrics,setShowLyrics]=useState(false);
 const [tipOpen,setTipOpen] = useState(false);
 const hoverTimer = useRef(null);
 const closeTip = () => {
   clearTimeout(hoverTimer.current);
   setTipOpen(false);
 };
 useEffect(() => {
   const dismiss = event => {
     if (event.key === 'Escape') closeTip();
   };
   document.addEventListener('keydown', dismiss);
   return () => {
     clearTimeout(hoverTimer.current);
     document.removeEventListener('keydown', dismiss);
   };
 }, []);
 const focusLabel = fa ? 'حالت پخش متمرکز' : 'Focus on the music';
 const inspectorScroll = useRef(null);
 const returnButton = useRef(null);
 const openButton = useRef(null);
 const changeView = lyrics => {
   setShowLyrics(lyrics);
   requestAnimationFrame(() => {
     if (inspectorScroll.current) inspectorScroll.current.scrollTop = 0;
     (lyrics ? returnButton : openButton).current?.focus({preventScroll:true});
   });
 };
 const synced=!!(lyrics?.isSynced&&lyrics.lines?.length);
 const lines=lyrics?.lines?.length?lyrics.lines.map(l=>l.text):(lyrics?.plainLyrics||'').split('\n').filter(Boolean);
 const index=synced?lyrics.lines.findLastIndex(l=>l.timeSec<=position):-1;
 const lyricList=useRef(null);
 const [selectedLine,setSelectedLine]=useState(-1);
 useEffect(()=>{setShowLyrics(false);setSelectedLine(-1);},[now.id,now.title]);
 useEffect(()=>{
   if(!showLyrics||index<0)return;
   setSelectedLine(index);
   const list=lyricList.current, line=list?.querySelector(`[data-line="${index}"]`);
   if(!list||!line)return;
   const top=line.getBoundingClientRect().top-list.getBoundingClientRect().top+list.scrollTop;
   if(top<list.scrollTop||top+line.offsetHeight>list.scrollTop+list.clientHeight)
     list.scrollTo({top:Math.max(0,top-list.clientHeight/3),behavior:'smooth'});
 },[index,showLyrics]);
 const selectLine=i=>{
   setSelectedLine(i);
   if(synced&&onSeek)onSeek(lyrics.lines[i].timeSec);
 };
 const moveLine=(event,i)=>{
   if(!['ArrowDown','ArrowUp','Home','End'].includes(event.key))return;
   event.preventDefault();
   const next=event.key==='Home'?0:event.key==='End'?lines.length-1:Math.max(0,Math.min(lines.length-1,i+(event.key==='ArrowDown'?1:-1)));
   lyricList.current?.querySelector(`[data-line="${next}"]`)?.focus();
   selectLine(next);
 };
 const genre=now.mood || '—';
 return <div className={`listening-room ${focus?'is-focused':''}`}>
  {!focus&&<section className={`explore-results ${searchTerm?'has-search-results':''}`}><div className="section-title"><h2>{searchTerm?(fa?'نتایج جست‌وجو':'Search results'):(fa?'برای تو':'For you')}</h2><span>{tracks.length} {fa?'آهنگ':'tracks'}</span></div>{searchTerm&&<p className="results-query">{searchTerm}</p>}<div className={`results-scroll-frame ${searchTerm&&moreBelow?'has-more-below':''}`}><div ref={resultsScroll} className="explore-results-scroll" tabIndex={searchTerm?0:undefined} aria-label={searchTerm?(fa?'فهرست نتایج':'Search results list'):undefined}><LoadingReveal loading={resultsLoading} count={5}>{!resultsLoading&&!tracks.length&&<p role="status">{fa?'آهنگی پیدا نشد':'No songs found'}</p>}{(searchTerm?tracks:tracks.slice(0,6)).map(t=><button className={`explore-track ${now.id===t.id?'selected':''}`} key={t.id||t.title} onClick={()=>onPlay(t)}><Art src={t.cover}/><span><b>{t.title}</b><small>{t.artist}</small></span><Play size={15}/></button>)}</LoadingReveal></div><div className="results-fade" aria-hidden="true"/></div></section>}
  <section className="record-stage">
   {focus&&<button className="leave-focus glass" onClick={()=>onFocus(false)}><ChevronLeft size={16}/>{fa?'برگشت به اکسپلور':'Back to Explore'}</button>}
   <div className="record-assembly"><div className="tonearm-base" aria-hidden="true">
     <div className={`tonearm ${playing?'tracking':''}`} style={{'--tracking-angle':`${-12 - 25 * Math.min(1,position/now.duration)}deg`}}>
       <i className="tonearm-weight"/><i className="tonearm-shaft"/><i className="tonearm-cartridge"/>
     </div>
   </div><button className={`music-record ${playing?'is-spinning':''}`} onClick={()=>{closeTip();onFocus(!focus);}}
     onPointerEnter={event=>{
       if (!focus && event.pointerType !== 'touch') hoverTimer.current = setTimeout(()=>setTipOpen(true),350);
     }}
     onPointerLeave={closeTip}
     onFocus={event=>{if (!focus && event.currentTarget.matches(':focus-visible')) setTipOpen(true);}}
     onBlur={closeTip}
     aria-describedby={tipOpen && !focus ? 'record-focus-tip' : undefined}
     aria-label={focus?'Exit immersive player':'Enter immersive player'}><div className="record-label"><Art src={now.cover}/><span className="record-hole"/></div></button>
     {tipOpen && !focus && <span role="tooltip" id="record-focus-tip" className="record-focus-tip">{focusLabel}</span>}
   </div>
   {focus&&<div className="focus-lyrics"><div className="focus-song"><h1>{now.title}</h1><button onClick={()=>onArtist(now.artist)}>{now.artist}</button><button className="focus-play-toggle" onClick={onToggle} aria-label={playing?'Pause focused preview':'Play focused preview'}>{playing?<Pause size={18}/>:<Play size={18}/>}</button></div><div className="current-lyric" dir="auto" key={`${now.title}-${index}`} aria-live="off"><span>{index>0?lines[index-1]:' '}</span><p>{lines[index]||now.title}</p><span>{lines[index+1]||' '}</span></div><small>{fa?'متن و زمان‌بندی نمونه':'Lyrics'}</small></div>}
  </section>
  {!focus && <aside className="track-inspector glass">
    <div className="inspector-art-background" aria-hidden="true" style={{backgroundImage:`url(${JSON.stringify(now.cover)})`}} />
    {showLyrics ? <>
      <button ref={returnButton} className="inspector-back" onClick={() => changeView(false)}>
        <ChevronLeft size={18}/>{fa?'اطلاعات آهنگ':'Track details'}
      </button>
      <h2 className="lyrics-heading">{fa?'متن آهنگ':'Lyrics'}</h2>
      <div className="lyrics-track-name">{now.title} · {now.artist}</div>
      <div ref={lyricList} className="inspector-lyrics" tabIndex={0} dir="auto">
        {!lines.length&&<p role="status">{fa?'متن آهنگ در دسترس نیست':'Lyrics unavailable'}</p>}
        {lines.map((line,i) => <button key={i} data-line={i} dir="auto"
          className={selectedLine===i?'active':''}
          aria-current={index===i?'true':undefined}
          onClick={()=>selectLine(i)} onKeyDown={e=>moveLine(e,i)}>{line}</button>)}
      </div>
    </> : <>
      <div className="inspector-details" ref={inspectorScroll}>
        <button className="cover-focus" aria-label={focusLabel} onClick={()=>onFocus(true)}>
          <Art src={now.cover} className="inspector-cover"/>
        </button>
        <div className="inspector-title">
          <h1>{now.title}</h1>
          <button onClick={()=>onArtist(now.artist)}>{now.artist}<ArrowUpRight size={16}/></button>
        </div>
        <dl>
          <div><dt>{fa?'آلبوم':'Album'}</dt><dd>{now.album}</dd></div>
          <div><dt>{fa?'سبک':'Genre'}</dt><dd>{genre}</dd></div>
          <div><dt>{fa?'مدت':'Duration'}</dt><dd>{Math.floor(now.duration/60)}:{String(now.duration%60).padStart(2,'0')}</dd></div>
        </dl>
      </div>
      <div className="inspector-actions">
        <button className="inspector-play" onClick={onToggle}>{playing?<Pause size={16}/>:<Play size={16}/>} {playing?(fa?'توقف':'Pause'):(fa?'پخش':'Play')}</button>
        <button ref={openButton} className="lyrics-disclosure" onClick={()=>changeView(true)}><Music2 size={16}/>{fa?'متن آهنگ':'Lyrics'}<ChevronRight size={16}/></button>
      </div>
    </>}
  </aside>}
 </div>;
}
