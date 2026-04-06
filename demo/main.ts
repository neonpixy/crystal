// @omnidea/crystal demo — THIS is what using Crystal looks like.
// No GPUDevice. No textures. No shaders. No uniform buffers.

import { Crystal, FacetPresets } from '../src/index.js';
import type { CrystalElement } from '../src/index.js';

// ── Backdrop ────────────────────────────────────────────────────────────

const bg = document.getElementById('bg') as HTMLCanvasElement;

function drawBackdrop() {
  const dpr = devicePixelRatio || 1;
  const w = innerWidth, h = innerHeight;
  bg.width = w * dpr; bg.height = h * dpr;
  bg.style.width = w + 'px'; bg.style.height = h + 'px';
  const ctx = bg.getContext('2d')!;
  ctx.scale(dpr, dpr);

  const grad = ctx.createLinearGradient(0, 0, w, h);
  grad.addColorStop(0, '#0d0d2b'); grad.addColorStop(0.3, '#1a0a3e');
  grad.addColorStop(0.5, '#2d1b69'); grad.addColorStop(0.7, '#0a3a5e');
  grad.addColorStop(1, '#0d2818');
  ctx.fillStyle = grad; ctx.fillRect(0, 0, w, h);

  const blobs = [
    { x: w*0.15, y: h*0.25, r: 120, c: '#ff6b6b' },
    { x: w*0.7, y: h*0.15, r: 100, c: '#4ecdc4' },
    { x: w*0.45, y: h*0.6, r: 140, c: '#ffe66d' },
    { x: w*0.85, y: h*0.7, r: 90, c: '#a29bfe' },
    { x: w*0.08, y: h*0.8, r: 110, c: '#fd79a8' },
    { x: w*0.55, y: h*0.08, r: 80, c: '#55efc4' },
  ];
  for (const b of blobs) {
    const g = ctx.createRadialGradient(b.x, b.y, 0, b.x, b.y, b.r);
    g.addColorStop(0, b.c + 'cc'); g.addColorStop(0.6, b.c + '44'); g.addColorStop(1, 'transparent');
    ctx.fillStyle = g; ctx.beginPath(); ctx.arc(b.x, b.y, b.r, 0, Math.PI * 2); ctx.fill();
  }

  ctx.strokeStyle = 'rgba(255,255,255,0.04)'; ctx.lineWidth = 1;
  for (let x = 0; x < w; x += 60) { ctx.beginPath(); ctx.moveTo(x, 0); ctx.lineTo(x, h); ctx.stroke(); }
  for (let y = 0; y < h; y += 60) { ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(w, y); ctx.stroke(); }
}
drawBackdrop();

// ════════════════════════════════════════════════════════════════════════
// CRYSTAL API — This is everything a program author writes.
// ════════════════════════════════════════════════════════════════════════

const crystal = await Crystal.init();
if (!crystal) { document.getElementById('status')!.textContent = 'WebGPU not available'; throw new Error(); }
crystal.setBackdrop(bg);

// ── Glass Text ──────────────────────────────────────────────────────────

const title = crystal.text('Omninet', {
  font: 'bold 120px -apple-system, BlinkMacSystemFont, system-ui, sans-serif',
});

// ── Glass SVG (Omnidea Pinwheel) ────────────────────────────────────────

