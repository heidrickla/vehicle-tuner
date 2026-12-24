import { gauge, lineChart, svg } from "/charts.js";

const $ = (id) => document.getElementById(id);
const PATHS = {
  gauge: "M4 17a9 9 0 1 1 16 0M12 14l4-5",
  sliders: "M4 7h9M17 7h3M4 17h3M11 17h9M15 4.5v5M9 14.5v5",
  chip: "M7 7h10v10H7zM10 3v4M14 3v4M10 17v4M14 17v4M3 10h4M3 14h4M17 10h4M17 14h4",
  clock: "M12 4a8 8 0 1 1 0 16 8 8 0 0 1 0-16M12 8v4l3 2",
  check: "M5 12.5l4.5 4.5L19 7.5",
  alert: "M12 4l9 16H3zM12 10v4M12 17v.5",
  stop: "M12 4a8 8 0 1 1 0 16 8 8 0 0 1 0-16M12 8v5M12 16v.5",
  lock: "M6 11h12v9H6zM9 11V8a3 3 0 0 1 6 0v3",
  dot: "M12 8a4 4 0 1 1 0 8 4 4 0 0 1 0-8",
  file: "M6 3h8l4 4v14H6zM14 3v4h4",
  arrow: "M9 6l6 6-6 6",
  sun: "M12 8a4 4 0 1 1 0 8 4 4 0 0 1 0-8M12 2v2M12 20v2M2 12h2M20 12h2M5 5l1.5 1.5M17.5 17.5L19 19M5 19l1.5-1.5M17.5 6.5L19 5",
};
const icon = (name, cls = "") =>
  svg("svg", { class: `icon ${cls}`, viewBox: "0 0 24 24", fill: name === "dot" ? "currentColor" : "none", stroke: "currentColor", "stroke-width": 2, "stroke-linecap": "round", "stroke-linejoin": "round", "aria-hidden": "true" }, svg("path", { d: PATHS[name] }));

function h(tag, attrs, ...children) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (v == null || v === false) continue;
    if (k.startsWith("on")) el.addEventListener(k.slice(2), v);
    else if (k in el && k !== "list" && k !== "form") el[k] = v;
    else el.setAttribute(k, v === true ? "" : v);
  }
  el.append(...children.flat(9).filter((c) => c != null && c !== false && c !== ""));
  return el;
}
const badge = (cls, name, text) => h("span", { className: `badge ${cls}` }, icon(name), text);
const when = (iso) => (iso ? new Date(iso).toLocaleString([], { dateStyle: "medium", timeStyle: "short" }) : "never");
const day = (iso) => new Date(iso).toLocaleDateString([], { dateStyle: "medium" });

// The access key comes in the link's fragment, which is never sent, and is kept on this device.
const given = new URLSearchParams(location.hash.slice(1)).get("key");
if (given) {
  localStorage.setItem("key", given);
  history.replaceState(null, "", location.pathname);
}
async function api(path, body) {
  const headers = { "X-VT-Dash": "1" };
  const key = localStorage.getItem("key");
  if (key) headers["X-VT-Key"] = key;
  if (body !== undefined) headers["Content-Type"] = "application/json";
  let r;
  try {
    r = await fetch(`/api/${path}`, { method: body === undefined ? "GET" : "POST", headers, body: body === undefined ? undefined : JSON.stringify(body) });
  } catch {
    throw new Error("The dashboard program is not answering.");
  }
  const data = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(data.error || `The dashboard answered ${r.status}.`);
  return data;
}

const S = {
  overview: null, page: null, live: { connection: null, revisions: {} },
  vehicle: localStorage.getItem("vehicle"), tab: "dash",
  find: "", show: "featured", open: new Set(), range: "all", trend: 12, trail: new Map(), lost: false,
};
const TABS = [["dash", "Dashboard", "gauge"], ["settings", "Settings", "sliders"], ["modules", "Modules", "chip"], ["changes", "Changes", "clock"]];

// Readings arrive metric, as the vehicle sends them.
const miles = (km) => km / 1.609344;
const PID = {
  4: { name: "Engine load", unit: "%" },
  5: { name: "Coolant", unit: "°F", to: (c) => c * 1.8 + 32, gauge: { min: 0, max: 280 }, bad: (v) => (v >= 245 ? "critical" : v >= 230 ? "warning" : "") },
  11: { name: "Manifold pressure", unit: "psi", to: (k) => k * 0.1450377, digits: 1 },
  12: { name: "Engine speed", unit: "rpm", gauge: { min: 0, max: 7000 } },
  13: { name: "Speed", unit: "mph", to: miles, gauge: { min: 0, max: 120 } },
  14: { name: "Ignition timing", unit: "°", digits: 1 },
  15: { name: "Intake air", unit: "°F", to: (c) => c * 1.8 + 32 },
  16: { name: "Air flow", unit: "g/s", digits: 1 },
  17: { name: "Throttle", unit: "%" },
  31: { name: "Running for", unit: "min", to: (s) => s / 60 },
  33: { name: "Driven with check engine on", unit: "mi", to: miles },
  47: { name: "Fuel", unit: "%", gauge: { min: 0, max: 100 }, bad: (v) => (v < 12 ? "warning" : "") },
  49: { name: "Driven since codes cleared", unit: "mi", to: miles },
  51: { name: "Outside air pressure", unit: "psi", to: (k) => k * 0.1450377, digits: 1 },
  66: { name: "Voltage at the engine computer", unit: "V", digits: 2 },
  70: { name: "Outside air", unit: "°F", to: (c) => c * 1.8 + 32 },
  92: { name: "Engine oil", unit: "°F", to: (c) => c * 1.8 + 32 },
  166: { name: "Odometer", unit: "mi", to: miles },
};
const shown = (pid, raw) => {
  const p = PID[pid], v = p.to ? p.to(raw) : raw;
  return { v, text: v.toLocaleString([], { minimumFractionDigits: p.digits || 0, maximumFractionDigits: p.digits || 0 }) };
};

