"use strict";
const $ = (id) => document.getElementById(id);
let tv = null; // último estado recibido de la TV
let ws;

/** Crea un elemento. El texto nunca se interpreta como HTML. */
function el(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children.filter((c) => c != null));
  return node;
}

function icon(path) {
  if (!path) return null;
  const ns = "http://www.w3.org/2000/svg";
  const node = document.createElementNS(ns, "svg");
  node.setAttribute("viewBox", "0 0 24 24");
  const p = document.createElementNS(ns, "path");
  p.setAttribute("d", path);
  node.append(p);
  return node;
}

const button = (text, onclick, props = {}) => el("button", { type: "button", onclick, ...props }, text);

let statusTimer;
function say(text) {
  $("status").textContent = text;
  clearTimeout(statusTimer);
  statusTimer = setTimeout(() => { $("status").textContent = ws?.readyState === 1 ? "Conectado" : "Reconectando…"; }, 4000);
}

async function api(path, method = "GET", body) {
  const options = { method };
  if (body instanceof Blob) options.body = body;
  else if (body) {
    options.body = JSON.stringify(body);
    options.headers = { "Content-Type": "application/json" };
  }
  const r = await fetch(path, options);
  if (!r.ok) {
    if (r.status === 507) throw new Error(path === "/show" ? "Caben 40 fotos a la vez" : "Ya hay 20 fotos; borra alguna");
    throw new Error((r.status === 422 && await r.text()) || "La TV no pudo hacerlo");
  }
  return r.headers.get("content-type")?.includes("json") ? r.json() : null;
}

/** Ejecuta una acción y muestra su error, si lo hay. */
const attempt = (action) => async (event) => {
  try { await action(event); } catch (e) {
    say(e instanceof TypeError ? "Sin conexión con la TV" : e.message);
  }
};

const send = (input) => ws?.readyState === 1 && ws.send(JSON.stringify(input));

/** Lo que se ve en la TV: con una escena puesta, los cambios de pantalla son para ella. */
const look = (home) => home.scenes.find((s) => s.id === home.scene) ?? home;

/** Los cambios van en fila para que dos toques seguidos no se pisen. */
let saving = Promise.resolve();
function edit(change) {
  const task = saving.then(async () => {
    const { home, profile } = await api("/api/state");
    change(home);
    await api(`/api/home?profile=${profile}`, "PUT", home);
    await refresh();
  });
  saving = task.catch(() => {});
  return task;
}

// ── Conexión ────────────────────────────────────────────────────────────────

function connect() {
  const socket = ws = new WebSocket(`ws://${location.host}/ws`);
  heard = Date.now();
  ws.onopen = () => { heard = Date.now(); say("Conectado"); refresh().catch(console.error); showPhoto(); };
  ws.onmessage = ({ data }) => { heard = Date.now(); if (data !== "pong") refresh().catch(console.error); };
  ws.onclose = () => { if (ws === socket) { say("Reconectando…"); setTimeout(connect, 1500); } };
}

/** Un Wi-Fi que se duerme deja la conexión muerta sin avisar: se pregunta y se abre otra. */
let heard = 0;
function check() {
  if (document.hidden) return;
  if (Date.now() - heard > 7000) {
    const old = ws;
    ws = null;
    old?.close();
    say("Reconectando…");
    connect();
  } else if (ws?.readyState === 1) ws.send("ping");
}
setInterval(check, 2500);
document.addEventListener("visibilitychange", check);

async function refresh() {
  tv = await api("/api/state");
  render();
  if (selected === "photos") await loadPhotos();
}

// ── Pestañas ────────────────────────────────────────────────────────────────

const LOAD = { screen: () => loadPresets(), nets: () => loadNetworks() };
for (const tab of document.querySelectorAll("[data-tab]"))
  tab.onclick = attempt(async () => {
    for (const other of document.querySelectorAll("[data-tab]")) {
      other.toggleAttribute("aria-current", other === tab);
      $(other.dataset.tab).hidden = other !== tab;
    }
    document.querySelector("h1").textContent = tab.textContent;
    scrollTo(0, 0);
    await LOAD[tab.dataset.tab]?.();
  });

// ── Control ─────────────────────────────────────────────────────────────────

const tick = () => navigator.vibrate?.(8);
for (const b of document.querySelectorAll("[data-c]")) b.onclick = () => { tick(); send(b.dataset.c); };
for (const b of document.querySelectorAll("[data-m]"))
  b.onclick = attempt(() => api("/api/media", "POST", { action: b.dataset.m }));
$("stop").onclick = attempt(() => api("/api/media", "DELETE"));

for (const b of document.querySelectorAll("[data-mode]"))
  b.onclick = () => {
    for (const other of document.querySelectorAll("[data-mode]")) {
      other.setAttribute("aria-pressed", other === b);
      $(other.dataset.mode).hidden = other !== b;
    }
  };

$("keyboard").onclick = (e) => {
  const form = $("type");
  form.hidden = !form.hidden;
  e.currentTarget.setAttribute("aria-expanded", !form.hidden);
  if (!form.hidden) form.text.focus();
};
$("type").onsubmit = (e) => {
  e.preventDefault();
  const input = e.target.text;
  if (input.value) send({ text: input.value });
  input.value = "";
};

