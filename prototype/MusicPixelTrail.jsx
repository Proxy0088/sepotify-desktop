import { useEffect, useRef } from 'react';

// PixelTrail's grid, lifetime and interpolated pointer model, adapted to three
// music icon stamps instead of pixel cells. Canvas2D needs no new dependencies.
export default function MusicPixelTrail({gridSize=50,trailSize=.1,maxAge=500,interpolate=5}) {
 const canvasRef=useRef(null);
 useEffect(()=>{
  const canvas=canvasRef.current,ctx=canvas.getContext('2d');
  if(!ctx)return;
  const reduced=matchMedia('(prefers-reduced-motion: reduce)');
  const sprites=[0,1,2].map(kind=>{
   const sprite=document.createElement('canvas');sprite.width=sprite.height=96;
   const c=sprite.getContext('2d');c.scale(4,4);c.strokeStyle=['#f04470','#b7bac4','#c30d40'][kind];c.lineWidth=1.5;c.lineCap='round';c.lineJoin='round';
   c.beginPath();
   if(kind===0){c.moveTo(9,18);c.lineTo(9,5);c.lineTo(21,3);c.lineTo(21,16);c.moveTo(9,8);c.lineTo(21,6);c.moveTo(9,18);c.ellipse(6,18,3,3,0,0,Math.PI*2);c.moveTo(21,16);c.ellipse(18,16,3,3,0,0,Math.PI*2);}
   if(kind===1){c.arc(12,12,9,0,Math.PI*2);c.moveTo(15,12);c.arc(12,12,3,0,Math.PI*2);c.moveTo(5,12);c.arc(12,12,7,Math.PI,Math.PI*1.35);c.moveTo(19,12);c.arc(12,12,7,0,Math.PI*.35);}
   if(kind===2){c.moveTo(3,14);c.lineTo(3,12);c.arc(12,12,9,Math.PI,0);c.lineTo(21,14);c.moveTo(3,13);c.lineTo(6,13);c.lineTo(6,21);c.lineTo(3,21);c.closePath();c.moveTo(18,13);c.lineTo(21,13);c.lineTo(21,21);c.lineTo(18,21);c.closePath();}
   c.stroke();return sprite;
  });
  let width=1,height=1,ratio=1,raf=0,last=null;const cells=new Map();
  const resize=()=>{const r=canvas.getBoundingClientRect();width=r.width;height=r.height;ratio=Math.min(devicePixelRatio||1,2);canvas.width=Math.round(width*ratio);canvas.height=Math.round(height*ratio);ctx.setTransform(ratio,0,0,ratio,0,0);};
  const draw=now=>{
   raf=0;ctx.clearRect(0,0,width,height);
   const size=Math.max(width,height)/gridSize;
   for(const [key,cell] of cells){const age=(now-cell.at)/maxAge;if(age>=1){cells.delete(key);continue;}const envelope=Math.min(age/.2,1)*Math.pow(1-age,1.3);const side=size*.85*(.7+envelope*.3);ctx.globalAlpha=envelope*cell.force*.85;ctx.drawImage(sprites[cell.kind],cell.x-side/2,cell.y-side/2,side,side);}
   ctx.globalAlpha=1;if(cells.size)raf=requestAnimationFrame(draw);
  };
  const stamp=(x,y)=>{const cs=Math.max(width,height)/gridSize,r=Math.max(width,height)*trailSize*.42,cx=Math.floor(x/cs),cy=Math.floor(y/cs),reach=Math.ceil(r/cs),now=performance.now();for(let iy=-reach;iy<=reach;iy++)for(let ix=-reach;ix<=reach;ix++){const px=(cx+ix+.5)*cs,py=(cy+iy+.5)*cs,d=Math.hypot(px-x,py-y);if(d>r)continue;const key=`${cx+ix}:${cy+iy}`;cells.set(key,{x:px,y:py,at:now,force:1-d/r*.65,kind:Math.abs((cx+ix)*7+(cy+iy)*11)%3});}};
  const move=e=>{if(reduced.matches||document.hidden)return;const box=canvas.getBoundingClientRect(),x=e.clientX-box.left,y=e.clientY-box.top;if(x<0||y<0||x>width||y>height){last=null;return;}if(last){const distance=Math.hypot(x-last.x,y-last.y),steps=Math.min(32,Math.max(1,Math.ceil(distance/(Math.max(width,height)/gridSize*interpolate/5))));for(let i=1;i<=steps;i++)stamp(last.x+(x-last.x)*i/steps,last.y+(y-last.y)*i/steps);}else stamp(x,y);last={x,y};if(!raf)raf=requestAnimationFrame(draw);};
  const clear=()=>{last=null;cells.clear();cancelAnimationFrame(raf);raf=0;ctx.clearRect(0,0,width,height);};
  const observer=new ResizeObserver(()=>{resize();clear();});observer.observe(canvas);
  window.addEventListener('pointermove',move,{passive:true});window.addEventListener('blur',clear);reduced.addEventListener('change',clear);resize();
  return()=>{observer.disconnect();cancelAnimationFrame(raf);window.removeEventListener('pointermove',move);window.removeEventListener('blur',clear);reduced.removeEventListener('change',clear);};
 },[gridSize,trailSize,maxAge,interpolate]);
 return <div className="music-pixel-trail" aria-hidden="true"><canvas ref={canvasRef}/></div>;
}

