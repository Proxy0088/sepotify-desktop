import React, { useEffect, useState } from 'react';

function SkeletonRows({ count }) {
  return Array.from({length:count}, (_,i)=><div className="skeleton-row" key={i}><i/><span><b/><b/></span></div>);
}

function SkeletonLayout({ layout, count }) {
  if (layout === 'home') return <div className="skeleton-home">
    <div className="skeleton-feature">
      <div className="skeleton-portrait skeleton-block"/>
      <div className="skeleton-summary">
        <div className="skeleton-row"><i/><span><b/><b/></span></div>
        <div className="skeleton-line skeleton-block"/>
        <SkeletonRows count={4}/>
      </div>
    </div>
    <div className="skeleton-albums">{Array.from({length:6}, (_,i)=><div key={i}><i className="skeleton-block"/><b className="skeleton-block"/></div>)}</div>
  </div>;
  if (layout === 'library') return <div className="skeleton-library">
    <div className="skeleton-library-heading"><i className="skeleton-block"/><span><b className="skeleton-block"/><b className="skeleton-block"/></span></div>
    <SkeletonRows count={count}/>
  </div>;
  if (layout === 'artists') return <div className="skeleton-artists">
    <div className="skeleton-line skeleton-block"/>
    {Array.from({length:count}, (_,i)=><div className="skeleton-row" key={i}><i/><span><b/><b/></span></div>)}
  </div>;
  if (layout === 'discover') return <div className="skeleton-discover">
    <div><div className="skeleton-line skeleton-block"/><SkeletonRows count={6}/></div>
    <div className="skeleton-record skeleton-block"/>
    <div className="skeleton-summary">
      <div className="skeleton-cover skeleton-block"/>
      <div className="skeleton-line skeleton-block"/>
      <div className="skeleton-line skeleton-block"/>
      <SkeletonRows count={3}/>
    </div>
  </div>;
  return <SkeletonRows count={count}/>;
}

export default function LoadingReveal({ loading, children, count = 4, layout = 'rows' }) {
  const [leaving, setLeaving] = useState(false);
  useEffect(() => {
    if (loading) { setLeaving(true); return; }
    const timer = setTimeout(() => setLeaving(false), 400);
    return () => clearTimeout(timer);
  }, [loading]);
  return <div className={`t-skel ${loading?'':'is-revealed'}`} aria-busy={loading}>
    {(loading || leaving) && <div className="t-skel-skeleton is-pulsing" aria-hidden="true">
      <SkeletonLayout layout={layout} count={count}/>
    </div>}
    <div className="t-skel-content" aria-hidden={loading} inert={loading}>{children}</div>
  </div>;
}