// The connection, when it is to the vehicle on the page.
const mine = () => (S.live.connection?.vehicle === S.vehicle ? S.live.connection : null);
const isLive = () => mine()?.phase === "live";

function battery(volts, running, live) {
  if (volts == null) return null;
  // Above 13.2 V something is charging it, whether or not the engine is known to run.
  if (running || volts >= 13.2) {
    const charge = volts > 15.1 ? ["serious", "alert", "Charging too high", "Above 15.1 V can harm the battery. Have the alternator's regulator checked."]
      : volts >= 13.2 ? ["good", "check", "Charging", "This is the alternator's voltage, not the battery's own."]
      : ["warning", "alert", "Charging is weak", "With the engine running it should be above 13.2 V."];
    const how = "To judge the battery, take a reading with the engine off after the vehicle has stood for a few hours.";
    return { status: charge[0], icon: charge[1], title: charge[2], text: `${charge[3]} ${how}` };
  }
  const rest = volts >= 12.6 ? ["good", "check", "Full"]
    : volts >= 12.4 ? ["good", "check", "Good, about three quarters"]
    : volts >= 12.2 ? ["warning", "alert", "Low, about half"]
    : volts >= 11.8 ? ["serious", "alert", "Very low, about a quarter"]
    : ["critical", "stop", "Flat"];
  return { status: rest[0], icon: rest[1], title: rest[2],
    text: `For a battery at rest. ${live ? "With" : "If"} the ignition ${live ? "on" : "was on"}, the true figure is a little higher. A weak battery can still rest at 12.6 V, so a load test decides.` };
}

let updaters = [];

