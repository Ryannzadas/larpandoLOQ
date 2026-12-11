/* larpandoLOQ Launcher: interface (vanilla JS, sem bundler).
 * O backend Rust manda o estado completo pelo evento "state"; a tela só desenha e chama comandos. */
"use strict";

const TAURI = window.__TAURI__;
const invoke = (cmd, args) => TAURI.core.invoke(cmd, args);
const listen = (evt, cb) => TAURI.event.listen(evt, (e) => cb(e.payload));
const appWindow = TAURI.window.getCurrentWindow();

const $ = (sel, root = document) => root.querySelector(sel);
const esc = (s) =>
  String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
const same = (a, b) => String(a).toLowerCase() === String(b).toLowerCase();

/* ---------------------------------------------------------------- Ícones */
const I = {
  play: '<svg viewBox="0 0 24 24"><path d="M7 4.5v15a1 1 0 0 0 1.5.86l12-7.5a1 1 0 0 0 0-1.72l-12-7.5A1 1 0 0 0 7 4.5z"/></svg>',
  playLine: '<svg viewBox="0 0 24 24"><path d="M7 5v14l11-7z"/></svg>',
  layers: '<svg viewBox="0 0 24 24"><path d="M12 3l9 5-9 5-9-5 9-5z"/><path d="M3 13l9 5 9-5"/></svg>',
  wrench: '<svg viewBox="0 0 24 24"><path d="M14.5 6.5a4 4 0 0 0 5 5L21 13l-8 8-3-3 8-8-1.5-1.5"/><path d="M9.5 17.5L4 12a4 4 0 0 1 5-5"/></svg>',
  cpu: '<svg viewBox="0 0 24 24"><rect x="6" y="6" width="12" height="12" rx="2"/><path d="M10 10h4v4h-4zM9 2v3M15 2v3M9 19v3M15 19v3M2 9h3M2 15h3M19 9h3M19 15h3"/></svg>',
  sliders: '<svg viewBox="0 0 24 24"><path d="M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M20 18h0"/><circle cx="16" cy="6" r="2"/><circle cx="10" cy="12" r="2"/><circle cx="18" cy="18" r="2"/></svg>',
  terminal: '<svg viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="16" rx="2.5"/><path d="M7 9l3 3-3 3M13 15h4"/></svg>',
  refresh: '<svg viewBox="0 0 24 24"><path d="M20 11a8 8 0 0 0-14.6-4.5L4 8M4 4v4h4M4 13a8 8 0 0 0 14.6 4.5L20 16M20 20v-4h-4"/></svg>',
  folder: '<svg viewBox="0 0 24 24"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/></svg>',
  download: '<svg viewBox="0 0 24 24"><path d="M12 4v11M7 10l5 5 5-5M5 20h14"/></svg>',
  github: '<svg viewBox="0 0 24 24"><path d="M9 19c-4.3 1.4-4.3-2.5-6-3m12 5v-3.5c0-1 .1-1.4-.5-2 2.8-.3 5.5-1.4 5.5-6a4.6 4.6 0 0 0-1.3-3.2 4.2 4.2 0 0 0-.1-3.2s-1.1-.3-3.5 1.3a12.3 12.3 0 0 0-6.2 0C6.5 2.8 5.4 3.1 5.4 3.1a4.2 4.2 0 0 0-.1 3.2A4.6 4.6 0 0 0 4 9.5c0 4.6 2.7 5.7 5.5 6-.6.6-.6 1.2-.5 2V21"/></svg>',
  check: '<svg viewBox="0 0 24 24"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>',
  alert: '<svg viewBox="0 0 24 24"><path d="M12 9v4M12 17h.01"/><path d="M10.3 3.9L2.4 17.5A2 2 0 0 0 4.1 20.5h15.8a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z"/></svg>',
  x: '<svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6L6 18"/></svg>',
  arrow: '<svg viewBox="0 0 24 24"><path d="M5 12h14M13 6l6 6-6 6"/></svg>',
  bolt: '<svg viewBox="0 0 24 24"><path d="M13 2L4 14h7l-1 8 9-12h-7z"/></svg>',
  sparkle: '<svg viewBox="0 0 24 24"><path d="M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z"/><path d="M19 15l.8 2.2L22 18l-2.2.8L19 21l-.8-2.2L16 18l2.2-.8z"/></svg>',
  laptop: '<svg viewBox="0 0 24 24"><rect x="4" y="5" width="16" height="11" rx="1.5"/><path d="M2 19h20"/></svg>',
  monitor: '<svg viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/></svg>',
  gpu: '<svg viewBox="0 0 24 24"><rect x="2" y="7" width="20" height="10" rx="2"/><circle cx="9" cy="12" r="2.5"/><path d="M15 10h3M15 14h3M6 17v3"/></svg>',
  chip: '<svg viewBox="0 0 24 24"><path d="M12 2l8.5 5v10L12 22l-8.5-5V7z"/><path d="M12 22V12M20.5 7L12 12 3.5 7"/></svg>',
  pulse: '<svg viewBox="0 0 24 24"><path d="M3 12h4l3-8 4 16 3-8h4"/></svg>',
  shield: '<svg viewBox="0 0 24 24"><path d="M12 3l8 3v6c0 4.5-3.4 8.3-8 9-4.6-.7-8-4.5-8-9V6z"/><path d="M9 12l2 2 4-4"/></svg>',
  hdd: '<svg viewBox="0 0 24 24"><rect x="3" y="13" width="18" height="7" rx="2"/><path d="M5.5 13L8 5h8l2.5 8M7 16.5h.01M11 16.5h.01"/></svg>',
  save: '<svg viewBox="0 0 24 24"><path d="M5 3h11l3 3v13a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"/><path d="M7 3v5h8V3M7 21v-7h10v7"/></svg>',
  file: '<svg viewBox="0 0 24 24"><path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z"/><path d="M14 3v6h6M8 13h8M8 17h5"/></svg>',
  ray: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/></svg>',
  ram: '<svg viewBox="0 0 24 24"><rect x="2" y="7" width="20" height="10" rx="1.5"/><path d="M6 11v2M10 11v2M14 11v2M18 11v2M5 17v3M19 17v3"/></svg>',
  power: '<svg viewBox="0 0 24 24"><path d="M12 3v8"/><path d="M6.3 7.3a8 8 0 1 0 11.4 0"/></svg>',
  cloud: '<svg viewBox="0 0 24 24"><path d="M7 18a5 5 0 0 1-.9-9.9A6 6 0 0 1 17.7 9 4.5 4.5 0 0 1 17.5 18z"/></svg>',
  eye: '<svg viewBox="0 0 24 24"><path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z"/><circle cx="12" cy="12" r="3"/></svg>',
};

