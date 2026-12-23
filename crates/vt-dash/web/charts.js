// The two drawings the dashboard uses: an arc gauge and a line over time.

const NS = "http://www.w3.org/2000/svg";

export function svg(tag, attrs = {}, ...children) {
  const el = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attrs)) if (v != null) el.setAttribute(k, v);
  el.append(...children);
  return el;
}

const at = (cx, cy, r, deg) => {
  const a = ((deg - 90) * Math.PI) / 180;
  return [cx + r * Math.cos(a), cy + r * Math.sin(a)];
};
const arc = (from, to, r) => {
  const [x1, y1] = at(100, 96, r, from), [x2, y2] = at(100, 96, r, to);
  return `M${x1} ${y1}A${r} ${r} 0 ${to - from > 180 ? 1 : 0} 1 ${x2} ${y2}`;
};
const START = -120, SWEEP = 240;

// A 240 degree gauge; set(value, text, status) moves it. A null value leaves it empty.
export function gauge({ min, max, unit, label, marks = [] }) {
  const fill = svg("path", { class: "fill", "stroke-width": 12, "stroke-linecap": "round" });
  const value = svg("text", { class: "value", x: 100, y: 104 });
  const root = svg("svg", { class: "gauge", viewBox: "0 0 200 164", role: "img" },
    svg("path", { class: "track", "stroke-width": 12, "stroke-linecap": "round", d: arc(START, START + SWEEP, 80) }),
    fill, value,
    svg("text", { class: "unit", x: 100, y: 124 }, unit),
    svg("text", { class: "end", x: 34, y: 158 }, String(min)),
    svg("text", { class: "end", x: 166, y: 158 }, String(max)));
  for (const m of marks) {
    const deg = START + (SWEEP * (m - min)) / (max - min);
    const [x1, y1] = at(100, 96, 68, deg), [x2, y2] = at(100, 96, 60, deg);
    root.append(svg("line", { class: "track", x1, y1, x2, y2, "stroke-width": 2 }));
  }
  const set = (v, text, status) => {
    const has = v != null && Number.isFinite(v);
    value.textContent = has ? text : "–";
    root.setAttribute("aria-label", `${label}: ${has ? `${text} ${unit}` : "no value"}`);
    fill.setAttribute("class", `fill ${status || ""}`);
    const share = has ? Math.min(1, Math.max(0, (v - min) / (max - min))) : 0;
    if (share > 0.004) fill.setAttribute("d", arc(START, START + SWEEP * share, 80));
    else fill.removeAttribute("d");
  };
  set(null);
  return { root, set };
}

function ticks(lo, hi, about) {
  const raw = (hi - lo) / about;
  const mag = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((n) => n * mag).find((s) => s >= raw);
  const out = [];
  for (let v = Math.ceil(lo / step - 1e-9) * step; v <= hi + step * 1e-6; v += step) out.push(+v.toFixed(6));
  return out;
}

const clock = (t, span) => {
  const d = new Date(t);
  if (span < 10 * 60e3) return d.toLocaleTimeString([], { hour: "numeric", minute: "2-digit", second: "2-digit" });
  if (span < 20 * 3600e3) return d.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  if (span < 300 * 86400e3) return d.toLocaleDateString([], { month: "short", day: "numeric" });
  return d.toLocaleDateString([], { month: "short", year: "numeric" });
};

