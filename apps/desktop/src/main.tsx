import { isTauri } from '@tauri-apps/api/core';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { App } from './App.tsx';
import './styles.css';

// 가짜 자료는 개발 서버를 브라우저로 열었을 때만. 빌드에는 들어가지 않는다
const backend =
  import.meta.env.DEV && !isTauri() ? (await import('./demo.ts')).demoBackend : (await import('./tauri.ts')).tauriBackend;

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App backend={backend} />
  </StrictMode>,
);
