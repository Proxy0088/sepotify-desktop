import Login from './LoginPage';
import React, { useEffect, useRef, useState } from 'react';
import { useDesktopPlayer, call } from './bridge';
import { Home, Compass, Library, UserRound, Plus, Heart, Search, Play, Pause, SkipBack, SkipForward, Volume2, VolumeX, Shuffle, Repeat2, ListMusic, ChevronUp, ChevronDown, ChevronLeft, ArrowUpRight, ArrowRight, MoreHorizontal, Settings2, Music2, Disc3, Check, Mail, X, Sun, Moon, Globe2, LogIn, Minus, Maximize2 } from 'lucide-react';
import portrait from './assets/yellow-portrait.png';
import artistBanner from './assets/artist-banner.png';
import './style.css';
import './review-v2.css';
import './review-v3.css';
import RefractiveGlass from './RefractiveGlass';
import MusicPixelTrail from './MusicPixelTrail';
import ListeningRoom, {ArtistsDirectory, ArtistDetail, useArtworkPalette, artists} from './ListeningRoom';
import SearchHeader from './SearchHeader';
import SlidingNavigation from './SlidingNavigation';
import PlayerGlass from './PlayerGlass';
import LoadingReveal from './LoadingReveal';
import GlassCard from './src/components/liquid-glass/glass-card';
import {GlassDialog, GlassDialogContent, GlassDialogTitle} from './src/components/liquid-glass/glass-dialog';
import {PanelLeftClose} from 'lucide-react';

const covers = [
 'https://images.unsplash.com/photo-1470225620780-dba8ba36b745?w=320&h=320&fit=crop',
 'https://images.unsplash.com/photo-1519608487953-e999c86e7455?w=320&h=320&fit=crop',
 'https://images.unsplash.com/photo-1518837695005-2083093ee35b?w=320&h=320&fit=crop',
 'https://images.unsplash.com/photo-1464822759023-fed622ff2c3b?w=320&h=320&fit=crop',
 'https://images.unsplash.com/photo-1475924156734-496f6cac6ec1?w=320&h=320&fit=crop',
 portrait,
];
const songs = [
 { title:'Beautiful Up Here!', artist:'Betty Felicio', album:'Windswept', duration:192, cover:covers[1] },
 { title:'Four loves left', artist:'Betty Felicio', album:'Angsty Bird', duration:168, cover:portrait },
 { title:'Your turn', artist:'Betty Felicio', album:'Angsty Bird', duration:242, cover:portrait },
 { title:'Every Thursday', artist:'Betty Felicio', album:'Keeping Quiet', duration:218, cover:covers[2] },
 { title:'Heartwarm', artist:'Betty Felicio', album:'Ambiguity', duration:201, cover:covers[0] },
 { title:'Dear Nobody', artist:'Betty Felicio', album:'All My Inches', duration:194, cover:covers[3] },
 { title:'Polaroids with tea', artist:'Betty Felicio', album:'Angsty Bird', duration:183, cover:portrait },
];
const artistSongs = [
 {title:'MIA (feat. Drake)', artist:'Bad Bunny, Drake', album:'X 100PRE', duration:210, cover:covers[2]},
 {title:'Soltera · Remix', artist:'Lunay, Daddy Yankee, Bad Bunny', album:'Épico', duration:266, cover:covers[0]},
 {title:'Callaíta', artist:'Bad Bunny, Tainy', album:'Callaíta', duration:251, cover:covers[4]},
 {title:'No Me Conoce · Remix', artist:'Jhay Cortez, J Balvin, Bad Bunny', album:'Famouz', duration:309, cover:covers[1]},
 {title:'I Like It', artist:'Cardi B, Bad Bunny, J Balvin', album:'Invasion of Privacy', duration:253, cover:covers[3]},
];
const playlists = [ ['Liked Songs','0',portrait], ['Immaculate Vibes','32',covers[5]], ['Funkyyy','16',covers[0]], ['Songs for driving','85',covers[2]], ['Sad vibes :(','32',covers[1]], ['not loud enough','25',covers[4]], ['Guilty pleasures','11',covers[3]] ];
const time = n => `${Math.floor(n/60)}:${String(Math.floor(n%60)).padStart(2,'0')}`;