/* ---------------------------------------------------------------- Configs */
const RESOLUTIONS = [
  ["1280x720", "1280 × 720 (720p)"],
  ["1664x936", "1664 × 936 (936p)"],
  ["1920x1080", "1920 × 1080 (1080p)"],
  ["2560x1440", "2560 × 1440 (1440p)"],
  ["default", "Padrão do jogo"],
];
const UPSCALE_MODES = [
  ["ultra performance", "Ultra Perf"],
  ["performance", "Performance"],
  ["balanced", "Balanced"],
  ["quality", "Quality"],
  ["native", "Nativo"],
];

const QUICK = [
  { key: "console", name: "Perfil do console", desc: "Qual Xbox o jogo simula. Series S pede bem menos VRAM e GPU.",
    seg: [["SeriesS", "Series S"], ["SeriesX", "Series X"]], fill: true },
  { key: "resolution", name: "Resolução", desc: "Tamanho da janela. 720p é o ideal pra 4 GB de VRAM.", select: RESOLUTIONS },
  { key: "upscaler", name: "Upscaler", desc: "Renderiza menor e reconstrói com IA.",
    seg: [["off", "Off"], ["dlss", "DLSS"], ["fsr", "FSR"]], extra: { key: "upscaler_mode", select: UPSCALE_MODES } },
  { key: "frame_generation", name: "Frame Generation", desc: "MVFG gasta só 8 MB de VRAM (ideal pra RTX 2050).",
    seg: [["off", "Off"], ["2x", "2×"], ["3x", "3×"], ["4x", "4×"]],
    extra: { key: "frame_generator", seg: [["mvfg", "MVFG"], ["fsr", "FSR"], ["dlss", "DLSS"]] } },
  { key: "frame_rate", name: "Limite de FPS", desc: "Taxa máxima de quadros base do jogo.", num: true,
    seg: [[30, "30"], [40, "40"], [60, "60"]], fill: true },
  { key: "stream_budget_mb", name: "Stream budget", desc: "Pool de streaming na RAM. 3200 MB = zero recusas em 4 GB.", num: true,
    seg: [[2200, "2200"], [2700, "2700"], [3200, "3200"], [0, "Auto"]], fill: true },
];

const PRESET_STYLE = [
  { cls: "c-red", icon: "bolt", tags: ["Sem RT", "720p DLSS Perf", "MVFG 2×", "3200 MB"] },
  { cls: "c-violet", icon: "sparkle", tags: ["RT ON", "720p DLSS Perf", "MVFG 2×", "2600 MB"] },
  { cls: "c-cyan", icon: "laptop", tags: ["RT ON", "1080p Balanced", "MVFG 2×", "3000 MB"] },
  { cls: "c-green", icon: "monitor", tags: ["RT ON", "1080p Quality", "Series X", "Auto"] },
];

const NAV = [
  { id: "play", label: "Jogar", icon: "playLine" },
  { id: "profiles", label: "Perfis", icon: "layers" },
  { id: "setup", label: "Setup do PC", icon: "cpu" },
  { id: "advanced", label: "Avançado", icon: "sliders" },
  { id: "console", label: "Console", icon: "terminal" },
];

/* ---------------------------------------------------------------- Estado */
let V = null;
let tab = "play";
let mountedTab = null;
let interacting = false;
let renderQueued = false;
let importSaves = true;

/* ---------------------------------------------------------------- Helpers de UI */
function seg(key, opts, value, { num = false, fill = false } = {}) {
  return `<div class="seg${fill ? " fill" : ""}" data-key="${key}" data-num="${num ? 1 : 0}">
    <span class="thumb"></span>
    ${opts.map(([v, l]) => `<button type="button" data-val="${esc(v)}" class="${same(v, value) ? "on" : ""}">${esc(l)}</button>`).join("")}
  </div>`;
}

function select(key, opts, value) {
  const known = opts.some(([v]) => same(v, value));
  return `<select class="select" data-key="${key}">
    ${known ? "" : `<option value="${esc(value)}" selected>${esc(value)}</option>`}
    ${opts.map(([v, l]) => `<option value="${esc(v)}"${same(v, value) ? " selected" : ""}>${esc(l)}</option>`).join("")}
  </select>`;
}

function sw(key, on) {
  return `<button type="button" class="switch${on ? " on" : ""}" data-switch="${key}" role="switch" aria-checked="${on}"></button>`;
}

function labelOf(opts, value) {
  const hit = opts.find(([v]) => same(v, value));
  return hit ? hit[1] : String(value);
}

function layoutSegs(root = document) {
  root.querySelectorAll(".seg").forEach((s) => {
    const on = s.querySelector("button.on");
    const th = s.querySelector(".thumb");
    if (!th) return;
    if (!on) { th.style.width = "0px"; return; }
    th.style.width = on.offsetWidth + "px";
    th.style.transform = `translateX(${on.offsetLeft}px)`;
  });
}

function shortGpu(name) {
  return String(name || "").replace("NVIDIA GeForce ", "").replace(" Laptop GPU", "");
}

function folderName(p) {
  const t = String(p || "").trim().replace(/[\\/]+$/, "");
  if (!t) return null;
  return t.split(/[\\/]/).pop();
}

function status() {
  if (!V) return { cls: "", text: "Carregando…" };
  if (V.running) return { cls: "warn pulse", text: "Jogo em execução" };
  if (V.installing) return { cls: "info pulse", text: "Instalando atualização…" };
  if (V.canLaunch) return { cls: "ok", text: "Pronto pra jogar" };
  if (!V.gameDirValid) return { cls: "err", text: "Escolha a pasta do jogo em Setup do PC" };
  if (!V.snap) return { cls: "", text: "Verificando o PC…" };
  return { cls: "warn", text: "Faltam arquivos de runtime (Setup do PC)" };
}

function playButton(big = true) {
  const running = V?.running;
  const disabled = !V || !V.canLaunch;
  return `<button class="play-btn${running ? " running" : ""}" data-act="launch" ${disabled ? "disabled" : ""}>
    ${I.play}<span>${running ? "Rodando" : "Jogar"}</span>
  </button>`;
}

/* ---------------------------------------------------------------- Shell */
function renderNav() {
  const badges = {
    setup: V && V.warnings > 0 ? `<span class="badge warn">${V.warnings}</span>` : "",
    console: V && V.availability === "available" ? `<span class="badge info">Novo</span>` : "",
  };
  $("#nav").innerHTML =
    `<div class="nav-label">Menu</div>` +
    NAV.map(
      (n) => `<button class="nav-item${tab === n.id ? " active" : ""}" data-tab="${n.id}">
        <span class="ico">${I[n.icon]}</span><span>${n.label}</span>${badges[n.id] || ""}
      </button>`
    ).join("");
}