const pinwheelSVG = `<?xml version="1.0" encoding="UTF-8"?><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><defs><style>.a{fill:#fd0100}.b{fill:#00df4f}.c{fill:#02aefd}.d{fill:#ce01fd}.e{fill:#fff}.f{fill:#fd8402}.g{fill:#f0bc04}</style></defs><path class="f" d="M336.62,144.64c26.37,0,50.6,9.26,69.7,24.64,3.22,20.78.47,41.83-8.04,61.34-39.46-42.25-101.93-56.19-156.06-33.4,19.69-31.51,54.59-52.58,94.41-52.58Z"/><path class="g" d="M300.34,214.72c46.68,35.56,65.75,96.62,48.8,151.88,21.5-2.42,41.15-10.98,57.18-23.89,3.88-24.99-.79-50.34-13.6-72.53-19.84-34.37-55.38-54.05-92.38-55.46Z"/><path class="a" d="M188.72,214.96c2.24,8.34,5.47,16.23,9.44,23.67,7.29-58.34,50.63-105.53,107-118.58-12.88-17.4-30.16-30.11-49.39-37.51-22.76,8.87-42.79,25.18-55.93,47.93-14.87,25.76-18.83,55.76-11.12,84.5Z"/><path class="b" d="M312.17,381.35c19.86-34.42,19.11-75.08,1.77-107.85-7.34,58.35-50.75,105.53-107.19,118.5,12.79,17.33,29.94,30.03,49.03,37.47,22.95-8.83,43.15-25.22,56.38-48.12Z"/><path class="d" d="M186.9,293.89c8.38,2.24,16.87,3.38,25.33,3.66-24.82-18.65-42.69-44.8-50.85-75.26-3.23-12.03-4.82-24.25-4.82-36.38,0-13.72,2.11-27.33,6.15-40.48-21.44,2.47-41.03,11.03-57.01,23.93-3.91,25.01.75,50.41,13.59,72.64,14.88,25.76,38.89,44.19,67.62,51.89Z"/><path class="c" d="M269.78,314.98c-28.46,12.03-59.88,14.37-90.2,6.25-25.72-6.89-48.32-20.73-65.99-39.78-8.4,19.31-11.14,40.37-7.89,61.19,19.11,15.43,43.38,24.72,69.8,24.72,39.73,0,74.57-20.98,94.28-52.38Z"/><path class="e" d="M255.95,287.78c-5.79,0-11.14-1.67-15.82-4.38l.04-.07c-1.24-.71-2.37-1.55-3.58-2.3-7.5-5.82-12.43-14.82-12.43-25.03h.22c0-1.49.17-2.94.22-4.41,1.39-9.85,7.25-18.19,15.52-22.99l.04.07c1.44-.83,2.94-1.49,4.41-2.25,3.54-1.37,7.36-2.2,11.37-2.2,6.46,0,12.46,1.96,17.48,5.29.15.09.29.19.44.28,8.36,5.73,13.86,15.34,13.86,26.22,0,17.52-14.26,31.78-31.78,31.78Z"/></svg>`;

const pinwheel = await crystal.svg(pinwheelSVG, {
  width: 220, height: 220,
});

// ── Glass Shapes (analytic SDF) ─────────────────────────────────────────

const rect = crystal.rect({ width: 260, height: 180, cornerRadius: 16 });
const circle = crystal.ellipse({ width: 180, height: 180 });
const hex = crystal.polygon({ width: 190, height: 190, sides: 6 });
const star = crystal.star({ width: 190, height: 190, points: 5 });

// ── Layout ──────────────────────────────────────────────────────────────

const vw = innerWidth, vh = innerHeight;

// Top row: text + pinwheel
const topW = title.width + 30 + pinwheel.width;
title.setPosition(Math.round((vw - topW) / 2), Math.round(vh * 0.17));
pinwheel.setPosition(
  Math.round((vw - topW) / 2) + title.width + 30,
  Math.round(vh * 0.17) - Math.round((pinwheel.height - title.height) / 2),
);

// Bottom row: analytic shapes
const shapes = [rect, circle, hex, star];
const shapeW = shapes.reduce((s, el) => s + el.width, 0) + (shapes.length - 1) * 30;
let cx = Math.round((vw - shapeW) / 2);
for (const el of shapes) {
  el.setPosition(cx, Math.round(vh * 0.55));
  cx += el.width + 30;
}

// Add all to DOM
const allElements = [title, pinwheel, rect, circle, hex, star];
for (const el of allElements) {
  el.element.classList.add('glass-canvas');
  document.body.appendChild(el.element);
}

// ── Drag ────────────────────────────────────────────────────────────────

let dragEl: CrystalElement | null = null;
let dsx = 0, dsy = 0, dox = 0, doy = 0;