function dashboard() {
  const p = S.page, cells = [];
  // Battery
  const g = gauge({ min: 11, max: 16, unit: "volts", label: "Battery voltage", marks: [12.4, 13.2] });
  const verdict = h("p", { className: "verdict" }), text = h("p", { className: "muted" }), source = h("span");
  const last = p.volts[p.volts.length - 1];
  updaters.push(() => {
    const c = mine(), live = isLive() && c.volts != null;
    const volts = live ? c.volts : last?.volts;
    const running = live ? c.engine_computer && c.values[12]?.[0] > 0 : last?.running;
    const b = battery(volts, running, live);
    g.set(volts, volts?.toFixed(2), b?.status);
    verdict.replaceChildren(...(b ? [icon(b.icon, b.status), b.title] : ["No reading yet"]));
    text.textContent = b ? b.text : "Connect to read it.";
    source.replaceChildren(live ? badge(c.simulated ? "sim" : "live", "dot", c.simulated ? "Simulated" : "Live") : badge("", "file", last ? `Read ${when(last.at)}` : "Not read"));
  });
  cells.push(h("section", { className: "card half" }, h("header", {}, h("h2", {}, "Battery"), source),
    h("div", { className: "battery" }, g.root, h("div", {}, verdict, text))));
  // Voltage history
  const box = h("div", { className: "chart" });
  const RANGES = { all: ["All readings", Infinity], month: ["Last 30 days", 30 * 86400e3], day: ["Last 24 hours", 86400e3], hour: ["Last hour", 3600e3] };
  const points = () => {
    const all = p.volts.map((v) => ({ t: Date.parse(v.at), v: v.volts, more: v.running == null ? "" : v.running ? "engine running" : "engine off" }));
    for (const s of S.trail.get("volts") || []) if (isLive() && s.t > (all.at(-1)?.t || 0)) all.push(s);
    const from = (all.at(-1)?.t || 0) - RANGES[S.range][1];
    return all.filter((x) => x.t >= from);
  };
  const table = h("div", { className: "scroll" });
  const draw = () => {
    if (box.dataset.hover) return;
    const pts = points();
    lineChart(box, { points: pts, unit: "V", digits: 2, gap: 2 * 3600e3, floor: 12, ceil: 14.6, label: "Battery voltage over time", dots: !isLive(),
      refs: [{ v: 12.4, name: "Healthy at rest, above" }, { v: 13.2, name: "Charging, above" }] });
  };
  const fillTable = () => table.replaceChildren(h("table", {}, h("thead", {}, h("tr", {}, h("th", {}, "Read"), h("th", {}, "Volts"), h("th", {}, "Engine"))),
    h("tbody", {}, points().slice(-200).reverse().map((x) => h("tr", {}, h("td", {}, new Date(x.t).toLocaleString()), h("td", { className: "num" }, x.v.toFixed(2)), h("td", {}, x.more || "not recorded"))))));
  updaters.push(draw);
  cells.push(h("section", { className: "card half" }, h("div", { className: "head" }, h("h2", {}, "Voltage history"),
    h("select", { ariaLabel: "Time range", onchange: (e) => { S.range = e.target.value; draw(); fillTable(); } }, Object.entries(RANGES).map(([k, [n]]) => h("option", { value: k, selected: k === S.range }, n)))),
    box, h("details", { className: "asides small muted", ontoggle: fillTable }, h("summary", {}, "Show as a table"), table)));
  const glance = cells.length;
  // Live values
  const supported = p.supported_pids.filter((n) => PID[n]);
  const lastLive = p.last_live && Object.fromEntries(p.last_live.values);
  const valueOf = (n) => (isLive() && mine().values[n] ? mine().values[n][0] : lastLive?.[n]);
  const gauges = supported.filter((n) => PID[n].gauge), rest = supported.filter((n) => !PID[n].gauge);
  const from = h("span");
  updaters.push(() => from.replaceChildren(isLive()
    ? (mine().engine_computer ? badge(mine().simulated ? "sim" : "live", "dot", mine().simulated ? "Simulated" : "Live") : badge("warning", "alert", "Engine computer silent: ignition off?"))
    : lastLive ? badge("", "file", `Last seen ${when(p.last_live.at)}`) : badge("", "file", "Not in the saved reads")));
  const body = h("div");
  const never = !lastLive && !isLive();
  if (!supported.length) body.append(h("p", { className: "muted" }, "Connect once, and the values this vehicle offers show here."));
  else if (never) body.append(h("p", { className: "muted" }, `Connect to see them live: ${supported.map((n) => PID[n].name.replace(/^[A-Z](?=[a-z])/, (c) => c.toLowerCase())).join(", ")}.`));
  else {
    const order = [13, 12, 5, 47].filter((n) => gauges.includes(n));
    body.append(h("div", { className: "gauges" }, order.map((n) => {
      const d = PID[n], one = gauge({ ...d.gauge, unit: d.unit, label: d.name });
      updaters.push(() => { const raw = valueOf(n), s = raw == null ? null : shown(n, raw); one.set(s?.v ?? null, s?.text, s && d.bad ? d.bad(s.v) : ""); });
      return h("div", {}, one.root, h("span", { className: "small" }, d.name));
    })));
    if (rest.length) body.append(h("div", { className: "tiles" }, rest.map((n) => {
      const b = h("b", { className: "num" });
      updaters.push(() => { const raw = valueOf(n); b.textContent = raw == null ? "–" : `${shown(n, raw).text}${/^[%°]$/.test(PID[n].unit) ? "" : " "}${PID[n].unit}`; });
      return h("div", { className: "tile" }, h("span", {}, PID[n].name), b);
    })));
  }
  cells.push(h("section", { className: "card" }, h("header", {}, h("h2", {}, "Engine and driving"), from), body));
  // Trend, while connected
  if (supported.length) {
    if (!supported.includes(S.trend)) S.trend = supported[0];
    const trendBox = h("div", { className: "chart" });
    const drawTrend = () => {
      if (trendBox.dataset.hover) return;
      const pts = (S.trail.get(S.trend) || []).map((s) => ({ t: s.t, v: shown(S.trend, s.v).v }));
      lineChart(trendBox, { points: pts, unit: PID[S.trend].unit, digits: PID[S.trend].digits || 0, floor: PID[S.trend].gauge?.min, dots: false, label: `${PID[S.trend].name} over the last minutes` });
    };
    const card = h("section", { className: "card" }, h("div", { className: "head" }, h("h2", {}, "Last five minutes"),
      h("select", { ariaLabel: "Value to chart", onchange: (e) => { S.trend = +e.target.value; drawTrend(); } }, supported.map((n) => h("option", { value: n, selected: n === S.trend }, PID[n].name)))), trendBox);
    updaters.push(() => { card.hidden = !isLive(); if (isLive()) drawTrend(); });
    cells.push(card);
  }
  // At a glance
  const codes = p.modules.flatMap((m) => (m.codes?.stored || []).map((c) => ({ ...c, module: m })));
  const failing = codes.filter((c) => c.failing_now).length;
  const changed = p.settings.filter((s) => s.changed).length;
  const go = (tab, set) => () => { Object.assign(S, set || {}); goTab(tab); };
  const tile = (name, value, sub, click, status) => h("button", { type: "button", className: "tile", onclick: click }, h("span", {}, name), h("b", {}, status, status && " ", value), h("span", {}, sub));
  cells.splice(glance, 0, h("section", { className: "card" }, h("header", {}, h("h2", {}, "At a glance")), h("div", { className: "tiles" },
    tile("Trouble codes", codes.length, codes.length ? `${failing} failing when read` : "none stored", go("modules"), codes.length ? icon("alert", failing ? "serious" : "warning") : icon("check", "good")),
    tile("Modules answering", p.modules.length, p.silent.length ? `${p.silent.length} others never answered` : "all of the known ones", go("modules")),
    p.settings.some((s) => s.factory_text) && tile("Changed since the factory", changed, "settings", go("settings", { show: "changed", find: "" })),
    p.settings.filter((s) => ["tire-size", "auto-stop-start", "bambi-mode"].includes(s.id)).map((s) =>
      h("button", { type: "button", className: "tile", onclick: go("settings", { show: "featured", find: "" }) }, h("span", {}, s.title), h("b", { className: "text" }, s.current_text.split(":")[0]), h("span", {}, `read ${day(s.read_at)}`))))));
  // Saved reads
  if (p.reads.length) cells.push(h("section", { className: "card" }, h("header", {}, h("h2", {}, "Saved reads")), h("div", { className: "scroll" }, h("table", {},
    h("thead", {}, h("tr", {}, ["Taken", "Modules", "Battery", ""].map((t) => h("th", {}, t)))),
    h("tbody", {}, [...p.reads].reverse().map((r) => h("tr", {}, h("td", {}, when(r.at)), h("td", { className: "num" }, r.modules), h("td", { className: "num" }, r.volts ? `${r.volts.toFixed(2)} V` : "–"),
      h("td", { className: "muted" }, [r.stopped_early && "stopped early", !r.confirmed && "names no VIN"].filter(Boolean).join(", ")))))))));
  return h("div", { className: "grid" }, cells);
}