// Points are {t, v, more}. Readings further apart than `gap` are not joined: nothing is known of
// what lay between. refs are {v, name}; `floor` and `ceil` keep a small wobble from looking large.
export function lineChart(box, { points, unit, digits = 1, refs = [], gap = Infinity, floor, ceil, dots = true, label }) {
  const W = Math.max(280, box.clientWidth || 600), H = 220;
  const pad = { l: 44, r: 14, t: 14, b: 26 };
  box.replaceChildren();
  if (!points.length) {
    box.append(Object.assign(document.createElement("p"), { className: "muted", textContent: "No readings yet." }));
    return;
  }
  const vs = [...points.map((p) => p.v), ...refs.map((r) => r.v)];
  let lo = Math.min(...vs, floor ?? Infinity), hi = Math.max(...vs, ceil ?? -Infinity);
  if (hi - lo < 1e-9) { lo -= 1; hi += 1; }
  const room = (hi - lo) * 0.06;
  lo -= lo === 0 ? 0 : room; hi += room;
  let t0 = points[0].t, t1 = points[points.length - 1].t;
  if (t1 - t0 < 1000) { t0 -= 30e3; t1 += 30e3; }
  const x = (t) => pad.l + ((W - pad.l - pad.r) * (t - t0)) / (t1 - t0);
  const y = (v) => H - pad.b - ((H - pad.t - pad.b) * (v - lo)) / (hi - lo);
  const root = svg("svg", { viewBox: `0 0 ${W} ${H}`, height: H, role: "img", "aria-label": label });
  for (const v of ticks(lo, hi, 4)) {
    root.append(svg("line", { class: "grid-line", x1: pad.l, x2: W - pad.r, y1: y(v), y2: y(v) }),
      svg("text", { class: "axis", x: pad.l - 8, y: y(v) + 4, "text-anchor": "end" }, String(v)));
  }
  const n = Math.max(2, Math.min(5, Math.floor(W / 150)));
  let last = "";
  for (let i = 0; i < n; i++) {
    const t = t0 + ((t1 - t0) * i) / (n - 1), text = clock(t, t1 - t0);
    if (text === last) continue;
    last = text;
    root.append(svg("text", { class: "axis", x: x(t), y: H - 6, "text-anchor": i === 0 ? "start" : i === n - 1 ? "end" : "middle" }, text));
  }
  const runs = [];
  for (const p of points) {
    const run = runs[runs.length - 1];
    if (run && p.t - run[run.length - 1].t <= gap) run.push(p);
    else runs.push([p]);
  }
  for (const run of runs.filter((r) => r.length > 1)) {
    const d = run.map((p, i) => `${i ? "L" : "M"}${x(p.t).toFixed(1)} ${y(p.v).toFixed(1)}`).join("");
    root.append(svg("path", { class: "area", d: `${d}L${x(run[run.length - 1].t)} ${H - pad.b}L${x(run[0].t)} ${H - pad.b}Z` }),
      svg("path", { class: "line", d }));
  }
  for (const r of refs) {
    root.append(svg("line", { class: "ref", x1: pad.l, x2: W - pad.r, y1: y(r.v), y2: y(r.v) }),
      svg("text", { class: "axis", x: W - pad.r, y: y(r.v) - 5, "text-anchor": "end" }, `${r.name} ${r.v} ${unit}`));
  }
  const alone = new Set(runs.filter((r) => r.length === 1).map((r) => r[0]));
  const few = dots && points.length <= 40;
  for (const p of points) if (few || alone.has(p)) root.append(svg("circle", { class: "dot", cx: x(p.t), cy: y(p.v), r: 5 }));
  const cross = svg("line", { class: "cross", y1: pad.t, y2: H - pad.b, visibility: "hidden" });
  const mark = svg("circle", { class: "dot", r: 6, visibility: "hidden" });
  root.append(cross, mark);
  const tip = Object.assign(document.createElement("div"), { className: "tip", hidden: true });
  box.append(root, tip);
  const show = (p) => {
    for (const el of [cross, mark]) el.setAttribute("visibility", p ? "visible" : "hidden");
    tip.hidden = !p;
    if (!p) return;
    const px = x(p.t);
    cross.setAttribute("x1", px); cross.setAttribute("x2", px);
    mark.setAttribute("cx", px); mark.setAttribute("cy", y(p.v));
    const b = Object.assign(document.createElement("b"), { textContent: `${p.v.toFixed(digits)} ${unit}` });
    tip.replaceChildren(b, new Date(p.t).toLocaleString([], { dateStyle: "medium", timeStyle: "short" }));
    if (p.more) tip.append(document.createElement("br"), p.more);
    const w = tip.offsetWidth, scale = box.clientWidth / W;
    tip.style.left = `${Math.min(box.clientWidth - w, Math.max(0, px * scale - w / 2))}px`;
  };
  const nearest = (e) => {
    const r = root.getBoundingClientRect(), px = ((e.clientX - r.left) * W) / r.width;
    return points.reduce((a, b) => (Math.abs(x(b.t) - px) < Math.abs(x(a.t) - px) ? b : a));
  };
  root.addEventListener("pointermove", (e) => { box.dataset.hover = "1"; show(nearest(e)); });
  root.addEventListener("pointerdown", (e) => show(nearest(e)));
  root.addEventListener("pointerleave", () => { delete box.dataset.hover; show(null); });
}