function IconButton({icon:Icon,label,active=false,className='',...props}) {
 return <button type="button" className={`icon-button ${active?'is-active':''} ${className}`} title={label} aria-label={label} {...props}><Icon size={18}/></button>;
}
function Cover({src,className='',alt=''}) { return <div className={`cover ${className}`}><img src={src} alt={alt} loading="lazy" onError={e=>{e.currentTarget.style.visibility='hidden';}}/></div>; }

export default function App(){
 const player=useDesktopPlayer();
 const {tracks:songs,playing,position,volume,setVolume,prefs,setPrefs}=player;
 const [appearance,setAppearance] = useState(null);
 const [systemLight,setSystemLight] = useState(() => window.matchMedia('(prefers-color-scheme: light)').matches);
 useEffect(() => {
   const scheme = window.matchMedia('(prefers-color-scheme: light)');
   const update = () => setSystemLight(scheme.matches);
   scheme.addEventListener('change', update);
   update();
   return () => scheme.removeEventListener('change', update);
 }, []);
 const light = appearance ?? (prefs?.isDarkTheme===undefined?systemLight:!prefs.isDarkTheme);
 const toggleAppearance = () => {setAppearance(!light);if(prefs)persist({...prefs,isDarkTheme:light});};

 const [page,setPage]=useState('home'),[login,setLogin]=useState(false),[fa,setFa]=useState(false);

 const now=player.now||songs[0]||{title:'',artist:'',album:'',duration:180,cover:portrait};
 const [following,setFollowing]=useState(()=>{try{return JSON.parse(localStorage.getItem('sepotify-following')||'[]')}catch{return []}});
 const [liked,setLiked]=useState(false),[shuffle,setShuffle]=useState(false),[repeat,setRepeat]=useState(false);
 const [query,setQuery]=useState(''),[playlist,setPlaylist]=useState(''),[queue,setQueue]=useState(false),[settings,setSettings]=useState(false),[toast,setToast]=useState(''),[customLists,setCustomLists]=useState([]),[creating,setCreating]=useState(false),[newName,setNewName]=useState('');
 const [queueTrack,setQueueTrack]=useState(null);
 const [menuPos,setMenuPos]=useState({x:0,y:0});
 const [sidebarHidden,setSidebarHidden]=useState(false),[focus,setFocus]=useState(false),[selectedArtist,setSelectedArtist]=useState('');
 const [topOrder,setTopOrder]=useState([]);
 const topSongs=songs.filter(t=>t.artist===now.artist).slice(0,6);
 const shuffledTopSongs=topOrder.length
   ? [...topSongs].sort((a,b)=>(topOrder.indexOf(a.id)+1 || 999)-(topOrder.indexOf(b.id)+1 || 999))
   : topSongs;
 const shuffleTopSongs=()=>{
   const ids=topSongs.map(t=>t.id);
   for(let i=ids.length-1;i>0;i--){const j=Math.floor(Math.random()*(i+1));[ids[i],ids[j]]=[ids[j],ids[i]];}
   setTopOrder(ids);
 };
 const artistSongs=songs.filter(t=>t.artist===selectedArtist);
 const artistProfiles=[...new Map(songs.map(t=>[t.artist,{name:t.artist,cover:t.cover,genre:t.mood||''}])).values()];
 const playlists=Object.entries(prefs?.playlistsTracksMapJson||{}).map(([name,ts])=>[name,ts.length,ts[0]?.coverUrl||portrait]);
 const play=t=>{if(t)player.play(t,songs.some(s=>s.id===t.id)?songs:[t,...songs]);};
 const setPlaying=()=>{if(!playing)player.toggle();};
 const seek=updater=>{const n=typeof updater==='function'?updater(position):updater;player.seek(n);};
 const setPosition=seek;
 const persist=async next=>{setPrefs(next);try{await call('save_preferences',{prefs:next});}catch(e){setToast(String(e));}};
 const toggleLike=()=>{if(!now.id)return;const ids=prefs?.likedTrackIds||[];const has=ids.includes(now.id);setLiked(!has);if(prefs)persist({...prefs,likedTrackIds:has?ids.filter(id=>id!==now.id):[...ids,now.id]});};
 useEffect(()=>{if(prefs)setFa(prefs.appLanguage==='fa');},[prefs?.appLanguage]);
 const artworkRgb=useArtworkPalette(now.cover);
 useEffect(()=>setLiked(!!prefs?.likedTrackIds?.includes(now.id)),[prefs,now.id]);
 const contentRef=useRef(null),searchRef=useRef(null);
 const openArtist=name=>{setSelectedArtist(name);setPage('artist');setFocus(false);setPlaylist('');setQuery('');};
 const setPlayerFocus=value=>{setFocus(value);if(value){setQuery('');setQueue(false);setSidebarHidden(true);if(!playing)player.toggle();}};
 const notify=t=>setToast(t);
 useEffect(()=>{if(player.error)setToast(player.error);},[player.error]);
 useEffect(()=>{if(!toast)return;const id=setTimeout(()=>setToast(''),2800);return()=>clearTimeout(id);},[toast]);
 
 useEffect(()=>{document.documentElement.lang=fa?'fa':'en';},[fa]);
 useEffect(()=>{
  const key=e=>{
   if(e.key==='Escape'){setLogin(false);setSettings(false);setCreating(false);setQueue(false);setFocus(false);setQuery('');}
   if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='k'){e.preventDefault();setFocus(false);requestAnimationFrame(()=>searchRef.current?.focus());}
   if((e.ctrlKey||e.metaKey)&&e.key===','){e.preventDefault();setSettings(v=>!v);}
   if(e.code==='Space'&&!['INPUT','TEXTAREA','BUTTON'].includes(e.target.tagName)&&!login&&!settings&&!creating){e.preventDefault();player.toggle();}
  };
  window.addEventListener('keydown',key);return()=>window.removeEventListener('keydown',key);
 },[login,settings,creating]);
 useEffect(()=>{contentRef.current?.scrollTo(0,0);},[page,playlist]);
 
 useEffect(()=>{
  const ended=()=>{if(repeat){player.seek(0);player.toggle();}else skip(shuffle?Math.max(1,Math.floor(Math.random()*songs.length)):1);};
  window.addEventListener('sepotify-ended',ended);
  return()=>window.removeEventListener('sepotify-ended',ended);
 });
 const navigate=p=>{setPage(p);setPlaylist('');setFocus(false);setQuery('');setSubmitted('');searchRun.current++;setResultsLoading(false);};
 const skip=delta=>{const list=songs;if(!list.length)return;const i=list.findIndex(t=>t.title===now.title);play(list[(Math.max(0,i)+delta+list.length)%list.length]);};
 const allSongs=songs;
 const [remote,setRemote]=useState([]);
 const [national,setNational]=useState(false);
 const [submitted,setSubmitted]=useState('');
 const [searchResults,setSearchResults]=useState([]);
 const [resultsLoading,setResultsLoading]=useState(false);
 const searchRun=useRef(0);
 const submitSearch=async text=>{
   const term=text.trim();
   if(!term)return;
   const run=++searchRun.current;
   setSubmitted(term);setPage('discover');setPlaylist('');setFocus(false);
   setResultsLoading(true);setSearchResults([]);
   const local=national?[]:songs.filter(t=>(t.title+' '+t.artist+' '+t.album).toLowerCase().includes(term.toLowerCase()));
   const found=await player.search(term,national);
   if(run!==searchRun.current)return;
   setSearchResults([...new Map([...found,...local].map(t=>[t.id||t.title+'|'+t.artist,t])).values()]);
   setResultsLoading(false);
 };
 const [searching,setSearching]=useState(false);
 useEffect(()=>{
  let live=true;
  if(!query.trim()){setRemote([]);setSearching(false);return;}
  setSearching(true);
  const timer=setTimeout(()=>player.search(query,national).then(xs=>{if(live){setRemote(xs);setSearching(false);}}),300);
  return()=>{live=false;clearTimeout(timer)};
 },[query,national]);

 
 const filtered=allSongs.filter(t=>(t.title+' '+t.artist).toLowerCase().includes(query.toLowerCase()));
 const row=(t,i,compact=false)=><div className={`song-row ${now.title===t.title?'current':''} ${compact?'compact':''}`} key={t.title}>
  <button className="song-main" onClick={()=>play(t)} aria-label={`Play ${t.title}`}><span className="row-number">{now.title===t.title&&playing?<span className="mini-eq"><i/><i/><i/></span>:String(i+1).padStart(2,'0')}</span><Cover src={t.cover}/><span><b>{t.title}</b><small>{compact?t.album:t.artist}</small></span></button>
  <span className="row-duration">{time(t.duration)}</span><IconButton icon={MoreHorizontal} label={`Add ${t.title} to queue`} onClick={e=>{const r=e.currentTarget.getBoundingClientRect();setMenuPos({x:Math.min(r.left,window.innerWidth-240),y:Math.min(r.bottom,window.innerHeight-260)});setQueueTrack(t);}}/>
 </div>;
 const pageLabel=playlist||({home:fa?'خانه':'Home',discover:fa?'کشف موسیقی':'Discover',artist:selectedArtist,artists:fa?'هنرمندان':'Artists',library:fa?'کتابخانه':'Your library'}[page]);
 return <div className={`preview ${light?'light':''} ${fa?'persian':''}`}>
  <div className="preview-toolbar desktop-toolbar"><div><span className="preview-dot"/>{fa?'پیش‌نمایش طراحی دسکتاپ':'DESKTOP DESIGN PREVIEW'}<span className="toolbar-separator"/>{fa?'داده و پخش نمونه':'Desktop'}</div><div><button onClick={()=>{setFa(v=>!v);if(prefs)persist({...prefs,appLanguage:fa?'en':'fa'});}}><Globe2 size={13}/>{fa?'English':'فارسی'}</button><button onClick={()=>setLogin(true)}><LogIn size={13}/>{fa?'نمایش ورود':'View sign in'}</button></div></div>
  <div className={`app-window page-${page} review-v2 ${sidebarHidden||focus?'sidebar-hidden':''} ${focus?'player-focused':''} ${queue?'queue-open':''}`} style={{'--art-rgb':artworkRgb}}>
   <div className="ambient-art" style={{backgroundImage:`url(${now.cover})`}}/>
   <aside className="sidebar glass" inert={sidebarHidden||focus} aria-hidden={sidebarHidden||focus}>
    <button className="hide-sidebar" aria-label="Hide sidebar" onClick={()=>setSidebarHidden(true)}><PanelLeftClose size={17}/></button>
    <button className="brand" onClick={()=>navigate('home')}><Disc3 size={25}/><span>sepotify.</span></button>
    <SlidingNavigation selected={page} onNavigate={navigate} items={[[Home,'home',fa?'خانه':'Home'],[Compass,'discover',fa?'کشف موسیقی':'Explore'],[Library,'library',fa?'کتابخانه':'Library'],[UserRound,'artists',fa?'هنرمندان':'Artists']]}/>
    <div className="playlist-heading"><h2>{fa?'پلی‌لیست‌ها':'Playlists'}</h2><IconButton icon={Plus} label="Create playlist" onClick={()=>setCreating(true)}/></div>
    <div className="sidebar-playlists">{[...playlists,...customLists].map(([name,count,cover],i)=><button className={`playlist-item ${playlist===name?'selected':''}`} onClick={()=>{setPlaylist(name);setPage('library');}} key={name}>{i===0?<span className="liked-cover"><Heart size={20} fill="currentColor"/></span>:<Cover src={cover}/>}<span><b>{name}</b><small>{count} {fa?'آهنگ':'Songs'}</small></span></button>)}</div>
    <div className="sidebar-bottom"><button className="listener" onClick={()=>setLogin(true)}><span className="avatar">R</span><span><b>{fa?'حساب کاربری':'Account'}</b><small>{fa?'ادامه به‌عنوان مهمان':'Listening as a guest'}</small></span><ArrowUpRight size={16}/></button><button className="sidebar-settings" onClick={()=>setSettings(true)}><Settings2 size={16}/>{fa?'تنظیمات':'Settings'}<span>⌘ ,</span></button></div>
   </aside>
   <main className="main-panel" ref={contentRef}>
    {!focus&&<SearchHeader national={national} onNational={setNational} onSearch={submitSearch} searching={searching} query={query} setQuery={setQuery} inputRef={searchRef} tracks={query.trim()?[...new Map([...remote,...allSongs].map(t=>[t.id,t])).values()]:allSongs} artists={artistProfiles} onArtist={openArtist} onTrack={t=>{play(t);navigate('discover');}} sidebarHidden={sidebarHidden} onShowSidebar={()=>setSidebarHidden(false)} fa={fa} light={light} onLight={toggleAppearance} onLogin={()=>setLogin(true)} pageLabel={pageLabel}/> }
    <LoadingReveal loading={player.loading && !songs.length} count={5} layout={page}>
    {page==='home'&&<div className="home-page"><div className="home-feature"><div className="portrait-panel"><img className="hero-portrait" src={now.cover} alt="Featured artwork"/><h1>{now.artist}</h1><button className="hero-play glass" onClick={()=>play(now)} aria-label="Play featured track"><Play size={22} fill="currentColor"/></button></div><section className="artist-summary"><div className="summary-profile"><Cover src={now.cover}/><div><h2>{now.artist} </h2><p>{now.mood || (fa?'هنرمند':'Artist')}</p></div></div><div className="artist-links"><button onClick={()=>openArtist(now.artist)}>{fa?'صفحه هنرمند':'View artist'}<ArrowUpRight size={13}/></button><button className={following.includes(now.artist)?'follow followed':'follow'} onClick={()=>{const next=following.includes(now.artist)?following.filter(a=>a!==now.artist):[...following,now.artist];setFollowing(next);localStorage.setItem('sepotify-following',JSON.stringify(next));}}>{following.includes(now.artist)?<><Check size={12}/>{fa?'دنبال می‌کنی':'Following'}</>:<><Plus size={12}/>{fa?'دنبال کردن':'Follow'}</>}</button></div><div className="section-title"><h3>{fa?'آهنگ‌های منتخب':'Top songs'}</h3><button onClick={shuffleTopSongs}><Shuffle size={13}/>{fa?'تصادفی':'Shuffle'}</button></div><div className="top-songs">{shuffledTopSongs.map((t,i)=>row(t,i,true))}</div></section></div><section className="album-section"><div className="section-title"><h2>{fa?'آلبوم‌ها':'Albums'}</h2><button onClick={()=>navigate('library')}>{fa?'نمایش همه':'View all'}<ArrowRight size={14}/></button></div><div className="album-grid">{[...new Set(songs.map(t=>t.album))].slice(0,6).map((name,i)=><button className="album-card" key={name} onClick={()=>play(songs.find(t=>t.album===name))}><Cover src={songs.find(t=>t.album===name)?.cover||portrait}/><b>{name}</b><span>{songs.find(t=>t.album===name)?.artist}</span><span className="album-play"><Play size={15} fill="currentColor"/></span></button>)}</div></section></div>}
    {page==='artists'&&<section className="artists-directory"><h1>{fa?'هنرمندان':'Artists'}</h1><div className="artist-directory-grid">{artistProfiles.map(a=><button className="directory-artist" key={a.name} onClick={()=>openArtist(a.name)}><Cover src={a.cover}/><div><h2>{a.name}</h2></div><ArrowUpRight size={19}/></button>)}</div></section>}
    {page==='artist'&&<ArtistDetail name={selectedArtist} tracks={artistSongs} portrait={artistSongs[0]?.cover||portrait} banner={artistSongs[0]?.cover||portrait} onPlay={play} onBack={()=>navigate('artists')} fa={fa}/>}
    {page==='discover'&&<ListeningRoom searchTerm={submitted} resultsLoading={resultsLoading} tracks={submitted?searchResults:allSongs} lyrics={player.lyrics} now={now} playing={playing} position={position} onPlay={play} onToggle={()=>player.toggle()} onSeek={player.seek} focus={focus} onFocus={setPlayerFocus} fa={fa} onArtist={openArtist}/>}
    {page==='library'&&<section className="library-page"><div className="library-heading"><Cover src={playlist==='Liked Songs'?portrait:covers[2]}/><div><h1>{playlist||(fa?'کتابخانه':'Library')}</h1><p>{songs.length} {fa?'آهنگ':'tracks'}</p><button className="library-play glass" onClick={()=>play(now)}><Play size={16} fill="currentColor"/>{fa?'پخش نمونه':'Play collection'}</button></div></div><div className="library-tracks"><div className="track-table-head"><span>#</span><span>{fa?'آهنگ':'TITLE / ARTIST'}</span><span>{fa?'زمان':'TIME'}</span></div>{(playlist?(prefs?.playlistsTracksMapJson?.[playlist]||songs.filter(t=>t.album===playlist)):songs).map((t,i)=>row(t,i))}</div></section>}
    </LoadingReveal>
   </main>
   {queueTrack&&<div className="desktop-menu-backdrop" onClick={()=>setQueueTrack(null)}><GlassCard tint={0.85} blur={10} className="desktop-track-menu" style={{left:menuPos.x,top:menuPos.y}} onClick={e=>e.stopPropagation()}><button onClick={()=>{play(queueTrack);setQueueTrack(null)}}>Play</button><button onClick={()=>{player.queue.current.push(queueTrack);setQueue(true);setQueueTrack(null)}}>Add to queue</button>{playlists.map(([name])=><button key={name} onClick={async()=>{await call('add_to_playlist',{playlistName:name,track:queueTrack});const p=await call('load_preferences');setPrefs(p);setQueueTrack(null)}}>Add to {name}</button>)}</GlassCard></div>}
   {queue&&<GlassCard tint={0.85} blur={10} className="queue-panel glass" role="complementary" aria-label="Queue"><div className="section-title"><h2>{fa?'صف بعدی':'Next up'}</h2><IconButton icon={X} label="Close queue" onClick={()=>setQueue(false)}/></div><p>{fa?'صف نمونه':'Your queue'}</p>{player.queue.current.slice(1,6).map((t,i)=><button className="queue-song" onClick={()=>play(t)} key={t.title}><span>{i+1}</span><Cover src={t.cover}/><span><b>{t.title}</b><small>{t.artist}</small></span></button>)}</GlassCard>}
   <footer className="player" aria-label="Playback controls"><PlayerGlass light={light}/><div className="now-playing"><Cover src={now.cover}/><div><b>{now.title}</b><span>{now.artist}<i>·</i>{now.album}</span></div><IconButton icon={Heart} label={liked?'Unlike song':'Like song'} active={liked} onClick={()=>toggleLike()}/></div><div className="transport"><IconButton icon={SkipBack} label="Previous song" onClick={()=>skip(-1)}/><IconButton icon={playing?Pause:Play} label={playing?'Pause preview':'Play preview'} className="play-toggle" onClick={()=>player.toggle()}/><IconButton icon={SkipForward} label="Next song" onClick={()=>skip(1)}/></div><div className="playback-progress"><span>{time(position)}</span><input aria-label="Playback position" type="range" min="0" max={now.duration} value={position} onChange={e=>setPosition(+e.target.value)} style={{'--progress':`${position/now.duration*100}%`}}/><span>{time(now.duration)}</span></div><div className="player-actions"><IconButton icon={volume?Volume2:VolumeX} label="Toggle mute" onClick={()=>setVolume(v=>v?0:75)}/><input className="volume-slider" aria-label="Volume" type="range" min="0" max="100" value={volume} onChange={e=>setVolume(+e.target.value)} style={{'--progress':`${volume}%`}}/><IconButton icon={Shuffle} label="Shuffle" active={shuffle} onClick={()=>setShuffle(v=>!v)}/><IconButton icon={Repeat2} label="Repeat" active={repeat} onClick={()=>setRepeat(v=>!v)}/><IconButton icon={ListMusic} label="Toggle queue" active={queue} onClick={()=>setQueue(v=>!v)}/></div></footer>
  </div>
  <div className="preview-bottom desktop-toolbar"><span>{fa?'اول ظاهر را نهایی می‌کنیم؛ بعد بازسازی بومی با rust-glass.':'A visual study. Native rust-glass implementation follows your approval.'}</span><div>{[['home',fa?'خانه':'Home'],['artists',fa?'هنرمندان':'Artists'],['discover',fa?'کشف':'Discover'],['login',fa?'ورود':'Sign in']].map(([id,label])=><button key={id} className={page===id?'active':''} onClick={()=>id==='login'?setLogin(true):navigate(id)}>{label}</button>)}</div></div>
  {toast&&<div className="toast glass" role="status"><Check size={16}/>{toast}</div>}
  {settings&&<GlassDialog open onOpenChange={open=>{if(!open)setSettings(false)}}><GlassDialogContent className="desktop-dialog"><div className="section-title"><GlassDialogTitle>{fa?'تنظیمات':'Settings'}</GlassDialogTitle><IconButton icon={X} label="Close settings" onClick={()=>setSettings(false)}/></div><div className="setting-row"><span>{fa?'ظاهر روشن':'Light appearance'}</span><button className={`toggle ${light?'on':''}`} onClick={toggleAppearance} aria-label="Light appearance" aria-pressed={light}><span/></button></div><div className="setting-row"><span>{fa?'زبان فارسی':'Persian language'}</span><button className={`toggle ${fa?'on':''}`} onClick={()=>{setFa(v=>!v);if(prefs)persist({...prefs,appLanguage:fa?'en':'fa'});}} aria-label="Persian language" aria-pressed={fa}><span/></button></div><div className="glass-info"><Disc3 size={22}/><p>{fa?'افکت شیشه با محتوای پشت پنل‌ها هماهنگ می‌شود.':'Liquid Glass adapts to the content behind panels.'}</p></div></GlassDialogContent></GlassDialog>}
  {creating&&<GlassDialog open onOpenChange={open=>{if(!open)setCreating(false)}}><GlassDialogContent className="desktop-dialog"><form className="dialog-form" onSubmit={e=>{e.preventDefault();const name=newName.trim();if(!name)return;if([...playlists,...customLists].some(p=>p[0]===name)){notify('A playlist with that name already exists');return;}if(prefs)persist({...prefs,playlistsTracksMapJson:{...prefs.playlistsTracksMapJson,[name]:[]}});setCreating(false);setNewName('');notify(fa?'پلی‌لیست نمونه ساخته شد':'Preview playlist created');}}><div className="section-title"><GlassDialogTitle>{fa?'پلی‌لیست جدید':'New playlist'}</GlassDialogTitle><IconButton icon={X} label="Close" onClick={()=>setCreating(false)}/></div><label htmlFor="playlist-name">{fa?'نام پلی‌لیست':'Playlist name'}</label><input id="playlist-name" className="playlist-name" value={newName} onChange={e=>setNewName(e.target.value)} required maxLength={60} autoFocus/><button type="submit" className="auth-submit">{fa?'ساخت در پیش‌نمایش':'Create preview playlist'}<Plus size={16}/></button></form></GlassDialogContent></GlassDialog>}
  {login&&<Login onClose={()=>setLogin(false)} fa={fa}/>}
 </div>;
}