// Settings
function control(s) {
  const ask = (key, undo) => plan({ vehicle: S.vehicle, setting: s.id, choice: String(key) }, "plan", undo);
  const known = s.choices.some((c) => c.key === s.current);
  if (s.kind === "toggle" && (known || !s.writable)) {
    const state = known ? String(s.current === "on") : "mixed";
    const b = h("button", { type: "button", className: "toggle", role: "switch", "aria-checked": state, ariaLabel: s.title, disabled: !s.writable, onclick: () => ask(s.current === "on" ? "off" : "on") },
      h("span", {}, s.current_text), h("i"));
    return known ? b : [b, h("p", { className: "options" }, `Options: ${s.choices.map((c) => c.label).join(", ")}`)];
  }
  if (s.kind === "toggle" || s.kind === "select") {
    const sel = h("select", { ariaLabel: s.title, disabled: !s.writable, onchange: (e) => ask(e.target.value, () => { e.target.value = known ? s.current : ""; }) },
      !known && h("option", { value: "", selected: true, disabled: true }, s.current_text), s.choices.map((c) => h("option", { value: c.key, selected: c.key === s.current }, c.label)));
    return s.read_at ? sel : [sel, h("p", { className: "options" }, `Options: ${s.choices.map((c) => c.label).join(", ")}`)];
  }
  if (s.kind === "number") {
    const input = h("input", { type: "number", inputMode: "numeric", min: s.number.min, max: s.number.max, step: 1, value: s.current ?? "", disabled: !s.writable, ariaLabel: `${s.title}, ${s.number.unit}` });
    const set = h("button", { type: "submit", disabled: !s.writable }, "Set");
    return h("form", { className: "control", onsubmit: (e) => { e.preventDefault(); if (input.value) ask(input.value, () => { input.value = s.current ?? ""; }); } }, s.current == null && h("span", { className: "options" }, s.current_text), input, h("span", {}, s.number.unit), set);
  }
  return h("b", { className: "num" }, s.current_text);
}

function settingRow(s) {
  return h("div", { className: "setting", id: `set-${s.id}` },
    h("div", {}, h("h3", {}, s.title), h("p", { className: "muted small" }, s.description)),
    h("div", { className: "control" }, control(s)),
    h("p", { className: "foot" },
      s.changed && h("span", { className: "changed" }, `Factory: ${s.factory_text}`),
      s.note && h("span", {}, s.note),
      s.reason && !s.open && h("span", {}, icon("lock"), " ", s.reason),
      s.untried && h("span", {}, "Not changed on a real truck from here yet"),
      h("span", {}, [s.module, s.module_id && s.place, s.read_at && (isLive() ? null : `read ${when(s.read_at)}`)].filter(Boolean).join(" · "))));
}