function renderRailFoot() {
  if (!V) return;
  const avail = V.availability;
  let statusRow;
  if (V.installing) {
    statusRow = `<span class="badge info">Instalando…</span>`;
  } else if (avail === "available" && V.release) {
    statusRow = `<button class="btn primary sm" style="width:100%" data-tab="console">Nova: ${esc(V.release.tag)} ${I.arrow}</button>`;
  } else {
    const lbl = V.checking
      ? `<span class="subtle">Verificando…</span>`
      : avail === "uptodate" || avail === "ahead"
        ? `<span style="color:var(--ok);font-weight:600">Atualizado</span>`
        : `<span class="subtle">Versão instalada</span>`;
    statusRow = `${lbl}<button class="link-btn" data-act="check" ${V.checking ? "disabled" : ""}>Checar</button>`;
  }
  const dot = avail === "available" ? "info" : avail ? "ok" : "";
  $("#rail-foot").innerHTML = `
    <div class="version-card${avail === "available" ? " has-update" : ""}">
      <div class="version-row"><span class="dot ${dot}"></span><span class="tag">${esc(V.installedTag)}</span>
        ${V.installedCommit ? `<span class="sha mono">${esc(V.installedCommit)}</span>` : ""}</div>
      <div class="version-status">${statusRow}</div>
    </div>
    <div class="rail-links">
      <button class="btn sm" data-open="repo">${I.github} GitHub</button>
      <button class="btn sm" data-open="root" title="Abrir pasta do launcher">${I.folder}</button>
    </div>
    <button class="hydra" data-open="hydra" title="Hydra Labs">
      <img src="hydra-labs-selo.svg" alt="Desenvolvido por Hydra Labs" width="196" height="28">
    </button>`;
  $("#tb-version").textContent = `launcher v${V.launcherVersion}`;
}

function renderDock() {
  const dock = $("#dock");
  if (tab === "play" || !V) { dock.hidden = true; return; }
  dock.hidden = false;
  const st = status();
  dock.innerHTML = `
    <div class="grow"><span class="dot ${st.cls}"></span><span class="status">${esc(st.text)}</span>
      <span class="chip">${esc(V.cfg.active_profile || "Personalizado")}</span></div>
    ${playButton(false)}`;
}

function renderModal() {
  const m = $("#modal");
  const p = V && V.progress;
  if (!p) { m.hidden = true; m.innerHTML = ""; return; }
  m.hidden = false;
  const names = ["Download", "Instalação", "Reinício"];
  m.innerHTML = `<div class="modal" role="dialog" aria-label="Atualizando">
    <div class="steps">${names.map((n, i) => {
      const s = i + 1;
      const cls = s < p.stage ? "done" : s === p.stage ? "now" : "";
      return `<div class="s ${cls}"><i></i><span>${s}. ${n}</span></div>`;
    }).join("")}</div>
    <h3>${esc(p.headline)}</h3>
    <p>${esc(p.detail)}</p>
    <div class="bar${p.stage === 3 ? " done" : ""}"><i style="width:${Math.round(p.fraction * 100)}%"></i></div>
    <div class="meta"><span>${esc(p.barText)}</span><span class="mono">${esc(V.installedTag)} → ${esc(p.targetTag)}</span></div>
    <div class="foot">Seus saves, cache de shaders e configurações ficam intactos.</div>
  </div>`;
}

/** Tira marcadores de lista que vieram do Markdown da release ("- ", "* ", "• "). */
const noteLine = (l) => String(l).replace(/^\s*(?:[-*•]\s+)+/, "");

/* ---------------------------------------------------------------- Banners comuns */
function bannersHtml() {
  if (!V) return "";
  let out = "";
  if (V.notice) {
    const n = V.notice;
    out += `<div class="banner ok"><span class="dot ok"></span>
      <div class="grow"><div class="title">${esc(n.title)} · <span class="mono">${esc(n.badge)}</span></div>
        <div class="text">${esc(n.detail)}</div>
        ${n.notes.length ? `<ul>${n.notes.map((l) => `<li>${esc(noteLine(l))}</li>`).join("")}</ul>` : ""}</div>
      <button class="btn sm ghost" data-tab="console">Novidades</button>
      <button class="btn sm success" data-act="dismiss">Entendi</button></div>`;
  } else if (V.availability === "available" && V.release && !V.installing && tab !== "console") {
    out += `<div class="banner info"><span class="dot info"></span>
      <div class="grow"><div class="title">Nova versão disponível: ${esc(V.release.tag)}</div>
        <div class="text">${esc(V.release.name)}${V.release.size ? ` · ${esc(V.release.size)}` : ""}</div></div>
      <button class="btn sm ghost" data-tab="console">Ver novidades</button>
      ${V.release.hasZip ? `<button class="btn sm success" data-act="install" ${V.running ? "disabled" : ""}>${I.download} Atualizar e reiniciar</button>` : ""}
    </div>`;
  }
  return out;
}

/* ---------------------------------------------------------------- Jogar */
function mountPlay(view) {
  view.innerHTML = `
    <div id="p-banners"></div>
    <section class="hero" id="hero">
      <canvas id="dots"></canvas>
      <div class="hero-inner">
        <div class="hero-copy" id="hero-copy"></div>
        <div class="hero-stats" id="hero-stats"></div>
      </div>
    </section>
    <div class="section-label"><span class="eyebrow">Configurações rápidas</span>
      <button class="btn sm ghost right" data-tab="advanced">Ajustes avançados ${I.arrow}</button></div>
    <div id="p-settings"></div>`;
  DotGrid.attach($("#hero"), $("#dots"));
}

