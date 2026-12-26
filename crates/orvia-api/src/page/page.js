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
    if (r.status === 507) throw new Error("Ya hay 20 fotos; borra alguna");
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

/** Los cambios van en fila para que dos toques seguidos no se pisen. */
let saving = Promise.resolve();
function edit(change) {
  const task = saving.then(async () => {
    const { home } = await api("/api/state");
    change(home);
    await api("/api/home", "PUT", home);
    await refresh();
  });
  saving = task.catch(() => {});
  return task;
}

// ── Conexión ────────────────────────────────────────────────────────────────

function connect() {
  ws = new WebSocket(`ws://${location.host}/ws`);
  ws.onopen = () => { say("Conectado"); refresh().catch(console.error); showPhoto(); };
  ws.onmessage = () => { refresh().catch(console.error); };
  ws.onclose = () => { say("Reconectando…"); setTimeout(connect, 2000); };
}

async function refresh() {
  tv = await api("/api/state");
  render();
  if (!$("widgets").hidden) await loadPhotos();
}

// ── Pestañas ────────────────────────────────────────────────────────────────

const LOAD = { widgets: () => loadPhotos(), nets: () => loadNetworks() };
for (const tab of document.querySelectorAll("[data-tab]"))
  tab.onclick = attempt(async () => {
    for (const other of document.querySelectorAll("[data-tab]")) {
      other.toggleAttribute("aria-current", other === tab);
      $(other.dataset.tab).hidden = other !== tab;
    }
    scrollTo(0, 0);
    await LOAD[tab.dataset.tab]?.();
  });

// ── Control ─────────────────────────────────────────────────────────────────

for (const b of document.querySelectorAll("[data-c]")) b.onclick = () => send(b.dataset.c);

$("type").onsubmit = (e) => {
  e.preventDefault();
  const input = e.target.text;
  if (input.value) send({ text: input.value });
  input.value = "";
};

{
  const track = $("track");
  const fingers = new Map();
  let travel = 0, start = 0, most = 0, dx = 0, dy = 0, frame = 0;
  const flush = () => {
    frame = 0;
    if (most > 1) send({ scroll: -dy * 3 });
    else send({ move: [dx * 2, dy * 2] });
    dx = dy = 0;
  };
  track.onpointerdown = (e) => {
    track.setPointerCapture(e.pointerId);
    if (!fingers.size) { travel = 0; most = 0; start = e.timeStamp; }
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
    if (e.type === "pointerup" && most === 1 && travel < 6 && e.timeStamp - start < 400) send("click");
  };
  track.onpointerup = end;
  track.onpointercancel = end;
}

// ── Dibujar el estado ───────────────────────────────────────────────────────

const KINDS = { clock: "Reloj y fecha", weather: "Clima", note: "Nota", photos: "Fotos" };
const iconOf = (app) =>
  tv.catalog.find((e) => e.id === app.id || (e.flatpak && e.flatpak === app.target.program))?.icon;

function row(name, detail, path, ...actions) {
  return el("div", { className: "row" }, icon(path), el("span", {}, name, detail ? el("small", {}, detail) : null), ...actions);
}

const add = (app) => attempt(async () => {
  await edit((home) => { home.apps.push(app); });
  say(`${app.name} ya está en la TV`);
});

