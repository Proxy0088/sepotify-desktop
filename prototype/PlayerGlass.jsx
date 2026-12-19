import React, { memo } from 'react';

// Let WebView2 composite the scrolling content directly behind the player.
// No DOM snapshots or scroll timers are needed for this surface.
export default memo(function PlayerGlass() {
  return <div className="player-glass-layer" aria-hidden="true"/>;
});