function updatePlay() {
  $("#p-banners").innerHTML = bannersHtml();
  const st = status();
  const cfg = V ? V.cfg : null;
  $("#hero-copy").innerHTML = `
    <span class="status-pill"><span class="dot ${st.cls}"></span>${esc(st.text)}</span>
    <h1 class="hero-title">larpando<span>LOQ</span></h1>
    <p class="hero-sub">Perfil <b>${esc(cfg?.active_profile || "Personalizado")}</b> ·
      ${cfg ? (cfg.console === "SeriesX" ? "Series X" : "Series S") : ""} ·
      ${cfg ? esc(labelOf(RESOLUTIONS, cfg.resolution)) : ""}${cfg && !cfg.ray_tracing ? " · Sem RT" : ""}</p>
    <div class="hero-actions">
      ${playButton()}
      ${V && !V.gameDirValid
        ? `<button class="btn" data-tab="setup">${I.folder} Escolher pasta do jogo</button>`
        : `<button class="btn" data-tab="profiles">${I.layers} Trocar perfil</button>`}
    </div>`;

  const s = V?.snap;
  const stats = [];
  stats.push(s
    ? { cls: "ok", ico: "gpu", k: "Placa de vídeo", v: `${esc(shortGpu(s.gpu_name))} <small>${s.gpu_vram_mb ? (s.gpu_vram_mb / 1024).toFixed(1) + " GiB" : ""}</small>` }
    : { cls: "", ico: "gpu", k: "Placa de vídeo", v: `<small>detectando…</small>` });
  const fname = folderName(cfg?.game_dir);
  stats.push({ cls: V?.gameDirValid ? "ok" : "err", ico: "folder", k: "Pasta do jogo", v: fname ? esc(fname) : "<small>não definida</small>" });
  stats.push({ cls: V && V.runtimeOk === V.runtimeTotal ? "ok" : "warn", ico: "chip", k: "Runtimes", v: V ? `${V.runtimeOk}/${V.runtimeTotal} <small>prontos</small>` : "—" });
  const lp = s?.last_play;
  stats.push(lp
    ? { cls: "info", ico: "pulse", k: "Última sessão", v: `${lp.avg_fps.toFixed(1)} FPS <small>· VRAM ${lp.last_vram_mb} MB</small>` }
    : { cls: "", ico: "pulse", k: "Última sessão", v: "<small>sem log ainda</small>" });
  $("#hero-stats").innerHTML = stats
    .map((t) => `<div class="stat ${t.cls}"><span class="ico">${I[t.ico]}</span><div style="min-width:0"><div class="k">${t.k}</div><div class="v">${t.v}</div></div></div>`)
    .join("");

  if (!cfg) { $("#p-settings").innerHTML = ""; return; }
  const cards = QUICK.map((q) => {
    let shown = q.seg ? labelOf(q.seg, cfg[q.key]) : labelOf(q.select, cfg[q.key]);
    if (q.extra) shown += " · " + labelOf(q.extra.seg || q.extra.select, cfg[q.extra.key]);
    const main = q.seg ? seg(q.key, q.seg, cfg[q.key], { num: q.num, fill: q.fill }) : select(q.key, q.select, cfg[q.key]);
    const extra = q.extra ? (q.extra.seg ? seg(q.extra.key, q.extra.seg, cfg[q.extra.key]) : select(q.extra.key, q.extra.select, cfg[q.extra.key])) : "";
    return `<div class="setting"><div class="top"><span class="name">${q.name}</span><span class="value">${esc(shown)}</span></div>
      <div class="desc">${q.desc}</div><div class="controls">${main}${extra}</div></div>`;
  }).join("");
  const noRt = !cfg.ray_tracing;
  $("#p-settings").innerHTML = `<div class="settings-grid">${cards}</div>
    <div class="feature${noRt ? " on" : ""}">
      <span class="ico">${I.ray}</span>
      <div class="grow"><div class="title">Modo Sem RT (stand-in 4 GB)
        <span class="badge ${noRt ? "ok" : "violet"}">${noRt ? "Ativo" : "RT ligado"}</span></div>
        <div class="text">${noRt
          ? "Zera a BVH na VRAM (~1,2 GB livres) e mantém DLSS, Reflex e MVFG com iluminação stand-in leve."
          : "Ray Tracing ligado (LARP_RT=1). Pede mais VRAM: bom pra placas de 6 GB ou mais."}</div></div>
      <button type="button" class="switch${noRt ? " on" : ""}" data-act="toggle-rt" role="switch" aria-checked="${noRt}" title="Modo Sem RT"></button>
    </div>`;
}

/* ---------------------------------------------------------------- Perfis */
function mountProfiles(view) {
  view.innerHTML = `
    <div class="page-head"><div class="eyebrow"><span class="br">//</span> Perfis em 1 clique</div>
      <h1 class="page-title">Escolha o <em>preset</em> do seu PC</h1>
      <p class="page-sub">Cada perfil sincroniza options.ini, user.env e settings.ini na hora. O selo branco marca o ideal pra sua placa.</p></div>
    <div id="pr-banners"></div>
    <div class="presets" id="presets"></div>`;
}

function updateProfiles() {
  $("#pr-banners").innerHTML = bannersHtml();
  if (!V) return;
  $("#presets").innerHTML = V.presets.map((p) => {
    const st = PRESET_STYLE[p.index] || PRESET_STYLE[0];
    return `<article class="preset ${st.cls}${p.active ? " active" : ""}">
      <div class="p-head"><span class="p-ico">${I[st.icon]}</span><span class="p-num">0${p.index + 1}</span></div>
      <span class="p-mark" aria-hidden="true">${I[st.icon]}</span>
      <div class="p-body">
        <div class="p-badges">${p.active ? `<span class="badge">Ativo</span>` : ""}${p.recommended ? `<span class="badge rec">Ideal p/ seu PC</span>` : ""}</div>
        <h3 class="p-name">${esc(p.name)}</h3>
        <div class="p-tags">${st.tags.map((t) => `<span>${esc(t)}</span>`).join("")}</div>
        <p class="p-sum">${esc(p.summary)}</p>
        <button class="p-btn" data-preset="${p.index}">${p.active ? `${I.refresh} Reaplicar` : `Aplicar perfil ${I.arrow}`}</button>
      </div>
    </article>`;
  }).join("");
}

/* ---------------------------------------------------------------- Setup */
function mountSetup(view) {
  view.innerHTML = `
    <div class="page-head"><div class="eyebrow"><span class="br">//</span> Setup do PC</div>
      <h1 class="page-title">Deixe o PC <em>no ponto</em></h1>
      <p class="page-sub">Diagnóstico automático, pasta do jogo, DLLs de runtime e otimizações do Windows em 1 clique.</p></div>
    <div id="s-banners"></div>
    <div class="card"><div class="card-head"><span class="eyebrow">Diagnóstico do sistema</span>
      <button class="btn sm" data-act="refresh" id="s-refresh">${I.refresh} Reavaliar</button></div>
      <div class="checks" id="s-checks"></div></div>
    <div class="card" id="s-folder"></div>
    <div class="card" id="s-dlls"></div>
    <div class="card"><div class="card-head"><span class="eyebrow">Otimizações do Windows e atalhos</span></div>
      <div class="tools">
        <button class="tool" data-act="nv"><span class="ti">${I.gpu}</span><span class="tt">NVIDIA Shader Heap 1024 MiB</span><span class="td">Evita o crash 0x887A0005 (Device Lost). Pede admin.</span></button>
        <button class="tool" data-act="defender"><span class="ti">${I.shield}</span><span class="tt">Exclusão no Defender</span><span class="td">O antivírus para de atrasar os blobs de shader em cache\\. Pede admin.</span></button>
        <button class="tool" data-act="vm"><span class="ti">${I.ram}</span><span class="tt">Memória virtual</span><span class="td">Com 16 GB de RAM, use 16 a 32 GB de pagefile no SSD.</span></button>
        <button class="tool" data-open="saves"><span class="ti">${I.save}</span><span class="tt">Abrir saves</span><span class="td">data\\7952987A\\saves</span></button>
        <button class="tool" data-open="logs"><span class="ti">${I.file}</span><span class="tt">Abrir logs</span><span class="td">play.log e relatórios de crash.</span></button>
        <button class="tool" data-open="root"><span class="ti">${I.folder}</span><span class="tt">Pasta do launcher</span><span class="td">Onde ficam bin\\, cache\\ e data\\.</span></button>
      </div></div>`;
}