for (const el of allElements) {
  el.element.addEventListener('pointerdown', (e: PointerEvent) => {
    dragEl = el;
    dsx = e.clientX; dsy = e.clientY;
    dox = parseInt(el.element.style.left) || 0;
    doy = parseInt(el.element.style.top) || 0;
    el.element.classList.add('dragging');
    el.element.setPointerCapture(e.pointerId);
    // Bring to front — glass-on-glass renders back-to-front by z-index
    el.promote();
  });
}
addEventListener('pointermove', (e: PointerEvent) => {
  if (!dragEl) return;
  dragEl.setPosition(dox + (e.clientX - dsx), doy + (e.clientY - dsy));
  // Re-render all elements so glass-on-glass compositing updates
  crystal.renderAll();
});
addEventListener('pointerup', () => {
  if (dragEl) dragEl.element.classList.remove('dragging');
  dragEl = null;
});

// ── Controls ────────────────────────────────────────────────────────────

// Slider controls (0-100 → 0.0-1.0)
const sliderStyle: Record<string, number> = {
  frost: 0.5, refraction: 0.35, dispersion: 0.15, splay: 0.0, depth: 0.0,
  lightIntensity: 0.6, lightRotation: 0.6, lightBanding: 0.5, edgeWidth: 0.05,
};

function applyAll() {
  for (const el of allElements) {
    el.setStyle(sliderStyle);
  }
  crystal.renderAll();
}

for (const key of Object.keys(sliderStyle)) {
  const slider = document.getElementById(key) as HTMLInputElement;
  const valEl = document.getElementById(`${key}-val`)!;
  slider.addEventListener('input', () => {
    sliderStyle[key] = parseInt(slider.value) / 100;
    valEl.textContent = sliderStyle[key].toFixed(2);
    applyAll();
  });
}

// Dome smoothing (1-20, integer)
{
  const slider = document.getElementById('domeSmoothing') as HTMLInputElement;
  const valEl = document.getElementById('domeSmoothing-val')!;
  slider.addEventListener('input', () => {
    const v = parseInt(slider.value);
    valEl.textContent = String(v);
    for (const el of allElements) el.setStyle({ domeSmoothing: v });
    crystal.renderAll();
  });
}

// Dome scale (0-100 slider → 0.00-0.10)
{
  const slider = document.getElementById('domeScale') as HTMLInputElement;
  const valEl = document.getElementById('domeScale-val')!;
  slider.addEventListener('input', () => {
    const v = parseInt(slider.value) / 1000;
    valEl.textContent = v.toFixed(2);
    for (const el of allElements) el.setStyle({ domeScale: v });
    crystal.renderAll();
  });
}

// Resonance toggle
{
  const checkbox = document.getElementById('resonance') as HTMLInputElement;
  const valEl = document.getElementById('resonance-val')!;
  checkbox.addEventListener('change', () => {
    valEl.textContent = checkbox.checked ? 'on' : 'off';
    for (const el of allElements) el.setStyle({ resonance: checkbox.checked });
    crystal.renderAll();
  });
}

// Tint color + opacity
{
  const colorPicker = document.getElementById('tintColor') as HTMLInputElement;
  const opacitySlider = document.getElementById('tintOpacity') as HTMLInputElement;
  const valEl = document.getElementById('tintOpacity-val')!;

  function applyTint() {
    const hex = colorPicker.value;
    const r = parseInt(hex.slice(1, 3), 16) / 255;
    const g = parseInt(hex.slice(3, 5), 16) / 255;
    const b = parseInt(hex.slice(5, 7), 16) / 255;
    const opacity = parseInt(opacitySlider.value) / 100;
    valEl.textContent = opacity.toFixed(2);
    for (const el of allElements) {
      el.setStyle({ tintColor: { r, g, b, a: 1 }, tintOpacity: opacity });
    }
    crystal.renderAll();
  }

  colorPicker.addEventListener('input', applyTint);
  opacitySlider.addEventListener('input', applyTint);
}

// ── Initial render ──────────────────────────────────────────────────────
crystal.renderAll();
addEventListener('resize', () => { drawBackdrop(); crystal.renderAll(); });
document.getElementById('status')!.textContent = '6 glass elements via Crystal API. Drag them around.';