/** En el inicio, deslizar cambia de app y tocar la abre; dentro de una app, mueve el puntero. */
{
  const track = $("track");
  const SWIPE = 45;
  const fingers = new Map();
  let travel = 0, start = 0, most = 0, dx = 0, dy = 0, frame = 0;
  const flush = () => {
    frame = 0;
    if (!tv?.open) {
      const [side, name] = Math.abs(dx) > Math.abs(dy) ? [dx, dx > 0 ? "right" : "left"] : [dy, dy > 0 ? "down" : "up"];
      if (Math.abs(side) < SWIPE) return;
      tick();
      send(name);
    } else if (most > 1) send({ scroll: -dy * 3 });
    else send({ move: [dx * 2, dy * 2] });
    dx = dy = 0;
  };
  track.onpointerdown = (e) => {
    // Si el teléfono perdió el final de un toque, el siguiente empieza de cero
    if (e.isPrimary) fingers.clear();
    track.setPointerCapture(e.pointerId);
    track.classList.add("touched");
    if (!fingers.size) { travel = most = dx = dy = 0; start = e.timeStamp; }
    fingers.set(e.pointerId, [e.clientX, e.clientY]);
    most = Math.max(most, fingers.size);
  };
  track.onpointermove = (e) => {
    const last = fingers.get(e.pointerId);
    if (!last) return;
    const mx = e.clientX - last[0], my = e.clientY - last[1];
    fingers.set(e.pointerId, [e.clientX, e.clientY]);
    travel += Math.abs(mx) + Math.abs(my);
    if (travel < 6) return;
    dx += mx / fingers.size;
    dy += my / fingers.size;
    frame ||= requestAnimationFrame(flush);
  };
  const end = (e) => {
    if (!fingers.delete(e.pointerId) || fingers.size) return;
    track.classList.remove("touched");
    if (e.type === "pointerup" && most === 1 && travel < 6 && e.timeStamp - start < 400) {
      tick();
      send(tv?.open ? "click" : "select");
    }
  };
  track.onpointerup = end;
  track.onpointercancel = end;
}

const signIn = (on) => attempt(async () => {
  say(on ? "Preparando el inicio de sesión…" : "Guardando tu sesión…");
  await api("/api/sign-in", "POST", { on });
  scrollTo({ top: 0, behavior: "smooth" });
});
$("signin").onclick = document.querySelector("[data-signin]").onclick = signIn(true);
$("signed").onclick = signIn(false);

// ── Dibujar el estado ───────────────────────────────────────────────────────

const iconOf = (app) =>
  tv.catalog.find((e) => e.id === app.id || (e.flatpak && e.flatpak === app.target.program))?.icon;

function row(name, detail, path, ...actions) {
  return el("div", { className: "row" }, icon(path), el("span", {}, name, detail ? el("small", {}, detail) : null), ...actions);
}

const add = (app) => attempt(async () => {
  await edit((home) => { home.apps.push(app); });
  say(`${app.name} ya está en la TV`);
});

async function launch(id, name, remember) {
  say(`Abriendo ${name}…`);
  await api("/api/launch", "POST", { id, name: remember });
  scrollTo({ top: 0, behavior: "smooth" });
}