/** Resume a saída do `larp.exe nv-profile` (que traz o caminho completo do exe) em uma linha curta. */
function nvSummary(detail) {
  const d = String(detail || "");
  const profile = d.match(/profile "([^"]+)"/);
  const heap = d.match(/shader heap (\d+ MiB)/i);
  if (profile && heap) return `Perfil "${profile[1]}" com ${heap[1]} de shader heap.`;
  if (heap) return `Shader heap de ${heap[1]}.`;
  return d.length > 90 ? d.slice(0, 90) + "…" : d;
}

function check(cls, ico, title, desc, action = "") {
  return `<div class="check ${cls}"><span class="ci">${I[ico]}</span><div style="min-width:0"><div class="t">${title}</div><div class="d">${desc}</div>${action}</div></div>`;
}

function updateSetup() {
  $("#s-banners").innerHTML = bannersHtml();
  $("#s-refresh").disabled = !V || V.probing;
  const s = V?.snap;
  if (!s) {
    $("#s-checks").innerHTML = `<div class="subtle">Inspecionando GPU, driver, energia e DLLs…</div>`;
  } else {
    const list = [];
    list.push(check("ok", "gpu", esc(shortGpu(s.gpu_name)),
      `${s.gpu_vram_mb ? (s.gpu_vram_mb / 1024).toFixed(1) + " GiB VRAM" : "VRAM desconhecida"}${s.driver_version ? " · driver " + esc(s.driver_version) : ""}`));
    list.push(check(s.ram_total_gb >= 15 ? "ok" : "warn", "ram", `${s.ram_total_gb.toFixed(0)} GB de RAM · ${s.cpu_threads} threads`,
      s.ram_total_gb >= 15 ? "Memória suficiente pro stream budget recomendado." : "Pouca RAM: use stream budget 2200 e um pagefile grande."));
    list.push(check(s.disk_free_gb >= 20 ? "ok" : "warn", "hdd", `${s.disk_free_gb.toFixed(0)} GB livres no disco`,
      s.disk_free_gb >= 20 ? "Espaço de sobra pro cache de shaders." : "Pouco espaço: o cache de shaders pode falhar."));
    list.push(check(s.in_onedrive ? "warn" : "ok", "cloud", s.in_onedrive ? "Pasta dentro do OneDrive" : "Fora do OneDrive",
      s.in_onedrive ? "Mova pra algo como D:\\Larp pra evitar travadas no cache." : "Ótimo: o cache não passa por sincronização."));
    list.push(check(s.nvidia_overlay_running ? "warn" : "ok", "eye", s.nvidia_overlay_running ? "NVIDIA Overlay aberto" : "Overlay da NVIDIA fechado",
      s.nvidia_overlay_running ? "Ocupa ~415 MB de VRAM. Desative no NVIDIA App." : "VRAM livre pro jogo."));
    list.push(check(V.powerBalanced ? "warn" : "ok", "power", `Energia: ${esc(s.power_plan || "desconhecido")}`,
      V.powerBalanced ? "No Lenovo LOQ na tomada, use Fn + Q até o LED ficar vermelho." : "Plano de energia de desempenho."));
    if (s.nv_profile_ok === false) {
      list.push(check("warn", "chip", "Shader Heap 1024 MiB não aplicado", "Sem ele, a NVIDIA pode derrubar o jogo com Device Lost.",
        `<button class="btn sm primary" data-act="nv">Aplicar (admin)</button>`));
    } else {
      list.push(check(s.nv_profile_ok ? "ok" : "warn", "chip", s.nv_profile_ok ? "Shader Heap NVIDIA aplicado" : "Shader Heap não verificado",
        esc(nvSummary(s.nv_profile_detail))));
    }
    list.push(check(V.missing.length ? "err" : "ok", "download", V.missing.length ? "Faltam arquivos de runtime" : "Runtimes completos",
      V.missing.length ? esc(V.missing.join(", ")) : "larp.exe, D3D12, DLSS, FSR e shader-replace no lugar."));
    $("#s-checks").innerHTML = list.join("");
  }

  const cfg = V?.cfg;
  const fieldFocused = document.activeElement && document.activeElement.id === "s-gamedir";
  if (!fieldFocused) {
    $("#s-folder").innerHTML = `<div class="card-head"><span class="eyebrow">Pasta do jogo</span>
        ${V?.gameDirValid ? `<span class="badge ok">Vinculada</span>` : `<span class="badge err">Pendente</span>`}</div>
      <div class="path-field">
        <input class="input" id="s-gamedir" spellcheck="false" placeholder="Pasta que tem o game_scarlett_master.exe" value="${esc(cfg?.game_dir || "")}">
        <button class="btn primary" data-act="pick">${I.folder} Procurar…</button>
      </div>`;
  }

  const dllsOk = s && s.has_d3d12_agility && s.has_dlss && s.has_fsr;
  $("#s-dlls").innerHTML = `<div class="card-head"><span class="eyebrow">Bibliotecas de runtime (D3D12, DLSS, FSR)</span>
      ${dllsOk ? `<span class="badge ok">Instaladas</span>` : `<span class="badge warn">Importar</span>`}</div>
    <p class="muted" style="margin:0 0 12px">Instalando do zero em outro PC? Importe D3D12, DLSS e FSR de uma pasta do Larp que já funciona.</p>
    <div style="display:flex;gap:14px;align-items:center;flex-wrap:wrap">
      <button class="btn" data-act="import">${I.download} Importar de outra pasta…</button>
      <span class="checkbox${importSaves ? " on" : ""}" data-act="toggle-saves" role="checkbox" aria-checked="${importSaves}">
        <span class="box">${I.check}</span>Trazer saves e storage juntos</span>
    </div>`;
}