function settings() {
  const p = S.page, root = h("div");
  if (p.settings_note) root.append(h("div", { className: "note" }, icon("lock"), h("p", {}, p.settings_note)));
  else if (!p.settings.some((s) => s.writable)) root.append(h("div", { className: "note" }, icon("lock"), h("div", {},
    h("p", {}, p.settings.some((s) => s.open) ? "Connect to the vehicle to change a setting." : "Nothing here can be changed."),
    !isLive() && h("p", { className: "asides" }, h("button", { type: "button", onclick: () => connect(true) }, "Try on the simulated vehicle")))));
  if (!p.settings.length) return root;
  const counts = { featured: p.settings.filter((s) => s.featured != null), changed: p.settings.filter((s) => s.changed), all: p.settings };
  if (!counts[S.show]?.length) S.show = "featured";
  const list = h("div");
  const draw = () => {
    const words = S.find.toLowerCase().split(/\s+/).filter(Boolean);
    let set = words.length ? p.settings : counts[S.show];
    if (words.length) set = set.filter((s) => { const t = `${s.title} ${s.description} ${s.category} ${s.module} ${s.module_id} ${s.current_text}`.toLowerCase(); return words.every((w) => t.includes(w)); });
    const groups = new Map();
    for (const s of set) groups.set(s.category, [...(groups.get(s.category) || []), s]);
    if (!words.length && S.show === "featured") set = [...set].sort((a, b) => a.featured - b.featured);
    const flat = S.show !== "all" || words.length;
    if (!words.length && S.show === "featured") list.replaceChildren(h("section", { className: "group" }, set.map(settingRow)));
    else list.replaceChildren(...(set.length ? [] : [h("p", { className: "muted" }, "Nothing matches.")]), ...[...groups].sort(([a], [b]) => (a === "Everything else") - (b === "Everything else") || a.localeCompare(b)).map(([name, items]) => {
      const open = flat ? set.length <= 60 || S.open.has(name) : S.open.has(name);
      const d = h("details", { className: "group", open }, h("summary", {}, icon("arrow"), h("span", {}, name), h("small", { className: "muted num" }, items.length)));
      const fill = () => { if (d.open && d.children.length === 1) d.append(...items.map(settingRow)); };
      d.addEventListener("toggle", () => { fill(); d.open ? S.open.add(name) : S.open.delete(name); });
      fill();
      return d;
    }));
    chips.replaceChildren(...[["featured", "Most used"], ["changed", "Changed"], ["all", "All"]].filter(([k]) => counts[k].length).map(([k, n]) =>
      h("button", { type: "button", "aria-pressed": String(!words.length && S.show === k), onclick: () => { S.show = k; S.find = search.value = ""; draw(); } }, `${n} (${counts[k].length})`)));
  };
  const chips = h("div", { className: "chips" });
  const search = h("input", { type: "search", placeholder: "Search every setting", ariaLabel: "Search every setting", value: S.find, oninput: (e) => { S.find = e.target.value; draw(); } });
  draw();
  root.append(h("div", { className: "tools" }, search, chips), list);
  return root;
}

// Modules and codes
function codeStatus(c) {
  return c.failing_now ? badge("serious", "alert", "Failing when read") : c.confirmed ? badge("warning", "alert", "Stored") : badge("", "clock", "Pending");
}
function modules() {
  const p = S.page, cells = [];
  const codes = p.modules.flatMap((m) => (m.codes?.stored || []).map((c) => ({ ...c, m })));
  codes.sort((a, b) => b.failing_now - a.failing_now);
  cells.push(h("section", { className: "card" }, h("header", {}, h("h2", {}, "Trouble codes"), h("span", { className: "muted small" }, `${codes.length} stored`)),
    codes.length ? h("ul", { className: "codes" }, codes.map((c) => h("li", {}, h("div", { className: "rowline" }, h("h3", {}, h("code", {}, c.code), ` ${c.m.title}`), codeStatus(c)),
      h("p", {}, c.meaning || "No description of this code is known here."), h("p", { className: "muted small" }, `Read ${when(c.m.codes.at)}`))))
      : h("p", { className: "verdict" }, icon("check", "good"), "No module has a code stored.")));
  const buses = new Map();
  for (const m of p.modules) buses.set(m.bus || "Bus not known", [...(buses.get(m.bus || "Bus not known") || []), m]);
  cells.push(h("section", { className: "card" }, h("header", {}, h("h2", {}, "Modules"), h("span", { className: "muted small" }, `${p.modules.length} answered`)),
    [...buses].map(([bus, list]) => h("div", { className: "bus" }, h("h3", {}, bus), h("div", { className: "mods" }, list.map((m) => {
      const n = m.codes?.stored.length;
      return h("button", { type: "button", className: "mod", onclick: () => moduleDialog(m) }, h("b", {}, m.title), h("span", {}, [m.name, m.request].filter(Boolean).join(" · ")),
        n ? badge(m.codes.stored.some((c) => c.failing_now) ? "serious" : "warning", "alert", `${n} code${n > 1 ? "s" : ""}`) : m.codes ? badge("good", "check", "No codes") : badge("", "file", "Codes not read"));
    })))),
    p.silent.length ? h("details", { className: "asides" }, h("summary", {}, `${p.silent.length} known modules never answered`),
      h("p", { className: "muted small asides" }, "They are not fitted, or sleep, or sit on a bus the adapter does not reach."),
      h("p", { className: "small asides" }, p.silent.map((m) => `${m.title} (${m.request})`).join(", "))) : ""));
  return h("div", { className: "grid" }, cells);
}
function moduleDialog(m) {
  const rows = [["Name", m.name], ["Address", m.request], ["Bus", m.bus], ["Last read", when(m.read_at)], ...m.ids, ["Settings blocks", m.blocks || null],
    ["Codes it can report", m.codes?.supported], ["Codes stored", m.codes?.stored.map((c) => c.code).join(", ") || (m.codes ? "none" : "not read")]];
  dialog(h("h2", {}, m.title), h("table", {}, h("tbody", {}, rows.filter(([, v]) => v != null && v !== "").map(([k, v]) => h("tr", {}, h("th", {}, k), h("td", {}, v))))),
    h("div", { className: "buttons" }, h("button", { type: "button", onclick: closeDialog }, "Close")));
}

