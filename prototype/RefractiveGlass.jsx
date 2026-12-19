import React, { useEffect, useId, useRef, useState } from 'react';

export default function RefractiveGlass() {
 const host=useRef(null),id=`glass-${useId().replace(/:/g,'')}`;
 const [map,setMap]=useState(null);
 useEffect(()=>{
  const element=host.current;
  const observer=new ResizeObserver(([entry])=>{
   const w=Math.max(1,Math.round(entry.contentRect.width)),h=Math.max(1,Math.round(entry.contentRect.height));
   const canvas=document.createElement('canvas');canvas.width=w;canvas.height=h;
   const ctx=canvas.getContext('2d');if(!ctx)return;
   const image = ctx.createImageData(w, h);
   // Rotate the displacement direction while keeping its magnitude constant.
   const strength = 112;
   for (let x = 0; x < w; x++) {
    const phase = (2 * Math.PI * x) / (4 * h);
    for (let y = 0; y < h; y++) {
     const angle = phase + Math.PI * (y / h - 0.5);
     const i = (y * w + x) * 4;
     image.data[i] = 127.5 + strength * Math.cos(angle);
     image.data[i + 1] = 127.5 + strength * Math.sin(angle);
     image.data[i + 2] = 128;
     image.data[i + 3] = 255;
    }
   }
   ctx.putImageData(image,0,0);setMap({url:canvas.toDataURL(),w,h});
  });observer.observe(element);return()=>observer.disconnect();
 },[]);
 return <div ref={host} className="refractive-glass" aria-hidden="true">
  {map&&<svg className="glass-filter-definitions" width="0" height="0"><defs><filter id={id} x="0" y="0" width="100%" height="100%" colorInterpolationFilters="sRGB">
   <feImage href={map.url} x="0" y="0" width={map.w} height={map.h} result="lens-map" preserveAspectRatio="none"/>
   <feDisplacementMap in="SourceGraphic" in2="lens-map" scale="10" xChannelSelector="R" yChannelSelector="G" result="bent"/>
   <feGaussianBlur in="bent" stdDeviation="2.5"/>
  </filter></defs></svg>}
  <div className="refraction-surface" style={map?{backdropFilter:`url(#${id})`,WebkitBackdropFilter:`url(#${id})`}:undefined}/>
 </div>;
}