/* ---------------------------------------------------------------- Avançado */
const RANGES = [
  { key: "stream_budget_mb", name: "Stream budget fino", env: "options.ini", min: 1600, max: 4500, step: 50, unit: " MB", auto: 3200 },
  { key: "drawn_pipeline_limit", name: "Limite de pipelines residentes", env: "LARP_DRAWN_PIPELINE_LIMIT", min: 0, max: 4000, step: 50, zero: "Sem limite" },
  { key: "preload_threads", name: "Threads de compilação do cache", env: "LARP_PRELOAD_THREADS", min: 0, max: 16, step: 1, zero: "Auto" },
  { key: "kept_mips_mb", name: "Mips mantidos na VRAM", env: "LARP_KEPT_MIPS_MB", min: 0, max: 256, step: 8, unit: " MB", zero: "Auto" },
  { key: "host_ram_floor_mb", name: "Reserva mínima de RAM", env: "LARP_HOST_RAM_FLOOR_MB", min: 0, max: 4096, step: 128, unit: " MB", zero: "Auto" },
  { key: "pipeline_wait_ms", name: "Espera por pipeline", env: "LARP_PIPELINE_WAIT_MS", min: 0, max: 32, step: 1, unit: " ms", zero: "Off" },
];

function rangeLabel(r, v) {
  if (v === 0 && r.zero) return r.zero;
  return v + (r.unit || "");
}

function mountAdvanced(view) {
  view.innerHTML = `
    <div class="page-head"><div class="eyebrow"><span class="br">//</span> Ajustes avançados</div>
      <h1 class="page-title">Motor <em>4 GB</em> sob controle</h1>
      <p class="page-sub">Controles finos de VRAM, texturas, tela e do motor do larpandoLOQ. Tudo salva sozinho.</p></div>
    <div id="a-banners"></div>
    <div class="card" id="a-image"></div>
    <div class="card" id="a-engine"></div>`;
}

function updateAdvanced() {
  $("#a-banners").innerHTML = bannersHtml();
  if (!V) return;
  const c = V.cfg;
  $("#a-image").innerHTML = `<div class="card-head"><span class="eyebrow">Imagem e exibição</span></div>
    <div class="row"><div class="grow"><div class="name">Detalhe de texturas</div><div class="desc">Corta níveis de mip na VRAM (−2 níveis poupa ~75%).</div></div>
      ${seg("texture_detail", [["2 levels down", "−2"], ["1 level down", "−1"], ["full", "Full"], ["default", "Padrão"]], c.texture_detail)}</div>
    <div class="row"><div class="grow"><div class="name">NVIDIA Reflex</div><div class="desc">Menos latência sincronizando o jogo com a GPU.</div></div>
      ${seg("reflex", [["off", "Off"], ["on", "On"], ["boost", "Boost"]], c.reflex)}</div>
    <div class="row"><div class="grow"><div class="name">Modo de tela</div><div class="desc">Sem bordas deixa o Alt+Tab suave e combina com MVFG.</div></div>
      ${seg("display_mode", [["borderless", "Sem bordas"], ["windowed", "Janela"], ["fullscreen", "Tela cheia"]], c.display_mode)}</div>
    <div class="row"><div class="grow"><div class="name">Nitidez do upscaler</div><div class="desc">Quanto o DLSS/FSR afia a imagem final.</div></div>
      ${select("upscaler_sharpening", [["off", "Off"], ["0.2", "0.2"], ["0.4", "0.4"], ["0.6", "0.6"], ["default", "Padrão"]], c.upscaler_sharpening)}</div>
    <div class="row"><div class="grow"><div class="name">Pular a introdução</div><div class="desc">Abre direto no menu principal <code>-skipToIIS</code></div></div>
      ${sw("skip_intro", c.skip_intro)}</div>`;

  if (interacting) return;
  $("#a-engine").innerHTML = `<div class="card-head"><span class="eyebrow" style="color:var(--accent)">Motor 4 GB VRAM e CPU</span></div>
    <div class="row"><div class="grow"><div class="name">Redução de draw calls</div><div class="desc">object_dist 0.25, texture_dist 0.5, small_cull 2 e 20 upgrades por frame.</div></div>
      ${sw("low_vram_draws", c.low_vram_draws)}</div>
    <div class="row"><div class="grow"><div class="name">Cópias de shadow na RAM</div><div class="desc">Tira ~700 MB de cópias da VRAM <code>LARP_LOW_VRAM_COPIES_IN_RAM</code></div></div>
      ${sw("copies_in_ram", c.copies_in_ram)}</div>
    <div class="row"><div class="grow"><div class="name">Float rápido NVIDIA</div><div class="desc">Instruções de float nativas nos shaders traduzidos <code>LARP_HOST_FLOAT</code></div></div>
      ${sw("host_float", c.host_float)}</div>
    ${RANGES.map((r) => {
      const v = c[r.key];
      const isAuto = r.auto && v === 0;
      const shown = isAuto ? r.auto : v;
      const p = ((shown - r.min) / (r.max - r.min)) * 100;
      return `<div class="row"><div class="grow"><div class="name">${r.name}</div><div class="desc"><code>${r.env}</code>${r.auto ? ` · <span class="checkbox${isAuto ? " on" : ""}" data-auto="${r.key}" data-autoval="${r.auto}"><span class="box">${I.check}</span>Auto</span>` : ""}</div></div>
        <div class="range"><input type="range" data-range="${r.key}" min="${r.min}" max="${r.max}" step="${r.step}" value="${shown}" style="--p:${p}%" ${isAuto ? "disabled" : ""}>
        <span class="num" id="rv-${r.key}">${isAuto ? "Auto" : rangeLabel(r, v)}</span></div></div>`;
    }).join("")}`;
}

/* ---------------------------------------------------------------- Console */
function mountConsole(view) {
  view.innerHTML = `
    <div class="page-head"><div class="eyebrow"><span class="br">//</span> Console e atualizações</div>
      <h1 class="page-title">Versões e <em>logs</em></h1>
      <p class="page-sub">Atualizador direto do GitHub (Ryannzadas/larpandoLOQ) e o log do último boot.</p></div>
    <div id="c-banners"></div>
    <div class="card" id="c-updater"></div>
    <div class="card"><div class="card-head"><span class="eyebrow">play.log · últimas 80 linhas</span>
      <button class="btn sm ghost" data-open="playlog">${I.file} Abrir arquivo</button>
      <button class="btn sm" data-act="refresh">${I.refresh} Atualizar</button></div>
      <div class="terminal"><div class="terminal-bar"><i></i><i></i><i></i><span>logs\\play.log</span></div><pre id="c-log"></pre></div></div>`;
}

function colorLog(text) {
  return esc(text).split("\n").map((l) => {
    const low = l.toLowerCase();
    if (/(error|erro|fail|panic|0x887a)/.test(low)) return `<span class="l-err">${l}</span>`;
    if (/(warn|aviso)/.test(low)) return `<span class="l-warn">${l}</span>`;
    if (/(ready|pronto|loaded|ok\b)/.test(low)) return `<span class="l-ok">${l}</span>`;
    return l;
  }).join("\n");
}