// Changes
const STATUS = {
  verified: ["good", "check", "Written and read back"], unchanged: ["", "stop", "Not changed"], mismatch: ["critical", "alert", "Holds something else"],
  unknown: ["warning", "alert", "Not known"], writing: ["", "clock", "Writing"],
};
const canRestore = (c) => !c.restored_by && (c.status === "mismatch" || (c.status === "verified" && !c.restores));
function changes() {
  const list = S.page.changes;
  if (!list.length) return h("section", { className: "card" }, h("header", {}, h("h2", {}, "Changes")), h("p", { className: "muted" }, "Nothing has been changed on this vehicle from here. Each change is listed with its original value, and can be put back."));
  return h("section", { className: "card" }, h("header", {}, h("h2", {}, "Changes")), h("ul", { className: "changes" }, list.map((c) => h("li", {},
    h("div", { className: "rowline" }, h("h3", {}, c.restores ? `${c.title}, put back` : c.title), badge(...STATUS[c.status])),
    h("p", {}, `${c.old_label} → ${c.new_label}`), h("p", { className: "muted small" }, `${when(c.at)} · ${c.module}. ${c.detail}`),
    c.restored_by ? h("p", { className: "muted small" }, "The original has been put back.") : canRestore(c) && h("p", { className: "asides" },
      h("button", { type: "button", disabled: !isLive(), onclick: () => plan({ vehicle: S.vehicle, change: c.id }, "restore") }, "Restore the original"), !isLive() && h("span", { className: "muted small" }, " Connect first."))))));
}

// Dialogs
function dialog(...content) {
  const d = $("dialog");
  d.replaceChildren(...content.flat().filter(Boolean));
  if (!d.open) d.showModal();
}
const closeDialog = () => $("dialog").close();
let onClose = null;
let writing = false;
$("dialog").addEventListener("cancel", (e) => { if (writing) e.preventDefault(); });
$("dialog").addEventListener("close", () => { const f = onClose; onClose = null; f?.(); });
$("dialog").addEventListener("click", (e) => { if (e.target === $("dialog") && !writing && !$("dialog").querySelector("input")) closeDialog(); });

async function plan(body, path, undo) {
  let q;
  try { q = await api(path, body); } catch (e) { undo?.(); return toast(e.message); }
  onClose = undo;
  dialog(h("h2", {}, q.restores ? `Restore ${q.title}?` : `Change ${q.title}?`),
    h("div", { className: "swap" }, h("div", {}, h("span", {}, "Now"), h("b", {}, q.old)), icon("arrow"), h("div", {}, h("span", {}, "New"), h("b", {}, q.new))),
    q.notes.map((n) => h("p", {}, icon("alert", "warning"), " ", n)),
    h("p", { className: "muted small" }, `${q.module}. The vehicle must be parked with the ignition on. The original is saved first, and the value is read back afterwards.`),
    h("details", { className: "small" }, h("summary", {}, `What is written (${q.bytes_changed} byte${q.bytes_changed === 1 ? " changes" : "s change"})`), h("div", { className: "bytes" }, h("code", {}, q.lines.map((l) => `${l.before}  now\n${l.after}  new`).join("\n")))),
    q.simulated && h("p", {}, badge("sim", "dot", "Simulated vehicle: the real one is not touched")),
    h("div", { className: "buttons" }, h("button", { type: "button", onclick: closeDialog, autofocus: true }, "Cancel"),
      h("button", { type: "button", className: "primary", onclick: () => confirmed(q) }, q.restores ? "Restore" : "Write it")));
}
async function confirmed(q) {
  writing = true;
  const step = h("p", { className: "busy" }, "Starting");
  dialog(h("h2", {}, q.title), step, h("p", { className: "muted small" }, "Keep the ignition on and the adapter plugged in."));
  let result, sent = false;
  try {
    await api("write", { plan: q.id });
    sent = true;
    for (;;) {
      const c = (await poll()) || {};
      if (c.outcome && !c.job) { result = c.outcome; break; }
      if (c.phase !== "live") { result = c.outcome || { ok: false, text: c.detail || "The connection was lost." }; break; }
      step.textContent = c.job?.detail || "Working";
      await sleep(150);
    }
  } catch (e) { result = { ok: false, lost: sent, text: sent ? "The dashboard stopped answering during the write, so it is not known whether it arrived. Once it answers, connect again and look under Changes." : e.message }; }
  writing = false;
  onClose = null;
  await loadPage().catch(() => {});
  const change = S.page.changes.find((c) => c.id === result.change);
  dialog(h("h2", {}, q.title), h("p", { className: "verdict" }, icon(result.ok ? "check" : "alert", result.ok ? "good" : "serious"), result.ok ? `Now ${q.new}` : result.lost || change?.status === "unknown" ? "Not known yet" : "Not changed as asked"),
    h("p", {}, result.text), h("div", { className: "buttons" },
      change && canRestore(change) && isLive() && h("button", { type: "button", onclick: () => { onClose = null; plan({ vehicle: S.vehicle, change: change.id }, "restore"); } }, "Restore the original"),
      h("button", { type: "button", className: "primary", onclick: closeDialog }, "Done")));
}

