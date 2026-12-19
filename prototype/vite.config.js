import {defineConfig} from 'vite';
import tailwindcss from '@tailwindcss/vite';
export default defineConfig(({mode})=>({
 plugins:[tailwindcss(),...(mode==='desktop'?[{name:'desktop-entry',transformIndexHtml:{order:'pre',handler(html){return html.replace('/main.jsx','/desktop-entry.jsx');}}}]:[])],
 base:'./'
}));
