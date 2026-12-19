import React, { useLayoutEffect, useRef } from 'react';

export default function SlidingNavigation({ items, selected, onNavigate }) {
  const nav = useRef(null);
  const pill = useRef(null);
  useLayoutEffect(() => {
    const root = nav.current;
    const marker = pill.current;
    const measure = (animate) => {
      const tab = root.querySelector('[aria-current="page"]');
      if (!tab) { marker.style.opacity = '0'; return; }
      if (!animate) marker.style.transition = 'none';
      marker.style.height = `${tab.offsetHeight}px`;
      marker.style.transform = `translateY(${tab.offsetTop}px)`;
      marker.style.opacity = '1';
      if (!animate) { void marker.offsetWidth; marker.style.transition = ''; }
    };
    measure(false);
    const observer = new ResizeObserver(() => measure(false));
    observer.observe(root);
    root.addEventListener('slide-selection', () => measure(true));
    return () => observer.disconnect();
  }, []);
  useLayoutEffect(() => {
    const root = nav.current;
    const marker = pill.current;
    const tab = root.querySelector('[aria-current="page"]');
    marker.style.opacity = tab ? '1' : '0';
    if (tab) {
      marker.style.height = `${tab.offsetHeight}px`;
      marker.style.transform = `translateY(${tab.offsetTop}px)`;
    }
  }, [selected]);
  return <nav ref={nav} className="t-slide-nav" aria-label="Main navigation">
    <span ref={pill} className="t-slide-marker" aria-hidden="true"/>
    {items.map(([Icon, id, label]) => <button key={id} className={`nav-item ${selected===id?'selected':''}`} aria-current={selected===id?'page':undefined} onClick={()=>onNavigate(id)}><Icon size={21}/><span>{label}</span></button>)}
  </nav>;
}