const FAULTS = { none: "Nothing wrong", moving: "The vehicle is moving", "ignition-off": "The ignition is off", "no-session": "The module does not open the session a write needs", "wrong-key": "The module does not take the unlock key", refuse: "The module refuses the write", ignored: "The write is accepted but not kept", garbled: "Something else is stored", "garbled-beside": "Another part of the block changes too", "no-flow-control": "The module does not let a long message through", "frame-lost": "Part of the message is lost on the way", "out-of-order": "The message arrives out of order", "no-room": "The module has no room for the message", slow: "The module is slow to store it", "drop-before": "The connection drops before the write", "drop-midway": "The connection drops in the middle of the write", "drop-after": "The connection drops after the write", "late-answer": "The answer to the write comes late", "no-read-back": "The module does not answer the read-back", "changed-elsewhere": "The value changed in the meantime" };

function connectDialog() {
  const c = S.live.connection;
  if (c && ["live", "connecting"].includes(c.phase)) {
    const act = (path, body) => async () => { try { await api(path, body ?? {}); closeDialog(); await poll(); await loadPage(); } catch (e) { toast(e.message); } };
    return dialog(h("h2", {}, c.simulated ? "Simulated vehicle" : "Connected"), h("p", { className: "muted" }, `${title(c.vehicle)}${c.adapter ? `, through ${c.adapter}` : ""}. ${c.detail}.`),
      c.phase === "live" && h("p", {}, h("button", { type: "button", disabled: !!c.job, onclick: act("read") }, "Read everything"), h("span", { className: "muted small" }, " Every module, its settings and codes. A minute or two on a real vehicle.")),
      c.simulated && h("label", {}, "Pretend that ", h("select", { onchange: (e) => api("fault", { fault: e.target.value }).then(poll).catch((x) => toast(x.message)) }, Object.entries(FAULTS).map(([k, n]) => h("option", { value: k, selected: k === c.fault }, n)))),
      h("div", { className: "buttons" }, h("button", { type: "button", onclick: act("disconnect") }, "Disconnect"), h("button", { type: "button", className: "primary", onclick: closeDialog }, "Close")));
  }
  const input = h("input", { type: "text", value: localStorage.getItem("adapter") || S.overview.adapter || "", placeholder: "relay:host/session or tcp:host:port", ariaLabel: "Adapter address", autocapitalize: "none", spellcheck: false });
  dialog(h("h2", {}, `Connect to the ${title(S.vehicle)}`),
    h("form", { onsubmit: (e) => { e.preventDefault(); localStorage.setItem("adapter", input.value.trim()); connect(false, input.value.trim()); } },
      h("label", {}, "Adapter", input), h("p", { className: "muted small asides" }, "Plug it in and turn the ignition on. Connecting only reads."),
      h("div", { className: "buttons asides" }, h("button", { type: "button", onclick: closeDialog }, "Cancel"), h("button", { type: "submit", className: "primary" }, "Connect"))),
    h("hr"), h("p", {}, h("button", { type: "button", onclick: () => connect(true) }, "Use the simulated vehicle")),
    h("p", { className: "muted small" }, "A copy of the last saved read, kept in this program. The same settings can be changed there, and the real vehicle is not touched."));
}
async function connect(simulated, address) {
  try {
    await api("connect", { vehicle: S.vehicle, simulated, address });
    closeDialog();
    S.trail.clear();
    await poll();
  } catch (e) { toast(e.message); }
}

let toastTimer;
function toast(text) {
  const t = $("toast");
  t.textContent = text; t.hidden = false;
  // A dialog is above everything, so the message goes inside it.
  ($("dialog").open ? $("dialog") : document.body).append(t);
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { t.hidden = true; document.body.append(t); }, 6000);
}
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const title = (id) => S.overview.vehicles.find((v) => v.id === id)?.title || id;