/** Enlace dentro de lo escrito: al compartir desde otra app suele venir con texto alrededor. */
function linkIn(text) {
  const found = text.match(/https?:\/\/\S+/i)?.[0] ?? (/^[\w-]+(\.[\w-]+)+([/?#]\S*)?$/.test(text) ? `https://${text}` : null);
  return found && URL.canParse(found) ? new URL(found).href : null;
}

/** Dónde buscar lo escrito: los servicios de la fila que tienen buscador, y YouTube siempre. */
let places = [];
function drawPlaces() {
  const text = $("find").q.value.trim(), link = linkIn(text);
  $("go").hidden = !link;
  $("where").hidden = !text || !!link;
  const rank = (e) => tv.home.apps.findIndex((a) => a.id === e.id);
  places = tv.catalog.filter((e) => e.search && (rank(e) >= 0 || e.id === "youtube")).sort((a, b) => rank(a) - rank(b));
  $("where").replaceChildren(...places.map((e) => button(e.name, attempt(() => searchIn(e)))));
}
const searchIn = (e) => {
  const text = $("find").q.value.trim();
  return launch(`url:${e.search}${encodeURIComponent(text)}`, e.name, `${text.slice(0, 50)} en ${e.name}`);
};
// Una página sin https no puede usar el micrófono; el teclado del teléfono sí
$("dictate").onclick = () => { $("dictation").hidden = false; $("find").q.focus(); };
$("find").q.oninput = drawPlaces;
$("find").onsubmit = (e) => {
  e.preventDefault();
  const link = linkIn(e.target.q.value.trim());
  e.target.q.blur();
  if (link) attempt(async () => { await launch(`url:${link}`, "el enlace"); e.target.reset(); drawPlaces(); })();
  else if (places.length === 1) attempt(() => searchIn(places[0]))();
  else say("Elige dónde buscar");
};

function render() {
  const { home, open } = tv;
  $("open").hidden = !open;
  if (open) $("open").firstElementChild.replaceChildren(el("b", {}, open.name), el("small", {}, open.controllable
    ? (open.music ? "Inicio la deja sonando de fondo" : "Abierta en la TV")
    : "Falta un permiso en el equipo para manejarla: instala ORVIA con el paquete .deb"));
  $("close").textContent = open?.music ? "Inicio" : "Cerrar";
  $("signin").hidden = !open?.web;
  $("google").hidden = !tv.google;
  $("signing").hidden = !open?.signingIn;
  $("plain").hidden = !open?.plain;
  $("blocked").hidden = !tv.blocked;
  if (tv.blocked) $("blocked").firstElementChild.lastChild.textContent = tv.blocked;
  $("track").firstElementChild.textContent = open
    ? "Desliza para mover el puntero y toca para hacer clic. Con dos dedos, sube o baja la página."
    : "Desliza para elegir y toca para abrir";

  const now = tv.music?.now;
  $("player").hidden = !tv.music;
  if (tv.music) {
    $("song").textContent = now?.title || tv.music.app;
    $("artist").textContent = now ? now.artist : "Sin reproducir";
    $("art").hidden = !now?.artwork;
    if (now?.artwork && $("art").src !== now.artwork) $("art").src = now.artwork;
    $("toggle").ariaLabel = now?.playing ? "Pausar" : "Reproducir";
    $("toggle").querySelector("path").setAttribute("d", now?.playing ? "M9 6v12M15 6v12" : "M8 5.5v13L18.5 12Z");
  }

  $("launch").replaceChildren(...home.apps.map((app) =>
    el("button", { type: "button", onclick: attempt(() => launch(app.id, app.name)) }, icon(iconOf(app)), app.name)));
  drawPlaces();
  drawMoments();

  const { browser } = tv;
  $("browser").hidden = !!browser?.drm;
  $("browser").textContent = browser
    ? `La TV abre las páginas en ${browser.name}, que no admite Netflix, Disney+ ni similares. Instala Brave en el equipo.`
    : "Para abrir páginas y apps web instala Brave en el equipo.";

  $("mine").replaceChildren(...home.apps.map((app, i) =>
    row(app.name, "", iconOf(app),
      button("↑", attempt(() => edit(({ apps }) => {
        const at = apps.findIndex((a) => a.id === app.id);
        if (at > 0) apps.splice(at - 1, 0, ...apps.splice(at, 1));
      })), { ariaLabel: `Subir ${app.name}`, disabled: i === 0 }),
      button("Quitar", attempt(() => edit((h) => { h.apps = h.apps.filter((a) => a.id !== app.id); }))))));

  const has = (id) => home.apps.some((a) => a.id === id || a.target.program === id);
  const catalog = tv.catalog.filter((e) => !has(e.id) && !has(e.flatpak));
  $("web").replaceChildren(...catalog.filter((e) => !e.flatpak).map((e) =>
    row(e.name, "", e.icon, button("Añadir", add({ id: e.id, name: e.name, target: e.section ? { section: e.section } : { web: e.url } })))));

  $("installable").hidden = !tv.canInstall;
  $("programs").replaceChildren(...catalog.filter((e) => e.flatpak).map((e) => {
    const busy = tv.installs[e.id] === null;
    const install = attempt(() => api("/api/install", "POST", { id: e.id }));
    return row(e.name, tv.installs[e.id] || e.about, e.icon,
      button(busy ? "Instalando…" : "Instalar", install, { disabled: busy }));
  }));
  drawInstalled();

  drawStage();

  $("own").checked = home.own_network;
  $("ads").checked = home.block_ads;
  $("ambient").checked = home.ambient;
  $("nowifi").hidden = tv.wifi;
  $("wifi").hidden = !tv.wifi;
  $("netmsg").hidden = !tv.message;
  $("netmsg").textContent = tv.message ?? "";
}

// ── Apps ────────────────────────────────────────────────────────────────────

let installed = [];
$("found").ontoggle = attempt(async (e) => {
  if (!e.target.open) return;
  installed = await api("/api/programs");
  drawInstalled();
});
$("filter").oninput = () => drawInstalled();
function drawInstalled() {
  const text = $("filter").value.toLowerCase();
  $("installed").replaceChildren(...installed
    .filter((p) => p.name.toLowerCase().includes(text) && !tv.home.apps.some((a) => a.target.program === p.id))
    .map((p) => row(p.name, "", null, button("Añadir", add({ id: `program:${p.id}`, name: p.name.slice(0, 40), target: { program: p.id } })))));
}

// Propone un nombre a partir de la dirección
$("custom").url.onchange = (e) => {
  const { name } = e.target.form.elements;
  const host = e.target.value.trim().replace(/^https?:\/\//i, "").replace(/^www\./i, "").split(/[./:]/)[0];
  if (!name.value && host) name.value = host[0].toUpperCase() + host.slice(1);
};
$("custom").elements.name.onfocus = (e) => e.target.select(); // para escribir encima del propuesto
$("custom").onsubmit = (e) => {
  e.preventDefault();
  const form = e.target;
  attempt(async () => {
    const typed = form.url.value.trim();
    const url = /^https?:\/\//i.test(typed) ? typed : `https://${typed}`;
    if (!URL.canParse(url)) throw new Error("Esa dirección no es válida");
    const { href } = new URL(url);
    await add({ id: `web:${href}`.slice(0, 200), name: form.elements.name.value.trim(), target: { web: href } })();
    form.reset();
  })();
};

// ── Pantalla ────────────────────────────────────────────────────────────────

/** Nombre, tamaño aproximado (en la unidad de la TV) y lugar inicial de cada widget. */
const KINDS = {
  clock: ["Reloj", 17, 8.5, 1, 0],
  weather: ["Clima", 19, 5.5, 1, 0.34],
  note: ["Nota", 15, 4.5, 1, 0.56],
  photos: ["Fotos", 18, 11.5, 1, 1],
  music: ["Música", 24, 8.6, 0, 1],
  countdown: ["Cuenta atrás", 14, 5.5, 0, 0.5],
  calendar: ["Calendario", 16.6, 15.4, 0, 0.6],
  forecast: ["Pronóstico", 23, 8.7, 0.5, 0],
  sun: ["Sol y luna", 33, 4.6, 0.5, 0.45],
  clocks: ["Relojes del mundo", 31, 6.8, 0.5, 1],
  tasks: ["Pendientes", 17, 9, 1, 0.8],
  news: ["Noticias", 23.5, 10.5, 0, 1],
  sports: ["Deportes", 20.5, 10.5, 1, 1],
  quote: ["Refrán del día", 19, 6, 0.5, 0.5],
};
const SCALE = { small: 0.8, medium: 1, large: 1.4 };
let selected = null;

const editWidget = (kind, change) => edit((h) => { const w = look(h).widgets.find((w) => w.kind === kind); if (w) change(w); });

function drawStage() {
  const { home } = tv, { widgets } = look(home);
  if (dragging) return;
  if (!widgets.some((w) => w.kind === selected)) selected = null;
  const place = (node, x, y) => {
    node.style.left = `${x * 100}%`;
    node.style.top = `${y * 100}%`;
    node.style.translate = `${-x * 100}% ${-y * 100}%`;
  };
  $("area").replaceChildren(...widgets.map((w) => {
    const [name, width, height] = KINDS[w.kind];
    const node = button(el("span", {}, name.split(" ")[0]), null, { ariaLabel: name });
    node.dataset.kind = w.kind;
    node.setAttribute("aria-pressed", w.kind === selected);
    node.style.width = `${width * SCALE[w.size]}em`;
    node.style.height = `${height * SCALE[w.size]}em`;
    place(node, w.x, w.y);
    let { x, y } = w, from = null;
    const save = attempt(async () => { await editWidget(w.kind, (o) => { o.x = x; o.y = y; }); });
    node.onpointerdown = (e) => {
      node.setPointerCapture(e.pointerId);
      dragging = true;
      from = { px: e.clientX, py: e.clientY, x, y, moved: false };
    };
    node.onpointermove = (e) => {
      if (!from) return;
      const area = $("area").getBoundingClientRect(), box = node.getBoundingClientRect();
      const slide = (start, delta, free) => {
        const value = Math.min(1, Math.max(0, start + (free > 1 ? delta / free : 0)));
        // Se pega a los bordes y al centro para que quede alineado
        return [0, 0.5, 1].find((g) => Math.abs(value - g) < 0.035) ?? value;
      };
      if (Math.hypot(e.clientX - from.px, e.clientY - from.py) > 4) from.moved = true;
      if (!from.moved) return;
      x = slide(from.x, e.clientX - from.px, area.width - box.width);
      y = slide(from.y, e.clientY - from.py, area.height - box.height);
      place(node, x, y);
    };
    node.onpointerup = node.onpointercancel = () => {
      if (!from) return;
      const { moved } = from;
      from = null;
      dragging = false;
      if (moved) save();
    };
    node.onclick = () => { if (selected !== w.kind) select(w.kind); };
    node.onkeydown = (e) => {
      const [dx, dy] = { ArrowLeft: [-0.05, 0], ArrowRight: [0.05, 0], ArrowUp: [0, -0.05], ArrowDown: [0, 0.05] }[e.key] ?? [];
      if (dx === undefined) return;
      e.preventDefault();
      x = Math.min(1, Math.max(0, x + dx));
      y = Math.min(1, Math.max(0, y + dy));
      place(node, x, y);
      save();
    };
    return node;
  }));

  const widget = widgets.find((w) => w.kind === selected);
  $("chosen").hidden = !widget;
  if (widget) {
    $("chosen").querySelector("b").textContent = KINDS[selected][0];
    $("glass").checked = widget.glass;
    for (const b of document.querySelectorAll("[data-size]")) b.setAttribute("aria-pressed", b.dataset.size === widget.size);
    for (const part of document.querySelectorAll("[data-for]")) part.hidden = !part.dataset.for.split(" ").includes(selected);
  }
  $("city").textContent = `Ciudad: ${home.city?.name ?? "sin elegir"}`;
  if (document.activeElement !== $("note").note) $("note").note.value = home.note;

  drawClocks();
  drawTasks();
  drawStyle();
  drawTopics();
  drawTeams();

  const missing = Object.keys(KINDS).filter((k) => !widgets.some((w) => w.kind === k));
  $("kinds").replaceChildren(...missing.map((kind) => button(`+ ${KINDS[kind][0]}`, attempt(async () => {
    const [, , , x, y] = KINDS[kind];
    await edit((h) => { look(h).widgets.push({ kind, x, y, size: "medium", glass: true }); });
    select(kind);
  }))));
  if (!missing.length) $("kinds").replaceChildren(el("p", { className: "hint" }, "Ya están todos en la TV"));
}

let dragging = false;
function select(kind) {
  selected = kind;
  drawStage();
  if (kind === "photos") loadPhotos().catch(console.error);
}

$("remove").onclick = attempt(() => edit((h) => { const l = look(h); l.widgets = l.widgets.filter((w) => w.kind !== selected); }));
$("glass").onchange = attempt((e) => { const on = e.target.checked; return editWidget(selected, (w) => { w.glass = on; }); });
for (const b of document.querySelectorAll("[data-size]"))
  b.onclick = attempt(() => editWidget(selected, (w) => { w.size = b.dataset.size; }));

async function findCity(form) {
  const q = encodeURIComponent(form.q.value.trim());
  const r = await fetch(`https://geocoding-api.open-meteo.com/v1/search?count=6&language=es&name=${q}`)
    .catch(() => { throw new Error("El teléfono no tiene internet"); });
  const { results = [] } = await r.json();
  if (!results.length) say("No encontré esa ciudad");
  return results;
}

$("search").onsubmit = (e) => {
  e.preventDefault();
  attempt(async () => {
    const results = await findCity(e.target);
    $("cities").replaceChildren(...results.map((c) =>
      row(c.name, [c.admin1, c.country].filter(Boolean).join(", "), null, button("Elegir", attempt(async () => {
        await edit((h) => { h.city = { name: c.name, latitude: c.latitude, longitude: c.longitude }; });
        $("cities").replaceChildren();
        say(`Clima de ${c.name}`);
      })))));
  })();
};

function drawClocks() {
  $("clocks").replaceChildren(...tv.home.clocks.map((c, i) => row(c.name, "", null,
    button("Quitar", attempt(() => edit((h) => { h.clocks.splice(i, 1); })), { ariaLabel: `Quitar ${c.name}` }))));
  $("addclock").hidden = tv.home.clocks.length >= 4;
}
$("addclock").onsubmit = (e) => {
  e.preventDefault();
  const form = e.target;
  attempt(async () => {
    const results = await findCity(form);
    $("zones").replaceChildren(...results.filter((c) => c.timezone).map((c) =>
      row(c.name, [c.admin1, c.country].filter(Boolean).join(", "), null, button("Añadir", attempt(async () => {
        await edit((h) => { h.clocks.push({ name: c.name, zone: c.timezone }); });
        $("zones").replaceChildren();
        form.reset();
      })))));
  })();
};

function drawTasks() {
  const { tasks } = tv.home;
  // El cambio va por texto: otro teléfono pudo mover la lista
  const change = (task, act) => attempt(() => edit((h) => {
    const at = h.tasks.findIndex((t) => t.text === task.text && t.done === task.done);
    if (at >= 0) act(h.tasks, at);
  }));
  $("tasks").replaceChildren(...tasks.map((task) => {
    const box = el("input", { type: "checkbox", checked: task.done, onchange: change(task, (list, at) => { list[at].done = !task.done; }) });
    return el("label", { className: "row task" }, el("span", {}, task.text), box);
  }));
  $("addtask").hidden = tasks.length >= 12;
  $("clean").hidden = !tasks.some((t) => t.done);
}
$("addtask").onsubmit = (e) => {
  e.preventDefault();
  const form = e.target, text = form.text.value.trim();
  if (!text) return;
  attempt(async () => { await edit((h) => { h.tasks.push({ text, done: false }); }); form.reset(); })();
};
$("clean").onclick = attempt(() => edit((h) => { h.tasks = h.tasks.filter((t) => !t.done); }));

$("note").onsubmit = (e) => {
  e.preventDefault();
  const note = e.target.note.value;
  attempt(async () => { await edit((h) => { h.note = note; }); say("Nota guardada"); })();
};

/** Deja encuadrar la foto con los dedos y devuelve un JPEG con lo que se ve en el marco, como mucho
    de `max` píxeles de ancho; `null` si se descarta. */
async function frame(file, { ratio, max, title, screen }) {
  const img = await createImageBitmap(file).catch(() => { throw new Error("No se pudo leer la foto"); });
  const dialog = $("crop"), box = $("frame"), canvas = box.querySelector("canvas"), zoom = $("zoom");
  $("cropname").textContent = title;
  box.style.aspectRatio = ratio;
  // Silueta de lo que habrá encima en la TV
  for (const old of box.querySelectorAll(".over")) old.remove();
  if (screen) {
    const over = el("div", { className: "over", inert: true });
    over.append(...[...$("stage").children].map((n) => Object.assign(n.cloneNode(true), { id: "" })));
    box.append(over);
  }
  dialog.showModal();

  // Parte de la foto que se ve: centro, en píxeles de la foto, y ancho
  const widest = Math.min(img.width, img.height * ratio), NEAR = 5;
  const view = { x: img.width / 2, y: img.height / 2, width: widest };
  const draw = (target) => {
    const height = view.width / ratio;
    target.getContext("2d").drawImage(img, view.x - view.width / 2, view.y - height / 2, view.width, height,
      0, 0, target.width, target.height);
  };
  const update = () => {
    view.width = Math.min(widest, Math.max(widest / NEAR, view.width));
    const w = view.width / 2, h = w / ratio;
    view.x = Math.min(img.width - w, Math.max(w, view.x));
    view.y = Math.min(img.height - h, Math.max(h, view.y));
    zoom.value = Math.log(widest / view.width) / Math.log(NEAR);
    draw(canvas);
  };
  canvas.width = Math.round(box.clientWidth * Math.min(2, devicePixelRatio));
  canvas.height = Math.round(canvas.width / ratio);
  update();

  zoom.oninput = () => { view.width = widest / NEAR ** zoom.value; update(); };
  const fingers = new Map();
  const spread = () => { const [a, b] = [...fingers.values()]; return b ? Math.hypot(a[0] - b[0], a[1] - b[1]) : 0; };
  box.onpointerdown = (e) => { box.setPointerCapture(e.pointerId); fingers.set(e.pointerId, [e.clientX, e.clientY]); };
  box.onpointermove = (e) => {
    const last = fingers.get(e.pointerId);
    if (!last) return;
    const before = spread(), pixel = view.width / box.clientWidth / fingers.size;
    fingers.set(e.pointerId, [e.clientX, e.clientY]);
    view.x -= (e.clientX - last[0]) * pixel;
    view.y -= (e.clientY - last[1]) * pixel;
    if (before && spread()) view.width *= before / spread();
    update();
  };
  box.onpointerup = box.onpointercancel = (e) => { fingers.delete(e.pointerId); };
  box.onwheel = (e) => { e.preventDefault(); view.width *= 1 + Math.sign(e.deltaY) * 0.08; update(); };

  const use = await new Promise((done) => {
    $("use").onclick = () => done(true);
    $("skip").onclick = () => done(false);
    dialog.oncancel = () => done(false);
  });
  dialog.close();
  if (!use) return null;
  const width = Math.round(Math.min(max, view.width));
  const result = el("canvas", { width, height: Math.round(width / ratio) });
  draw(result);
  return new Promise((done) => result.toBlob(done, "image/jpeg", 0.87));
}

$("photos").onchange = attempt(async (e) => {
  const files = [...e.target.files];
  e.target.value = "";
  let added = 0;
  for (const [i, file] of files.entries()) {
    const count = files.length > 1 ? `Foto ${i + 1} de ${files.length}. ` : "";
    const photo = await frame(file, { ratio: 16 / 9, max: 1920, title: `${count}Arrastra para centrarla y pellizca para ampliarla` });
    if (!photo) continue;
    say("Enviando…");
    await api("/photos", "POST", photo);
    added++;
  }
  await loadPhotos();
  if (added) say(added > 1 ? "Fotos añadidas" : "Foto añadida");
});

async function loadPhotos() {
  const ids = await api("/photos");
  $("thumbs").replaceChildren(...ids.map((id) => el("div", {},
    el("img", { src: `/photos/${id}`, alt: "", loading: "lazy" }),
    button("✕", attempt(async () => { await api(`/photos/${id}`, "DELETE"); await loadPhotos(); }), { ariaLabel: "Borrar foto" }))));
}

// ── Fondo ───────────────────────────────────────────────────────────────────

function showPhoto() {
  const src = `/wallpaper?${Date.now()}`;
  const probe = new Image();
  probe.onload = () => document.documentElement.style.setProperty("--photo", `url(${src})`);
  probe.src = src;
}

async function loadPresets() {
  if ($("presets").children.length) return;
  const presets = await api("/wallpapers");
  $("presets").replaceChildren(...presets.map((p) => {
    const b = button("", attempt(async () => {
      await api("/api/wallpaper", "POST", { id: p.id });
      showPhoto();
      say(`Fondo: ${p.name}`);
    }));
    b.replaceChildren(el("img", { src: `/wallpapers/${p.id}`, alt: "" }), p.name);
    return b;
  }));
}

$("wallpaper").onchange = attempt(async (e) => {
  const file = e.target.files[0];
  e.target.value = "";
  if (!file) return;
  const photo = await frame(file, { ratio: 16 / 9, max: 2560, screen: true, title: "Arrastra la foto para centrarla y pellizca para ampliarla" });
  if (!photo) return;
  say("Enviando…");
  await api("/wallpaper", "POST", photo);
  showPhoto();
  say("Fondo actualizado");
});

// ── Redes ───────────────────────────────────────────────────────────────────

let chosen = null;
async function loadNetworks() {
  $("join").hidden = true;
  if (!tv?.wifi) return;
  $("wifis").replaceChildren(el("p", {}, "Buscando redes…"));
  let list;
  try { list = await api("/api/networks"); } catch (e) { $("wifis").replaceChildren(); throw e; }
  $("wifis").replaceChildren(...list.map((w) => {
    const detail = w.enterprise ? "Red de empresa: no compatible" : `${w.secure ? "Con contraseña" : "Abierta"} · señal ${w.signal} %`;
    return row(w.ssid, detail, null, w.active ? "Conectada" : button("Elegir", () => {
      chosen = w;
      const form = $("join");
      form.reset();
      form.hidden = false;
      form.querySelector("b").textContent = w.ssid;
      form.password.hidden = !w.secure;
      form.password.required = w.secure;
      form.scrollIntoView({ behavior: "smooth" });
    }, { disabled: w.enterprise }));
  }));
  if (!list.length) $("wifis").replaceChildren(el("p", {}, "No se encontraron redes"));
}
$("rescan").onclick = attempt(loadNetworks);
$("join").onsubmit = (e) => {
  e.preventDefault();
  const form = e.target;
  attempt(async () => {
    await api("/api/networks", "POST", { ssid: chosen.ssid, password: chosen.secure ? form.password.value : "" });
    form.hidden = true;
    form.reset();
    say(`La TV se está conectando a ${chosen.ssid}`);
  })();
};
$("ads").onchange = attempt((e) => { const on = e.target.checked; return edit((h) => { h.block_ads = on; }); });
$("ambient").onchange = attempt((e) => { const on = e.target.checked; return edit((h) => { h.ambient = on; }); });
$("ambientnow").onclick = attempt(() => api("/api/ambient", "POST"));
$("own").onchange = attempt((e) => { const on = e.target.checked; return edit((h) => { h.own_network = on; }); });

// ── Momentos ────────────────────────────────────────────────────────────────

let typing = false; // hay cambios sin guardar en la cuenta regresiva
$("countdown").oninput = () => { typing = true; };

function drawMoments() {
  const { home, profiles, profile, recents, show } = tv;
  const use = (id) => attempt(async () => { typing = false; await api("/api/profiles", "POST", { use: id }); await refresh(); showPhoto(); });

  $("who").hidden = profiles.length < 2;
  $("who").replaceChildren(...profiles.map((p) => button(p.name, use(p.id), { ariaPressed: String(p.id === profile) })));
  $("profiles").replaceChildren(...profiles.map((p) => row(p.name, p.id === profile ? "En uso" : "", null,
    button("Nombre", attempt(async () => {
      const name = prompt("Nombre del perfil", p.name)?.trim().slice(0, 24);
      if (name) { await api("/api/profiles", "POST", { rename: { id: p.id, name } }); await refresh(); }
    }), { ariaLabel: `Cambiar el nombre de ${p.name}` }),
    p.id === 0 ? null : button("Quitar", attempt(async () => {
      if (!confirm(`¿Quitar a ${p.name}? Se borran su fondo, sus apps y sus widgets.`)) return;
      await api("/api/profiles", "POST", { remove: p.id });
      await refresh();
      showPhoto();
    }), { ariaLabel: `Quitar a ${p.name}` }))));
  $("addprofile").hidden = profiles.length >= 6;

  $("showing").hidden = !show;
  if (show) $("showing").firstElementChild.textContent = show > 1 ? `${show} fotos en la TV` : "Una foto en la TV";

  $("again").hidden = !recents.length;
  $("recents").replaceChildren(...recents.slice(0, 5).map((r) =>
    row(r.name, "", iconOfRecent(r.id), button("Abrir", attempt(() => launch(r.id, r.name)), { ariaLabel: `Abrir ${r.name}` }))));

  const appName = (id) => (home.apps.find((a) => a.id === id) ?? tv.catalog.find((e) => e.id === id))?.name ?? "una app que ya no está";
  $("scenes").replaceChildren(...home.scenes.map((s) => {
    const on = s.id === home.scene;
    const detail = [on && "Puesta", s.app && `Abre ${appName(s.app)}`].filter(Boolean).join(" · ");
    return row(s.name, detail, null,
      button(on ? "Repetir" : "Poner", attempt(async () => {
        await api("/api/scene", "POST", { id: s.id });
        await refresh();
        showPhoto();
        say(`Escena: ${s.name}`);
      }), { className: on ? "" : "main", ariaLabel: `Poner ${s.name}` }),
      button("✕", attempt(async () => {
        if (!confirm(`¿Borrar la escena ${s.name}?`)) return;
        await edit((h) => { h.scenes = h.scenes.filter((x) => x.id !== s.id); if (h.scene === s.id) h.scene = null; });
        showPhoto();
      }), { ariaLabel: `Borrar ${s.name}` }));
  }));
  const scene = home.scenes.find((s) => s.id === home.scene);
  $("noscene").hidden = $("inscene").hidden = !scene;
  if (scene) $("inscene").textContent = `Está puesta la escena ${scene.name}: el fondo, el movimiento y los widgets que cambies aquí son para ella.`;
  $("makescene").hidden = home.scenes.length >= 8;
  const app = $("addscene").elements.app;
  if (document.activeElement !== app) {
    const chosen = app.value;
    app.replaceChildren(el("option", { value: "" }, "Sin abrir ninguna app"), ...home.apps.map((a) => el("option", { value: a.id }, `Abre ${a.name}`)));
    app.value = home.apps.some((a) => a.id === chosen) ? chosen : "";
  }

  if (!typing) {
    const f = $("countdown").elements, c = home.countdown;
    f.name.value = c?.name ?? "";
    f.date.value = c?.date ?? "";
    f.time.value = c?.time ?? "00:00";
    f.message.value = c?.message ?? "";
    f.show.checked = c?.show ?? true;
  }
}

function iconOfRecent(id) {
  if (!id.startsWith("url:")) return iconOf({ id, target: {} });
  const host = (text) => (text && URL.canParse(text) ? new URL(text).hostname.replace(/^www\./, "") : "");
  const page = host(id.slice(4)).replace(/^youtu\.be$/, "youtube.com");
  return tv.catalog.find((e) => e.url && host(e.url) === page)?.icon;
}

$("forget").onclick = attempt(async () => { await api("/api/recents", "DELETE"); await refresh(); });
$("noscene").onclick = attempt(async () => { await api("/api/scene", "POST", { id: null }); await refresh(); showPhoto(); });
$("addscene").onsubmit = (e) => {
  e.preventDefault();
  const form = e.target, name = form.elements.name.value.trim(), app = form.elements.app.value || null;
  if (!name) return;
  attempt(async () => {
    await edit((h) => { const { widgets, effect } = look(h); h.scenes.push({ id: Date.now(), name, widgets, effect, app }); });
    form.reset();
    $("makescene").open = false;
    say(`Escena ${name} creada`);
  })();
};
$("addprofile").onsubmit = (e) => {
  e.preventDefault();
  const form = e.target, name = form.elements.name.value.trim();
  if (!name) return;
  attempt(async () => {
    await api("/api/profiles", "POST", { add: name });
    form.reset();
    typing = false;
    await refresh();
    showPhoto();
    say(`Perfil de ${name} en uso`);
  })();
};

async function saveCountdown() {
  const f = $("countdown").elements;
  const countdown = { name: f.name.value.trim(), date: f.date.value, time: f.time.value.slice(0, 5), message: f.message.value.trim(), show: f.show.checked };
  await edit((h) => { h.countdown = countdown; });
  typing = false;
}
$("countdown").onsubmit = (e) => {
  e.preventDefault();
  attempt(async () => { await saveCountdown(); say("Cuenta regresiva guardada"); })();
};
$("newyear").onclick = () => {
  const f = $("countdown").elements, year = new Date().getFullYear() + 1;
  f.name.value = "Año Nuevo";
  f.date.value = `${year}-01-01`;
  f.time.value = "00:00";
  f.message.value = `¡Feliz ${year}!`;
  f.show.checked = true;
  typing = true;
  say("Pulsa Guardar para dejarla lista");
};
$("trycount").onclick = attempt(async () => {
  if (typing) {
    if (!$("countdown").reportValidity()) return;
    await saveCountdown();
  }
  await api("/api/countdown", "POST");
  say("Mira la TV");
});
$("tomoments").onclick = () => document.querySelector("[data-tab=moments]").click();

/** Reduce la foto entera, sin recortarla, para que viaje rápido. */
async function shrink(file, max) {
  const img = await createImageBitmap(file).catch(() => { throw new Error("No se pudo leer una foto"); });
  const scale = Math.min(1, max / Math.max(img.width, img.height));
  const canvas = el("canvas", { width: Math.round(img.width * scale), height: Math.round(img.height * scale) });
  canvas.getContext("2d").drawImage(img, 0, 0, canvas.width, canvas.height);
  img.close();
  return new Promise((done) => canvas.toBlob(done, "image/jpeg", 0.85));
}
$("toshow").onchange = attempt(async (e) => {
  const files = [...e.target.files];
  e.target.value = "";
  for (const [i, file] of files.entries()) {
    say(`Enviando ${i + 1} de ${files.length}…`);
    await api("/show", "POST", await shrink(file, 1920));
    if (i === 0) document.querySelector("[data-tab=control]").click();
  }
  if (files.length) say("Ya están en la TV");
});
$("endshow").onclick = attempt(() => api("/api/show", "DELETE"));
$("keep").onclick = attempt(async () => {
  const sent = tv.show, kept = await api("/api/show/keep", "POST");
  say(kept < sent ? `Guardadas ${kept}: el widget admite 20 fotos` : "Guardadas en el widget de fotos");
});

// ── Estilo, noticias y deportes ─────────────────────────────────────────────

const EFFECTS = { none: "Ninguno", snow: "Nieve", rain: "Lluvia", lights: "Luces", stars: "Estrellas" };
const ACCENTS = { "": "El de cada app", "#1fb8a6": "Turquesa", "#2fa866": "Verde", "#f2b134": "Ámbar", "#f2784b": "Coral", "#d83a3a": "Rojo", "#2f7fe0": "Azul", "#f4f4f1": "Blanco" };

function drawStyle() {
  const { style } = tv.home, { effect } = look(tv.home);
  $("effects").replaceChildren(...Object.entries(EFFECTS).map(([id, name]) =>
    button(name, attempt(() => edit((h) => { look(h).effect = id; })), { ariaPressed: String(id === effect) })));

  const save = (change) => attempt(() => edit((h) => { change(h.style); }));
  // Con la paleta del teléfono abierta no se vuelve a dibujar: se cerraría
  if (document.activeElement?.type !== "color") {
    const color = el("input", { type: "color", value: style.accent || "#1fb8a6", ariaLabel: "Otro color" });
    color.onchange = () => { color.blur(); save((s) => { s.accent = color.value; })(); };
    const picker = el("label", { title: "Otro color" }, color), own = !!style.accent && !(style.accent in ACCENTS);
    picker.style.background = own ? style.accent : "conic-gradient(#d83a3a,#f2b134,#2fa866,#1fb8a6,#2f7fe0,#d83a3a)";
    picker.setAttribute("aria-pressed", own);
    $("accents").replaceChildren(...Object.entries(ACCENTS).map(([value, name]) => {
      const b = button("", save((s) => { s.accent = value; }), { ariaLabel: name, title: name, ariaPressed: String(value === style.accent) });
      b.style.background = value || "linear-gradient(135deg,#e50914 33%,#1ed760 33% 66%,#0f79af 66%)";
      return b;
    }), picker);
  }
  for (const [box, key] of [["icons", "icons"], ["shapes", "shape"]])
    for (const b of $(box).children) {
      b.setAttribute("aria-pressed", b.dataset.v === style[key]);
      b.onclick = save((s) => { s[key] = b.dataset.v; });
    }
}

const IDEAS = ["México", "Tecnología", "Deportes", "Espectáculos", "Ciencia", "Videojuegos", "Economía", "Salud"];
const addTopic = (topic) => attempt(async () => {
  if (tv.home.topics.some((t) => t.toLowerCase() === topic.toLowerCase())) return say("Ese tema ya está");
  await edit((h) => { h.topics.push(topic); });
});
function drawTopics() {
  const { topics } = tv.home, full = topics.length >= 8;
  $("topics").replaceChildren(...topics.map((t) => row(t, "", null,
    button("Quitar", attempt(() => edit((h) => { h.topics = h.topics.filter((x) => x !== t); })), { ariaLabel: `Quitar ${t}` }))));
  $("addtopic").hidden = full;
  $("ideas").replaceChildren(...(full ? [] : IDEAS.filter((t) => !topics.includes(t))).map((t) => button(`+ ${t}`, addTopic(t))));
}
$("addtopic").onsubmit = (e) => {
  e.preventDefault();
  const form = e.target, topic = form.topic.value.trim();
  if (topic) addTopic(topic)().then(() => form.reset());
};

let leagues = null, clubs = [];
function drawTeams() {
  if (selected === "sports" && !leagues) loadLeagues().catch(console.error);
  const { teams } = tv.home;
  $("teams").replaceChildren(...teams.map((t) => row(t.name, leagues?.find((l) => l.id === t.league)?.name, null,
    button("Quitar", attempt(() => edit((h) => { h.teams = h.teams.filter((x) => x.league !== t.league || x.id !== t.id); })), { ariaLabel: `Quitar ${t.name}` }))));
  $("addteam").hidden = teams.length >= 8;
  drawClubs();
}
async function loadLeagues() {
  leagues = [];
  try { leagues = await api("/api/leagues"); } catch (e) { leagues = null; throw e; }
  $("league").replaceChildren(el("option", { value: "" }, "Elige deporte y liga"), ...[...new Set(leagues.map((l) => l.sport))].map((sport) =>
    el("optgroup", { label: sport }, ...leagues.filter((l) => l.sport === sport).map((l) => el("option", { value: l.id }, l.name)))));
  drawTeams();
}
$("league").onchange = attempt(async () => {
  const league = $("league").value;
  clubs = [];
  $("teamname").hidden = true;
  $("teamname").value = "";
  drawClubs();
  if (!league) return;
  $("clubs").replaceChildren(el("p", {}, "Buscando equipos…"));
  let list;
  try { list = await api(`/api/teams?league=${encodeURIComponent(league)}`); } catch (e) { $("clubs").replaceChildren(); throw e; }
  if ($("league").value !== league) return;
  clubs = list;
  $("teamname").hidden = clubs.length < 12;
  drawClubs();
});
$("teamname").oninput = () => drawClubs();
/** Sin acentos ni mayúsculas: «america» encuentra «América». */
const simple = (text) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
function drawClubs() {
  const league = $("league").value, text = simple($("teamname").value.trim());
  const has = (c) => tv.home.teams.some((t) => t.league === league && t.id === c.id);
  $("clubs").replaceChildren(...clubs.filter((c) => !has(c) && simple(c.name).includes(text)).slice(0, 60).map((c) =>
    row(c.name, "", null, button("Añadir", attempt(async () => {
      await edit((h) => { h.teams.push({ league, id: c.id, name: c.name.slice(0, 60) }); });
      say(`${c.name} ya está en la TV`);
    }), { ariaLabel: `Añadir ${c.name}` }))));
}

connect();
