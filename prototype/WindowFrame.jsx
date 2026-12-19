import React from 'react';
import { Minus, Square, X } from 'lucide-react';
import { call } from './bridge';

export default function WindowFrame({ children }) {
  const action = command => call(command).catch(error => console.error(command, error));
  return <div className="desktop-frame">
    <div className="window-caption">
      <div className="window-drag"
        onMouseDown={event => {
          if (event.button === 0 && event.detail === 1) action('window_start_dragging');
        }}
        onDoubleClick={() => action('window_toggle_maximize')}>
        <span>Sepotify</span>
      </div>
      <div className="window-actions" aria-label="Window controls">
        <button aria-label="Minimize window" title="Minimize" onClick={() => action('window_minimize')}><Minus size={16}/></button>
        <button aria-label="Maximize or restore window" title="Maximize or restore" onClick={() => action('window_toggle_maximize')}><Square size={13}/></button>
        <button className="window-close" aria-label="Close application" title="Close" onClick={() => action('window_close')}><X size={17}/></button>
      </div>
    </div>
    <div className="window-content">{children}</div>
  </div>;
}