// The frame around the pages
function frame() {
  $("picker").replaceChildren(...S.overview.vehicles.map((v) => h("button", { type: "button", role: "tab", "aria-selected": String(v.id === S.vehicle), onclick: () => pick(v.id) }, h("b", {}, v.title), h("span", { className: "muted small" }, v.vin ? `VIN ${v.vin}` : v.subtitle))));
  $("tabs").replaceChildren(...TABS.map(([id, name, i]) => h("button", { type: "button", "aria-current": id === S.tab ? "page" : null, onclick: () => goTab(id) }, icon(i), name)));
}
function status() {
  const c = S.live.connection, other = c && c.vehicle !== S.vehicle;
  const st = S.lost ? ["critical", "alert", "Dashboard not answering"]
    : !c || c.phase === "closed" ? ["", "file", "Saved data"]
    : other ? ["", "dot", `Connected to the ${title(c.vehicle)}`]
    : ["connecting", "closing"].includes(c.phase) ? ["", "clock", c.detail] : c.phase === "lost" ? ["critical", "alert", "Connection lost"]
    : c.job ? ["live", "clock", c.job.detail] : c.simulated ? ["sim", "dot", "Simulated"] : ["live", "dot", "Live"];
  const key = st.join();
  if ($("state").dataset.key !== key) { $("state").dataset.key = key; $("state").replaceChildren(badge(...st)); }
  const up = c && ["live", "connecting"].includes(c.phase);
  $("connect").textContent = up ? "Connection" : "Connect";
  $("connect").classList.toggle("primary", !up);
  const b = $("banner"), text = c?.phase === "lost" && !other ? c.detail : up && c.simulated && !other ? "Simulated vehicle. Nothing here reaches the real one." : "";
  if (b.dataset.text !== text) {
    b.dataset.text = text; b.hidden = !text;
    b.replaceChildren(h("p", {}, text), c?.phase === "lost" ? h("button", { type: "button", onclick: () => connect(c.simulated, localStorage.getItem("adapter")) }, "Connect again") : h("button", { type: "button", onclick: connectDialog }, "Options"));
  }
}
function draw() {
  updaters = [];
  const at = scrollY, focused = document.activeElement?.closest?.(".setting")?.id;
  $("main").replaceChildren({ dash: dashboard, settings, modules, changes }[S.tab]());
  updaters.forEach((f) => f());
  scrollTo(0, at);
  if (focused) $(focused)?.querySelector("button, select, input")?.focus({ preventScroll: true });
}
function goTab(id) { S.tab = id; frame(); draw(); scrollTo(0, 0); }
async function pick(id) {
  S.vehicle = id; localStorage.setItem("vehicle", id); S.trail.clear(); S.open.clear(); S.find = "";
  frame(); status(); await loadPage();
}

let shownAs = "", wasLive = false;
const stamp = () => { const c = mine(); return [S.vehicle, S.live.revisions[S.vehicle], c?.phase === "live", c?.simulated && c.phase !== "closed"].join(); };
async function loadPage() {
  const id = S.vehicle, as = stamp();
  const page = await api(`vehicle/${encodeURIComponent(id)}`);
  if (id !== S.vehicle) return;
  // While live the last hour is what moves; the whole history is for looking back.
  if (isLive() !== wasLive) { wasLive = isLive(); S.range = wasLive ? "hour" : "all"; }
  S.page = page; shownAs = as;
  draw();
}
function remember(c) {
  if (c?.phase !== "live") return;
  const add = (k, v, at) => {
    const list = S.trail.get(k) || [], t = Date.parse(at);
    // Times come in whole seconds, so the later reading of one second replaces the earlier.
    if (list.at(-1)?.t === t) list[list.length - 1].v = v; else list.push({ t, v });
    while (list.length && t - list[0].t > 300e3) list.shift();
    S.trail.set(k, list);
  };
  for (const [pid, [v, at]] of Object.entries(c.values)) if (PID[pid]) add(+pid, v, at);
  if (c.volts != null) add("volts", c.volts, c.volts_at);
}
let polling = null;
function poll() {
  polling ??= (async () => {
    try { S.live = await api("live"); S.lost = false; } catch (e) { S.lost = true; status(); throw e; } finally { polling = null; }
    remember(mine());
    status();
    if (!writing && stamp() !== shownAs && S.page) await loadPage(); else updaters.forEach((f) => f());
    return mine();
  })();
  return polling;
}
async function run() {
  for (;;) {
    if (!document.hidden && !writing) {
      const before = S.live.connection?.outcome;
      await poll().catch(() => {});
      const o = S.live.connection?.outcome;
      if (!before && o && !o.change && !writing && !$("dialog").open) toast(o.text);
    }
    await sleep(["live", "connecting", "closing"].includes(S.live.connection?.phase) ? 700 : 2500);
  }
}

function theme(name) {
  document.documentElement.dataset.theme = name;
  document.querySelector("meta[name=theme-color]").content = name === "dark" ? "#111111" : "#f3f3f3";
  $("theme").replaceChildren(icon("sun"));
}
theme(localStorage.getItem("theme") || "dark");
$("theme").addEventListener("click", () => { const t = document.documentElement.dataset.theme === "dark" ? "light" : "dark"; localStorage.setItem("theme", t); theme(t); });
$("connect").addEventListener("click", connectDialog);
let resizing;
addEventListener("resize", () => { clearTimeout(resizing); resizing = setTimeout(() => S.page && S.tab === "dash" && updaters.forEach((f) => f()), 150); });

(async () => {
  try {
    S.overview = await api("overview");
    if (!S.overview.vehicles.some((v) => v.id === S.vehicle)) S.vehicle = S.overview.vehicles[0].id;
    frame();
    S.live = await api("live");
    status();
    await loadPage();
    run();
  } catch (e) {
    $("main").replaceChildren(h("section", { className: "card" }, h("h2", {}, "The dashboard could not load"), h("p", { className: "muted" }, e.message), h("p", { className: "asides" }, h("button", { type: "button", onclick: () => location.reload() }, "Try again"))));
  }
})();