function render() {
  const { home, open } = tv;
  $("open").hidden = !open;
  if (open)
    $("open").textContent = open.controllable
      ? `${open.name} está abierto. Inicio lo cierra.`
      : `${open.name} está abierto y no se maneja desde el teléfono. Inicio lo cierra.`;
  $("mouse").hidden = !open?.controllable;
  $("play").style.visibility = open?.controllable ? "" : "hidden";

  $("launch").replaceChildren(...home.apps.map((app) =>
    el("button", {
      type: "button",
      onclick: attempt(async () => { say(`Abriendo ${app.name}…`); await api("/api/launch", "POST", { id: app.id }); }),
    }, icon(iconOf(app)), app.name)));

  const { browser } = tv;
  $("browser").hidden = !!browser?.drm;
  $("browser").textContent = browser
    ? `La TV abre las páginas en ${browser.name}, que no admite Netflix, Disney+ ni similares. Instala Google Chrome o Edge en el equipo.`
    : "Para abrir accesos web hace falta un navegador. Instala Google Chrome o Edge en el equipo.";

  $("mine").replaceChildren(...home.apps.map((app, i) =>
    row(app.name, "", iconOf(app),
      button("↑", attempt(() => edit(({ apps }) => {
        const at = apps.findIndex((a) => a.id === app.id);
        if (at > 0) apps.splice(at - 1, 0, ...apps.splice(at, 1));
      })), { ariaLabel: `Subir ${app.name}`, disabled: i === 0 }),
      button("Quitar", attempt(() => edit((h) => { h.apps = h.apps.filter((a) => a.id !== app.id); }))))));

  const has = (id) => home.apps.some((a) => a.id === id || a.target.program === id);
  const catalog = tv.catalog.filter((e) => !has(e.id) && !has(e.flatpak));
  $("web").replaceChildren(...catalog.filter((e) => e.url).map((e) =>
    row(e.name, "", e.icon, button("Añadir", add({ id: e.id, name: e.name, target: { web: e.url } })))));

  $("installable").hidden = !tv.canInstall;
  $("programs").replaceChildren(...catalog.filter((e) => e.flatpak).map((e) => {
    const busy = tv.installs[e.id] === null;
    const install = attempt(() => api("/api/install", "POST", { id: e.id }));
    return row(e.name, tv.installs[e.id] || e.about, e.icon,
      button(busy ? "Instalando…" : "Instalar", install, { disabled: busy }));
  }));
  drawInstalled();

  $("kinds").replaceChildren(...Object.entries(KINDS).map(([kind, name]) =>
    el("label", { className: "row", style: "margin:0" }, el("span", {}, name), el("input", {
      type: "checkbox",
      checked: home.widgets.includes(kind),
      onchange: attempt((e) => {
        const on = e.target.checked;
        return edit((h) => { h.widgets = Object.keys(KINDS).filter((k) => (k === kind ? on : h.widgets.includes(k))); });
      }),
    }))));
  $("city").textContent = home.city?.name ?? "Sin elegir";
  if (document.activeElement !== $("note").note) $("note").note.value = home.note;

  $("own").checked = home.own_network;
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

$("custom").onsubmit = (e) => {
  e.preventDefault();
  const form = e.target;
  attempt(async () => {
    const typed = form.url.value.trim();
    const url = /^https?:\/\//i.test(typed) ? typed : `https://${typed}`;
    if (!URL.canParse(url)) throw new Error("Esa dirección no es válida");
    const { href } = new URL(url);
    await add({ id: `web:${href}`.slice(0, 200), name: form.name.value.trim(), target: { web: href } })();
    form.reset();
  })();
};

// ── Widgets ─────────────────────────────────────────────────────────────────

$("search").onsubmit = (e) => {
  e.preventDefault();
  const q = encodeURIComponent(e.target.q.value.trim());
  attempt(async () => {
    const r = await fetch(`https://geocoding-api.open-meteo.com/v1/search?count=6&language=es&name=${q}`)
      .catch(() => { throw new Error("El teléfono no tiene internet"); });
    const { results = [] } = await r.json();
    if (!results.length) say("No encontré esa ciudad");
    $("cities").replaceChildren(...results.map((c) =>
      row(c.name, [c.admin1, c.country].filter(Boolean).join(", "), null, button("Elegir", attempt(async () => {
        await edit((h) => {
          h.city = { name: c.name, latitude: c.latitude, longitude: c.longitude };
          if (!h.widgets.includes("weather")) h.widgets = Object.keys(KINDS).filter((k) => k === "weather" || h.widgets.includes(k));
        });
        $("cities").replaceChildren();
        say(`Clima de ${c.name}`);
      })))));
  })();
};

$("note").onsubmit = (e) => {
  e.preventDefault();
  const note = e.target.note.value;
  attempt(async () => {
    await edit((h) => {
      h.note = note;
      if (note && !h.widgets.includes("note")) h.widgets = Object.keys(KINDS).filter((k) => k === "note" || h.widgets.includes(k));
    });
    say("Nota guardada");
  })();
};

/** Reduce la foto en el teléfono: la TV recibe siempre un JPEG de tamaño razonable. */
async function shrink(file, max) {
  const img = await createImageBitmap(file).catch(() => { throw new Error("No se pudo leer la foto"); });
  const scale = Math.min(1, max / Math.max(img.width, img.height));
  const canvas = el("canvas", { width: Math.round(img.width * scale), height: Math.round(img.height * scale) });
  canvas.getContext("2d").drawImage(img, 0, 0, canvas.width, canvas.height);
  return new Promise((done) => canvas.toBlob(done, "image/jpeg", 0.85));
}

$("photos").onchange = attempt(async (e) => {
  const files = [...e.target.files];
  e.target.value = "";
  for (const [i, file] of files.entries()) {
    say(`Enviando ${i + 1} de ${files.length}…`);
    await api("/photos", "POST", await shrink(file, 1280));
  }
  if (!tv.home.widgets.includes("photos")) await edit((h) => { h.widgets.push("photos"); });
  await loadPhotos();
  say("Fotos añadidas");
});

async function loadPhotos() {
  const ids = await api("/photos");
  $("thumbs").replaceChildren(...ids.map((id) => el("div", {},
    el("img", { src: `/photos/${id}`, alt: "", loading: "lazy" }),
    button("✕", attempt(async () => { await api(`/photos/${id}`, "DELETE"); await loadPhotos(); }), { ariaLabel: "Borrar foto" }))));
}

// ── Fondo ───────────────────────────────────────────────────────────────────

async function showPhoto() {
  const src = `/wallpaper?${Date.now()}`;
  const probe = new Image();
  probe.onload = () => {
    $("current").src = src;
    $("current").hidden = false;
    document.body.style.setProperty("--photo", `url(${src})`);
  };
  probe.onerror = () => { $("current").hidden = true; };
  probe.src = src;
}

$("wallpaper").onchange = attempt(async (e) => {
  const file = e.target.files[0];
  e.target.value = "";
  if (!file) return;
  say("Enviando…");
  await api("/wallpaper", "POST", await shrink(file, 2560));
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
      form.querySelector("h2").textContent = w.ssid;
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
$("own").onchange = attempt((e) => { const on = e.target.checked; return edit((h) => { h.own_network = on; }); });

connect();