function updateConsole() {
  $("#c-banners").innerHTML = bannersHtml();
  if (!V) return;
  const avail = V.availability;
  const r = V.release;
  const pill = {
    available: `<span class="badge info">Nova versão</span>`,
    uptodate: `<span class="badge ok">Atualizado</span>`,
    ahead: `<span class="badge violet">Build local mais nova</span>`,
  }[avail] || (V.checking ? `<span class="badge dim">Verificando…</span>` : `<span class="badge warn">Sem conexão</span>`);

  let installBtn = "";
  if (r && r.hasZip) {
    installBtn = avail === "available"
      ? `<button class="btn success" data-act="install" ${V.installing || V.running ? "disabled" : ""}>${I.download} Atualizar para ${esc(r.tag)} e reiniciar</button>`
      : `<button class="btn" data-act="install" ${V.installing || V.running ? "disabled" : ""}>${I.refresh} Reinstalar ${esc(r.tag)}</button>`;
  } else if (r) {
    installBtn = `<button class="btn" data-open="release">Abrir página</button>`;
  }

  $("#c-updater").innerHTML = `<div class="card-head"><span class="eyebrow">Atualizador automático</span>${pill}
      <button class="btn sm ghost" data-open="releases">${I.github} Releases</button>
      <button class="btn sm primary" data-act="check" ${V.checking || V.installing ? "disabled" : ""}>${I.refresh} ${V.checking ? "Verificando…" : "Verificar agora"}</button></div>
    <div class="versions">
      <div class="vbox"><div class="k">Instalada</div><div class="v">${esc(V.installedTag)}</div>
        <div class="m">${V.installedCommit ? `commit <span class="mono">${esc(V.installedCommit)}</span> · ` : ""}launcher v${esc(V.launcherVersion)}</div></div>
      <div class="varrow">${I.arrow}</div>
      <div class="vbox${avail === "available" ? " new" : ""}"><div class="k">No GitHub</div><div class="v">${r ? esc(r.tag) : "—"}</div>
        <div class="m">${r ? [r.date, r.size].filter(Boolean).map(esc).join(" · ") || esc(r.name) : "Ainda não carregado"}</div></div>
    </div>
    ${V.releaseErr ? `<div class="err-text">${esc(V.releaseErr)}</div>` : ""}
    ${r && r.notes.length ? `<div class="notes"><div class="eyebrow">O que mudou · ${esc(r.name)}</div><ul>${r.notes.map((l) => `<li>${esc(noteLine(l))}</li>`).join("")}</ul></div>` : ""}
    <div style="display:flex;justify-content:space-between;align-items:center;margin-top:14px;gap:12px">
      <span class="subtle" style="font-size:12px">Atualiza bin\\larp.exe, shader-replace\\, BUILD.txt e o próprio launcher. Saves, cache e configs ficam.</span>
      ${installBtn}</div>`;

  const pre = $("#c-log");
  const atBottom = pre.scrollHeight - pre.scrollTop - pre.clientHeight < 30 || !pre.dataset.init;
  pre.innerHTML = colorLog(V.logTail || "");
  pre.dataset.init = "1";
  if (atBottom) pre.scrollTop = pre.scrollHeight;
}

/* ---------------------------------------------------------------- Render principal */
const VIEWS = {
  play: [mountPlay, updatePlay],
  profiles: [mountProfiles, updateProfiles],
  setup: [mountSetup, updateSetup],
  advanced: [mountAdvanced, updateAdvanced],
  console: [mountConsole, updateConsole],
};

function render() {
  renderQueued = false;
  renderNav();
  renderRailFoot();
  renderDock();
  renderModal();
  const view = $("#view");
  if (mountedTab !== tab) {
    if (mountedTab === "play") DotGrid.detach();
    view.style.animation = "none";
    void view.offsetWidth;
    view.style.animation = "";
    VIEWS[tab][0](view);
    mountedTab = tab;
    $("#main").scrollTop = 0;
  }
  VIEWS[tab][1]();
  requestAnimationFrame(() => layoutSegs());
}

function scheduleRender() {
  if (renderQueued) return;
  renderQueued = true;
  requestAnimationFrame(render);
}

function go(t) {
  if (!VIEWS[t] || t === tab) return;
  tab = t;
  render();
}

/* ---------------------------------------------------------------- Ações */
let saveTimer = null;
function saveCfg(immediate = false) {
  clearTimeout(saveTimer);
  const run = () => invoke("save_config", { cfg: V.cfg }).catch((e) => toast("error", e));
  if (immediate) run(); else saveTimer = setTimeout(run, 220);
}

function setCfg(key, value) {
  if (!V) return;
  V.cfg[key] = value;
  saveCfg();
  scheduleRender();
}

const call = (cmd, args) => invoke(cmd, args).catch((e) => toast("error", e));

const ACTIONS = {
  launch: () => call("launch_game"),
  install: () => call("install_update"),
  check: () => call("check_release", { silent: false }),
  refresh: () => call("refresh"),
  dismiss: () => call("dismiss_notice"),
  pick: () => call("pick_game_dir"),
  import: () => call("import_dlls", { withSaves: importSaves }),
  nv: () => call("nv_profile"),
  defender: () => call("defender_exclusion"),
  vm: () => call("open_virtual_memory"),
  "toggle-rt": () => setCfg("ray_tracing", !V.cfg.ray_tracing),
  "toggle-saves": () => { importSaves = !importSaves; scheduleRender(); },
};

document.addEventListener("click", (e) => {
  const t = e.target.closest("[data-tab],[data-act],[data-open],[data-preset],[data-switch],[data-auto],.seg button");
  if (!t || t.disabled) return;

  if (t.matches(".seg button")) {
    const s = t.closest(".seg");
    if (t.classList.contains("on")) return;
    s.querySelectorAll("button").forEach((b) => b.classList.toggle("on", b === t));
    layoutSegs(s.parentElement);
    const raw = t.dataset.val;
    setCfg(s.dataset.key, s.dataset.num === "1" ? Number(raw) : raw);
    return;
  }
  if (t.dataset.tab) return go(t.dataset.tab);
  if (t.dataset.act && ACTIONS[t.dataset.act]) return ACTIONS[t.dataset.act]();
  if (t.dataset.open) return call("open_target", { target: t.dataset.open });
  if (t.dataset.preset) return call("apply_preset", { index: Number(t.dataset.preset) });
  if (t.dataset.switch) return setCfg(t.dataset.switch, !V.cfg[t.dataset.switch]);
  if (t.dataset.auto) {
    const k = t.dataset.auto;
    setCfg(k, V.cfg[k] === 0 ? Number(t.dataset.autoval) : 0);
  }
});

document.addEventListener("change", (e) => {
  const el = e.target;
  if (el.matches("select[data-key]")) setCfg(el.dataset.key, el.value);
  if (el.matches("input[data-range]")) {
    interacting = false;
    setCfg(el.dataset.range, Number(el.value));
  }
  if (el.id === "s-gamedir") call("set_game_dir", { dir: el.value });
});

