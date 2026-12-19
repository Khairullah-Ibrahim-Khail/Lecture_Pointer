import { createRoot } from 'react-dom/client';
import { Toolbar } from './Toolbar';
import './toolbar.css';

document.addEventListener('contextmenu', (e) => e.preventDefault());
createRoot(document.getElementById('root')!).render(<Toolbar />);
