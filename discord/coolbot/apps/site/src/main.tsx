import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { RouterProvider } from '@tanstack/react-router';
import { getRouter } from '@/router';
import '@/styles/app.css';

const element = document.getElementById('root');
if (!element) throw new Error('root element is missing');

createRoot(element).render(
  <StrictMode>
    <RouterProvider router={getRouter()} />
  </StrictMode>,
);
