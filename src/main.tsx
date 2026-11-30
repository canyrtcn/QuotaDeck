import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import './styles/theme.css';
import App from './App';
import { TrayPopover } from './components/TrayPopover';

const isTrayMode =
  typeof window !== 'undefined' &&
  new URLSearchParams(window.location.search).get('mode') === 'tray';

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    {isTrayMode ? <TrayPopover /> : <App />}
  </StrictMode>,
);
