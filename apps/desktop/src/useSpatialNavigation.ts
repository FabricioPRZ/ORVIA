import { useEffect } from "react";

const DIRECTIONS: Record<string, [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

function center(r: DOMRect) {
  return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
}

export function useSpatialNavigation() {
  useEffect(() => {
    function onKeyDown(e: KeyboardEvent) {
      const dir = DIRECTIONS[e.key];
      if (!dir || e.altKey || e.ctrlKey || e.metaKey) return;
      e.preventDefault();

      const items = [...document.querySelectorAll<HTMLButtonElement>("button:not(:disabled, [inert] *)")];
      const current = items.find((el) => el === document.activeElement);
      if (!current) return items[0]?.focus();

      const rect = current.getBoundingClientRect();
      const from = center(rect);
      let best: HTMLButtonElement | undefined;
      let bestScore = Infinity;

      for (const el of items) {
        const r = el.getBoundingClientRect();
        // Izquierda y derecha no saltan de fila
        if (dir[0] && (r.bottom <= rect.top || r.top >= rect.bottom)) continue;
        const to = center(r);
        const forward = (to.x - from.x) * dir[0] + (to.y - from.y) * dir[1];
        if (forward <= 1) continue;
        const side = Math.abs((to.x - from.x) * dir[1]);
        const score = forward + side * 2;
        if (score < bestScore) [best, bestScore] = [el, score];
      }
      // Al llegar a los controles de música, primero la pausa
      const keys = best?.closest(".keys");
      if (keys && !keys.contains(current)) best = keys.querySelector<HTMLButtonElement>("[data-main]") ?? best;
      best?.focus();
    }

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);
}