document.addEventListener("input", (e) => {
  const el = e.target;
  if (!el.matches("input[data-range]")) return;
  interacting = true;
  const r = RANGES.find((x) => x.key === el.dataset.range);
  const v = Number(el.value);
  el.style.setProperty("--p", ((v - r.min) / (r.max - r.min)) * 100 + "%");
  $("#rv-" + r.key).textContent = rangeLabel(r, v);
});

document.addEventListener("keydown", (e) => {
  if (e.key === "Enter" && e.target.id === "s-gamedir") e.target.blur();
});
document.addEventListener("focusout", (e) => {
  if (e.target.id === "s-gamedir") setTimeout(scheduleRender, 0);
});
window.addEventListener("resize", () => layoutSegs());

/* ---------------------------------------------------------------- Toasts */
function toast(kind, msg) {
  const map = { ok: "ok", info: "info", warn: "warn", error: "err" };
  const el = document.createElement("div");
  el.className = "toast";
  el.innerHTML = `<span class="dot ${map[kind] || "info"}"></span><span class="msg">${esc(msg)}</span><button aria-label="Fechar">${I.x}</button>`;
  const close = () => { el.classList.add("out"); setTimeout(() => el.remove(), 300); };
  el.querySelector("button").onclick = close;
  $("#toasts").appendChild(el);
  setTimeout(close, kind === "error" || kind === "warn" ? 9000 : 5000);
}

/* ---------------------------------------------------------------- Janela */
$("#win-min").onclick = () => appWindow.minimize();
$("#win-max").onclick = () => appWindow.toggleMaximize();
$("#win-close").onclick = () => appWindow.close();
document.querySelector(".titlebar").addEventListener("dblclick", (e) => {
  if (!e.target.closest("button")) appWindow.toggleMaximize();
});

/* ---------------------------------------------------------------- Dot grid (reactbits.dev "Dot Grid") */
const DotGrid = (() => {
  const GAP = 22, R = 1.4, PUSH = 120, SPRING = 0.07, DAMP = 0.84;
  const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  let host = null, cv = null, ctx = null, dots = [], raf = 0, ro = null;
  let mx = -9999, my = -9999, t0 = performance.now();

  function build() {
    const dpr = window.devicePixelRatio || 1;
    const w = host.clientWidth, h = host.clientHeight;
    cv.width = w * dpr; cv.height = h * dpr;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    dots = [];
    const offX = (w % GAP) / 2 + GAP / 2, offY = (h % GAP) / 2 + GAP / 2;
    for (let y = offY; y < h; y += GAP) for (let x = offX; x < w; x += GAP) dots.push({ ox: x, oy: y, x, y, vx: 0, vy: 0 });
  }

  function frame(now) {
    const w = host.clientWidth, h = host.clientHeight;
    ctx.clearRect(0, 0, w, h);
    const t = (now - t0) / 1000;
    const sweep = ((t * 0.18) % 1.6) - 0.3; // faixa diagonal que passa devagar
    for (const d of dots) {
      if (!reduce) {
        const dx = d.x - mx, dy = d.y - my;
        const dist = Math.hypot(dx, dy);
        if (dist < PUSH && dist > 0.01) {
          const f = (1 - dist / PUSH) * 2.2;
          d.vx += (dx / dist) * f;
          d.vy += (dy / dist) * f;
        }
        d.vx += (d.ox - d.x) * SPRING;
        d.vy += (d.oy - d.y) * SPRING;
        d.vx *= DAMP; d.vy *= DAMP;
        d.x += d.vx; d.y += d.vy;
      }
      const disp = Math.min(1, Math.hypot(d.x - d.ox, d.y - d.oy) / 14);
      const near = Math.max(0, 1 - Math.hypot(d.ox - mx, d.oy - my) / (PUSH * 1.6));
      const diag = (d.ox / w) * 0.7 + (d.oy / h) * 0.3;
      const band = reduce ? 0 : Math.max(0, 1 - Math.abs(diag - sweep) * 7) * 0.5;
      const heat = Math.min(1, Math.max(disp, near * 0.8, band));
      const r = Math.round(72 + (235 - 72) * heat);
      const g = Math.round(60 + (59 - 60) * heat);
      const b = Math.round(80 + (82 - 80) * heat);
      ctx.fillStyle = `rgba(${r},${g},${b},${0.5 + heat * 0.5})`;
      ctx.beginPath();
      ctx.arc(d.x, d.y, R + heat * 1.1, 0, Math.PI * 2);
      ctx.fill();
    }
    raf = requestAnimationFrame(frame);
  }

  function onMove(e) {
    const rect = cv.getBoundingClientRect();
    mx = e.clientX - rect.left; my = e.clientY - rect.top;
  }
  function onLeave() { mx = -9999; my = -9999; }
  function onDown(e) {
    if (reduce || e.target.closest("button")) return;
    const rect = cv.getBoundingClientRect();
    const cx = e.clientX - rect.left, cy = e.clientY - rect.top;
    for (const d of dots) {
      const dx = d.x - cx, dy = d.y - cy, dist = Math.hypot(dx, dy);
      if (dist < 260 && dist > 0.01) {
        const f = (1 - dist / 260) * 18;
        d.vx += (dx / dist) * f; d.vy += (dy / dist) * f;
      }
    }
  }

  return {
    attach(h, c) {
      host = h; cv = c; ctx = cv.getContext("2d");
      build();
      ro = new ResizeObserver(build); ro.observe(host);
      host.addEventListener("pointermove", onMove);
      host.addEventListener("pointerleave", onLeave);
      host.addEventListener("pointerdown", onDown);
      cancelAnimationFrame(raf);
      raf = requestAnimationFrame(frame);
    },
    detach() {
      cancelAnimationFrame(raf);
      if (ro) ro.disconnect();
      host = cv = ctx = null; dots = [];
    },
    pause() { cancelAnimationFrame(raf); },
    resume() { if (host) { cancelAnimationFrame(raf); raf = requestAnimationFrame(frame); } },
  };
})();

document.addEventListener("visibilitychange", () => (document.hidden ? DotGrid.pause() : DotGrid.resume()));

/* ---------------------------------------------------------------- Início */
document.addEventListener("contextmenu", (e) => {
  if (!e.target.closest("input, pre")) e.preventDefault();
});

listen("state", (v) => {
  // Enquanto um controle está sendo arrastado, mantém a config local para não "pular".
  if (V && interacting) v.cfg = V.cfg;
  V = v;
  scheduleRender();
});
listen("toast", (t) => toast(t.kind, t.msg));

invoke("get_view").then((v) => { V = v; render(); });
render();
