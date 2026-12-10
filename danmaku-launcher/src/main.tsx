import {createRoot} from 'react-dom/client';
import App from './App.tsx';
// Fuentes incluidas en el launcher (sin Google Fonts: funciona sin conexión).
// Noto Sans JP es la fuente de la interfaz (latín y japonés) y llega por
// rangos Unicode: solo se cargan los fragmentos que se muestran.
// JetBrains Mono (variable) es la monoespaciada.
import '@fontsource/noto-sans-jp/400.css';
import '@fontsource/noto-sans-jp/500.css';
import '@fontsource/noto-sans-jp/700.css';
import '@fontsource-variable/jetbrains-mono';
// OpenDyslexic (Abelardo González, OFL): solo se descarga si se activa.
import '@fontsource/opendyslexic/400.css';
import '@fontsource/opendyslexic/700.css';
import './index.css';

createRoot(document.getElementById('root')!).render(<App />);
