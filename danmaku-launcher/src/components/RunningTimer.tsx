import { useEffect, useState } from 'react';
import { formatTimer } from '../utils/modalLogic.ts';

/**
 * Tiempo de la partida en curso. Lleva su propio tic de 1 s para que solo se
 * repinte este texto y no toda la aplicación.
 */
export default function RunningTimer({ since }: { since: number }) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, []);
  return <>{formatTimer((now - since) / 1000)}</>;
}
