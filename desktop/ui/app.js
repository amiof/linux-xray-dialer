const messages = {
  connectionTab: ["اتصال", "Connection"],
  updateGeo: ["به‌روزرسانی", "Update now"],
  geoChecking: ["در حال بررسی نسخهٔ جدید…", "Checking for updates…"],
  geoReady: ["به‌روزرسانی خودکار فعال است. نسخهٔ نصب‌شده", "Automatic updates enabled. Installed version"],
  geoFailed: ["به‌روزرسانی انجام نشد", "Update failed"],
  routeTitle: ["مسیریابی", "Routing"],
  routeHint: ["اولین قانون منطبق اجرا می‌شود. مسیر پیش‌فرض پروکسی است. در هر خط یک دامنه، IP یا نام گروه بدون پیشوند بنویسید. تغییرات با اتصال مجدد اعمال می‌شوند.", "First match wins. Other traffic uses the proxy. Enter one domain, IP or group name per line without prefixes. Reconnect to apply changes."],
  addRule: ["+ افزودن قانون", "+ Add rule"],
  assets: ["پوشهٔ سفارشی Geo (برای استفاده از Chocolate4U خالی بگذارید)", "Custom Geo folder (leave blank for Chocolate4U)"],
  chooseCategory: ["انتخاب دسته‌بندی‌ها", "Choose categories"],
  searchCategory: ["جستجوی دسته‌بندی", "Search categories"],
  noCategories: ["دسته‌ای پیدا نشد", "No matching categories"],
  loadingCategories: ["در حال خواندن دسته‌ها…", "Loading categories…"],
  matchKind: ["نوع مقصد", "Match type"],
  routeAction: ["مسیر", "Action"],
  domains: ["دامنه و زیردامنه", "Domain and subdomains"],
  viaProxy: ["پروکسی", "Proxy"],
  direct: ["مستقیم", "Direct"],
  block: ["مسدود", "Block"],
  moveUp: ["اولویت بالاتر", "Move up"],
  moveDown: ["اولویت پایین‌تر", "Move down"],
  removeRule: ["حذف قانون", "Remove rule"],
  targets: ["مقصدها", "Destinations"],
  dns: ["DNS اختیاری · خالی بگذارید تا از DNS سیستم استفاده شود", "Optional DNS · Leave blank for system DNS"],
  editLink: ["ویرایش لینک", "Edit link"],
  applyLink: ["اعمال در لینک", "Apply to link"],
  serverPort: ["پورت سرور", "Server port"],
  invalidLink: ["لینک VLESS با WebSocket و TLS وارد کنید.", "Enter a VLESS link with WebSocket and TLS."],
  engine: ["هستهٔ TUN", "TUN engine"],
  nativeAdmin: [
    "برای TUN داخلی Xray، نسخهٔ دارای دسترسی را انتخاب یا نصب کنید. نیازی به sing-box نیست.",
    "Install or select a privileged Xray build for native TUN. No sing-box required.",
  ],
  winHint: [
    "هنگام شروع TUN، ویندوز تأیید مدیر را درخواست می‌کند. برای Xray داخلی، wintun.dll باید کنار xray.exe باشد.",
    "Windows requests administrator approval when starting TUN. Native Xray requires wintun.dll next to xray.exe.",
  ],

  downloadLatest: ["دانلود آخرین نسخه", "Download latest"],
  downloading: ["در حال دریافت و بررسی فایل…", "Downloading and verifying…"],
  downloaded: [
    "مسیر دانلود ذخیره شد. برای اعمال روی اتصال فعال، آن را دوباره راه‌اندازی کنید.",
    "Path saved. Restart an active connection to use the new version.",
  ],
  needsInstall: [
    "برای آماده‌سازی نسخهٔ رسمی، دکمهٔ نصب و فعال‌سازی را بزنید.",
    "Use Install and enable TUN for the official build.",
  ],
  setupTun: ["نصب و فعال‌سازی TUN", "Install and enable TUN"],
  preparing: [
    "در حال بررسی نسخهٔ رسمی و درخواست تأیید لینوکس…",
    "Checking the official release and requesting Linux authorization…",
  ],
  enabled: [
    "دسترسی آماده است. تنظیمات را ذخیره کنید.",
    "Access is ready. Save settings to use it.",
  ],
  setupFailed: [
    "فعال‌سازی انجام نشد. مسیر قبلی حفظ شد.",
    "Setup did not complete. The previous path was kept.",
  ],
  failed: [
    "دانلود ناموفق بود. مسیر قبلی حفظ شد.",
    "Download failed. The previous path was kept.",
  ],

  mode: ["حالت اتصال", "Connection mode"],
  proxyLabel: [
    "Proxy · فقط برنامه‌های تنظیم‌شده",
    "Proxy · Configured apps only",
  ],
  tunLabel: ["TUN · ترافیک کل سیستم", "TUN · System traffic"],
  helperPath: ["مسیر کامل sing-box", "Full path to sing-box"],
  linuxAdmin: [
    "این گزینه نسخهٔ رسمی sing-box را با تأیید مدیر سیستم برای کاربر شما نصب می‌کند و به آن CAP_NET_ADMIN می‌دهد. مسیر دستی هم قابل استفاده است.",
    "Setup installs official sing-box for your account with CAP_NET_ADMIN after administrator approval. You can also select a prepared copy manually.",
  ],
  windowsAdmin: [
    "برنامه را با دسترسی Administrator اجرا کنید و sing-box را انتخاب کنید.",
    "Run as administrator and select sing-box with gVisor support.",
  ],
  apply: ["ذخیره و راه‌اندازی مجدد", "Save and restart"],
  unknown: [
    "حالت فعال نامشخص است. برای تغییر، تنظیمات را باز کنید.",
    "Unknown active mode. Open settings to change it.",
  ],

  checking: ["بررسی وضعیت…", "Checking status…"],
  open: ["باز کردن کانفیگ", "Open config"],
  edit: ["ویرایش تنظیمات", "Settings"],
  fileLabel: ["فایل انتخاب‌شده", "Selected file"],
  validate: ["بررسی", "Validate"],
  restart: ["↻ راه‌اندازی مجدد", "↻ Restart"],
  start: ["شروع اتصال", "Start"],
  connection: ["اتصال فعال", "Active connection"],
  traffic: ["ترافیک زنده", "Live traffic"],
  period: ["۶۰ ثانیهٔ اخیر", "Last 60 seconds"],
  download: ["↓ دانلود", "↓ Download"],
  upload: ["↑ آپلود", "↑ Upload"],
  requests: ["درخواست‌ها", "Requests"],
  restartLogs: ["برای نمایش درخواست‌ها اتصال را دوباره راه‌اندازی کنید.", "Restart the connection to see requests."],
  events: ["رویدادها", "Events"],
  order: ["جدیدترین ابتدا", "Newest first"],
  pause: ["مکث", "Pause"],
  settings: ["تنظیمات اتصال", "Connection settings"],
  path: ["مسیر کامل Xray", "Full path to Xray"],
  browse: ["انتخاب فایل", "Browse"],
  link: ["لینک VLESS · WebSocket + TLS", "VLESS link · WebSocket + TLS"],
  show: ["نمایش", "Show"],
  installDns: ["نصب محافظ DNS برای TUN لینوکس", "Install Linux TUN DNS protection"],
  dnsInstalled: ["محافظ نصب شد. اتصال را دوباره راه‌اندازی کنید.", "Protection installed. Restart the connection."],
  useSni: ["استفاده از SNI جداگانه به جای نام میزبان WebSocket", "Use separate SNI instead of WebSocket host"],
  tlsNote: [
    "فقط WS با TLS و HTTP/1.1 اجرا می‌شود. پیش‌فرض TLS نام میزبان WebSocket است. ALPN سفارشی، ECH و اثر انگشت فقط در لینک ذخیره می‌شوند.",
    "Requires WS over TLS with HTTP/1.1. TLS defaults to the WebSocket host. Custom ALPN, ECH and fingerprint are stored in the link only.",
  ],
  port: ["پورت SOCKS5", "SOCKS5 port"],
  backend: ["موتور TLS", "TLS backend"],
  proxyNote: [
    "پراکسی فقط روی 127.0.0.1 و بدون رمز فعال می‌شود. برای اعمال تغییرات روی اتصال فعال، آن را دوباره راه‌اندازی کنید.",
    "The proxy listens on 127.0.0.1 without a password. Restart the active connection to apply changes.",
  ],
  save: ["بررسی و ذخیره", "Validate and save"],
  chart: ["نمودار سرعت دانلود و آپلود", "Download and upload speed"],
  close: ["بستن", "Close"],
  search: ["جستجو در لاگ", "Search logs"],
  stopped: ["متوقف", "Stopped"],
  legacy: ["نسخهٔ قبلی", "Older version"],
  ready: ["آماده", "Ready"],
  reconnecting: ["اتصال مجدد", "Reconnecting"],
  capacity: ["ظرفیت تکمیل", "At capacity"],
  stop: ["توقف", "Stop"],
  legacyNote: [
    "برای دیدن آمار، پس از انتخاب کانفیگ درست، سرویس را راه‌اندازی مجدد کنید. این کار اتصال‌های جاری را قطع می‌کند.",
    "Select the correct configuration and restart to enable statistics. This will disconnect active sessions.",
  ],
  server: ["سرور", "Server"],
  exitCountry: ["کشور خروجی", "Exit country"],
  latency: ["تأخیر درخواست", "Request latency"],
  probeAgain: ["سنجش مجدد", "Check again"],
  probing: ["در حال سنجش…", "Checking…"],
  probeFailed: ["ناموفق", "Unavailable"],
  sessions: ["نشست‌ها", "Sessions"],
  uptime: ["مدت فعالیت", "Uptime"],
  executable: ["فایل اجرایی", "Executable"],
  statusError: ["خطای وضعیت", "Status unavailable"],
  saved: ["تنظیمات ذخیره شد.", "Settings saved."],
  validated: [
    "Xray تنظیمات را تأیید کرد.",
    "Xray validated the configuration.",
  ],
  hide: ["پنهان", "Hide"],
  resume: ["ادامه", "Resume"],
};
const tr = (key) => messages[key][language === "fa" ? 0 : 1];
const $ = (id) => document.getElementById(id);
const invoke = window.__TAURI__.core.invoke;
const command = (action, data = null) => invoke("control", { action, data });
let selected,
  previous,
  running = false,
  busy = false,
  paused = false,
  logs = "",
  requests = [],
  showRequests = false,
  samples = [],
  polling = false;
let probeKey, probePending = false, probeGeneration = 0;
async function probe() {
  if (!probeKey || probePending) return;
  const generation = probeGeneration;
  probePending = true;
  $("probe").disabled = true;
  $("latency").textContent = tr("probing");
  try {
    const result = await invoke("connection_probe");
    if (generation !== probeGeneration) return;
    const flag = String.fromCodePoint(...[...result.country].map((c) => 127397 + c.charCodeAt(0)));
    $("country").textContent = flag + " " + result.country;
    $("latency").textContent = result.ms + " ms";
  } catch {
    if (generation === probeGeneration) {
      $("country").textContent = "—";
      $("latency").textContent = tr("probeFailed");
    }
  } finally {
    probePending = false;
    $("probe").disabled = !probeKey;
    if (generation !== probeGeneration && probeKey) probe();
  }
}
$("probe").onclick = probe;
const units = ["B", "KiB", "MiB", "GiB", "TiB"];
function size(n) {
  let i = 0;
  while (n >= 1024 && i < 4) {
    i++;
    n /= 1024;
  }
  return n.toFixed(i ? 1 : 0) + " " + units[i];
}
function graph() {
  const canvas = $("chart"),
    ctx = canvas.getContext("2d"),
    w = canvas.clientWidth,
    h = canvas.clientHeight,
    r = devicePixelRatio;
  canvas.width = w * r;
  canvas.height = h * r;
  ctx.scale(r, r);
  const max = Math.max(1024, ...samples.flatMap((s) => [s.up, s.down]));
  ctx.font = "11px monospace";
  ctx.direction = "ltr";
  for (let i = 0; i < 4; i++) {
    const y = 12 + (i * (h - 22)) / 3;
    ctx.fillStyle = "#b8cbdf";
    ctx.fillText(size((max * (3 - i)) / 3), 0, y + 3);
    ctx.fillStyle = "#d4e7ff26";
    ctx.fillRect(76, y, w - 76, 1);
  }
  for (const [key, color] of [
    ["down", "#72f6d4"],
    ["up", "#c4afff"],
  ]) {
    ctx.beginPath();
    samples.forEach((s) =>
      ctx.lineTo(
        w - ((samples.at(-1).time - s.time) * (w - 76)) / 60000,
        h - 10 - (s[key] * (h - 22)) / max,
      ),
    );
    ctx.lineWidth = 2;
    ctx.strokeStyle = color;
    ctx.stroke();
    if (samples.length > 1) {
      const fill = ctx.createLinearGradient(0, 0, 0, h);
      fill.addColorStop(0, color + "50");
      fill.addColorStop(1, color + "00");
      ctx.lineTo(w, h - 10);
      ctx.lineTo(
        w - ((samples.at(-1).time - samples[0].time) * (w - 76)) / 60000,
        h - 10,
      );
      ctx.fillStyle = fill;
      ctx.fill();
    }
  }
}
let noticeKey;
function notice(msg = "", key = null) {
  noticeKey = key;
  $("error").hidden = !msg;
  $("error").textContent = String(msg);
}
function lock(value) {
  busy = value;
  for (const id of [
    "edit",
    "open",
    "save",
    "toggle",
    "restart",
    "validate",
    "browse",
    "browseTun",
    "browseAssets",
    "getXray",
    "getSing",
    "setupTun",
    "proxy",
    "tun",
  ])
    $(id).disabled = value;
  $("restart").disabled = value || !running || !selected;
  $("validate").disabled = value || !selected;
  $("toggle").disabled = value || (!running && !selected);
}
function renderDetails(m) {
  running = !!m;
  if ($("settings").open) syncMode();
  const c = m?.connection;
  const key = m?.state === "ready" && c ? `${c.pid}:${c.socks}:${c.host}` : null;
  if (key !== probeKey) {
    probeKey = key;
    probeGeneration++;
    $("country").textContent = $("latency").textContent = "—";
    $("probe").disabled = !key || probePending;
    if (key) probe();
  }
  showMode(m);
  $("state").textContent = !m
    ? tr("stopped")
    : m.legacy
      ? tr("legacy")
      : {
          ready: tr("ready"),
          reconnecting: tr("reconnecting"),
          "at capacity": tr("capacity"),
        }[m.state] || m.state;
  $("state").classList.toggle("live", m?.state === "ready");
  $("toggle").textContent = running ? tr("stop") : tr("start");
  $("toggle").classList.toggle("stop", running);
  $("host").textContent = c?.host || "—";
  $("host").title = c?.host || "";
  $("legacy").textContent = m?.legacy ? tr("legacyNote") : "";
  const t = Math.floor((m?.uptime || 0) / 1000);
  const duration = [Math.floor(t / 3600), Math.floor(t / 60) % 60, t % 60]
    .map((x) => String(x).padStart(2, "0"))
    .join(":");
  $("facts").replaceChildren();
  for (const [label, value] of [
    [
      tr("mode"),
      c &&
        (c.mode === "tun" ? "TUN · " + (c.tun_engine || "sing-box") : "Proxy"),
    ],
    [tr("server"), c && c.address + ":" + c.port],
    ["SOCKS5", c && "127.0.0.1:" + c.socks],
    [tr("sessions"), c && m.active + " / " + m.limit],
    [tr("uptime"), c && duration],
    ["TLS", c?.backend],
    ["Xray PID", c?.pid],
    [tr("executable"), c?.xray],
  ]) {
    const dt = document.createElement("dt"),
      dd = document.createElement("dd");
    dt.textContent = label;
    dd.textContent = dd.title = value || "—";
    $("facts").append(dt, dd);
  }
}
function render(m) {
  renderDetails(m);
  const c = m?.connection;
  const elapsed = (m?.uptime - previous?.uptime) / 1000;
  const valid =
    c && previous?.connection?.pid === c.pid && elapsed > 0 && elapsed < 5;
  if (!valid) samples = [];
  const point = { time: m?.uptime };
  for (const key of ["down", "up"]) {
    point[key] = valid ? Math.max(0, (m[key] - previous[key]) / elapsed) : 0;
    $(key).textContent = valid ? size(point[key]) + "/s" : "—";
    $(key + "Total").textContent = c ? size(m[key]) : "";
  }
  if (c) samples.push(point);
  samples = samples.filter((s) => point.time - s.time <= 60000);
  previous = m;
  graph();
  lock(busy);
}
function logView() {
  const q = $("filter").value.toLowerCase();
  const source = showRequests ? requests?.join("\n") ?? tr("restartLogs") : logs;
  const lines = source
    .split("\n")
    .filter((l) => l && l.toLowerCase().includes(q));
  const output = lines.join("\n") || "—";
  if ($("logs").textContent !== output) $("logs").textContent = output;
}
async function refresh() {
  if (polling || busy) return;
  polling = true;
  try {
    const s = await invoke("snapshot");
    if (!busy) render(s.metrics);
    if (!paused) {
      logs = s.logs;
      requests = s.metrics ? s.metrics.requests : [];
      logView();
    }
  } catch (e) {
    notice(e);
    $("state").textContent = tr("statusError");
    $("toggle").disabled = true;
  } finally {
    polling = false;
  }
}
function showMode(m) {
  const mode = m
    ? m.connection?.mode || (m.legacy ? null : "proxy")
    : selected?.config.mode || "proxy";
  for (const key of ["proxy", "tun"])
    $(key).setAttribute("aria-pressed", String(mode === key));
  $("scope").textContent = tr(mode ? mode + "Label" : "unknown");
}
function syncMode() {
  const tun = $("mode").value === "tun";
  $("helper").hidden = !tun;
  $("installDns").hidden = !tun || selected?.windows;
  $("setupTun").hidden = !!selected?.windows;
  const native = $("engine").value === "xray";
  $("singFields").hidden = native;
  $("singBox").required = tun && !native;
  $("privileges").textContent = tr(
    selected?.windows ? "winHint" : native ? "nativeAdmin" : "linuxAdmin",
  );
  $("save").textContent = tr(restartNeeded() ? "apply" : "save");
}
function restartNeeded() {
  return (
    running &&
    ($("mode").value !== (previous?.connection?.mode || "proxy") ||
      ($("mode").value === "tun" &&
        $("engine").value !== (previous?.connection?.tun_engine || "sing-box")))
  );
}
$("mode").onchange = syncMode;
$("engine").onchange = syncMode;
for (const mode of ["proxy", "tun"])
  $(mode).onclick = () => {
    if (selected) edit(mode);
    else run("new");
  };
const categoryCache = new Map();
function resetCategories() {
  categoryCache.clear();
  for (const picker of $("rules").querySelectorAll(".categories")) picker.open = false;
}
$("assets").oninput = $("xray").oninput = resetCategories;

function setupCategories(row, kind, values) {
  const picker = row.querySelector(".categories");
  const search = picker.querySelector("input");
  const list = picker.querySelector(".categoryList");
  let categories = [];
  function render() {
    const query = search.value.trim().toLowerCase();
    const selected = new Set(values.value.toLowerCase().split(/[\s,،]+/));
    const items = document.createDocumentFragment();
    for (const name of categories) {
      if (!name.includes(query)) continue;
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = name;
      button.setAttribute("aria-pressed", String(selected.has(name)));
      items.append(button);
    }
    list.replaceChildren(items.childElementCount ? items : tr("noCategories"));
  }
  list.onclick = event => {
    const button = event.target.closest("button");
    if (!button) return;
    const name = button.textContent;
    const items = values.value.split(/[\s,،]+/).filter(Boolean);
    const add = button.getAttribute("aria-pressed") !== "true";
    values.value = (add ? [...items, name] : items.filter(v => v.toLowerCase() !== name)).join("\n");
    button.setAttribute("aria-pressed", String(add));
  };
  search.oninput = render;
  values.oninput = () => { if (picker.open) render(); };
  search.onkeydown = event => {
    if (event.key === "Enter") {
      event.preventDefault();
      list.querySelector("button")?.click();
    }
  };
  picker.ontoggle = async () => {
    if (!picker.open) return;
    search.value = "";
    search.placeholder = tr("searchCategory");
    search.disabled = true;
    list.textContent = tr("loadingCategories");
    const source = { kind: kind.value, assets: $("assets").value.trim(), xray: $("xray").value.trim() };
    const key = JSON.stringify(source);
    if (!categoryCache.has(key)) categoryCache.set(key, command("categories", source));
    const pending = categoryCache.get(key);
    try {
      const names = await pending;
      if (!picker.open || categoryCache.get(key) !== pending || kind.value !== source.kind) return;
      categories = names;
      render();
      search.disabled = false;
      search.focus();
    } catch (error) {
      if (categoryCache.get(key) !== pending) return;
      categoryCache.delete(key);
      list.textContent = String(error);
    }
  };
  return picker;
}

function addRule(rule = { kind: "domain", action: "direct", values: [] }) {
  const row = $("ruleTemplate").content.firstElementChild.cloneNode(true);
  const [kind, action] = row.querySelectorAll("select");
  const [up, down, remove] = row.querySelectorAll("button");
  const values = row.querySelector("textarea");
  for (const el of row.querySelectorAll("[data-text]"))
    el.textContent = tr(el.dataset.text);
  for (const el of row.querySelectorAll("[data-label]"))
    el.setAttribute("aria-label", tr(el.dataset.label));
  kind.value = rule.kind;
  action.value = rule.action;
  values.value = rule.values.join("\n");
  const picker = setupCategories(row, kind, values);
  kind.onchange = () => {
    picker.open = false;
    picker.hidden = !["geosite", "geoip"].includes(kind.value);
    values.placeholder = {
      domain: "example.com", geosite: "google", geoip: "ir", ip: "192.168.0.0/16",
    }[kind.value];
  };
  kind.onchange();
  action.onchange = syncMode;
  up.onclick = () => row.previousElementSibling?.before(row);
  down.onclick = () => row.nextElementSibling?.after(row);
  remove.onclick = () => {
    row.remove();
    syncMode();
  };
  $("rules").append(row);
}
$("addRule").onclick = () => {
  addRule();
  syncMode();
  $("rules").lastElementChild.querySelector("select").focus();
};
function edit(mode) {
  const c = selected.config;
  for (const id of ["xray", "vless", "backend", "socks"]) $(id).value = c[id];
  $("backend").options[1].disabled = selected.windows;
  $("problem").textContent = "";
  downloadState = null;
  displayDownload();
  $("vless").type = "password";
  $("show").textContent = tr("show");
  $("mode").value = mode || c.mode || "proxy";
  $("engine").value = c.tun_engine || "sing-box";
  $("dns").value = c.dns || "";
  $("assets").value = c.routing?.assets || "";
  resetCategories();
  $("rules").replaceChildren();
  for (const rule of c.routing?.rules || []) addRule(rule);
  showTab($("connectionTab"));
  $("singBox").value = c.sing_box || "";
  syncMode();
  $("settings").showModal();
}
let downloadState = null;
function displayDownload() {
  $("progress").textContent = downloadState
    ? [downloadState.core, downloadState.version, tr(downloadState.key)]
        .filter(Boolean)
        .join(" · ")
    : "";
}
async function download(core, setup = false) {
  if (busy) return;
  const input = $(core === "xray" ? "xray" : "singBox");
  lock(true);
  $("close").disabled = true;
  $("mode").disabled = true;
  $("engine").disabled = true;
  input.readOnly = true;
  $("problem").textContent = "";
  downloadState = { core, key: setup ? "preparing" : "downloading" };
  displayDownload();
  try {
    if (setup) {
      input.value = await command("setupTun", {
        core,
        path: input.value.trim(),
      });
      selected.config[core === "xray" ? "xray" : "sing_box"] = input.value;
      downloadState = { core, key: "enabled" };
      return;
    }
    const result = await command("download", core);
    input.value = result.path;
    selected.config[core === "xray" ? "xray" : "sing_box"] = input.value;
    downloadState = {
      core,
      version: result.version,
      key:
        !selected.windows &&
        (core === "sing-box" ||
          ($("mode").value === "tun" && $("engine").value === "xray"))
          ? "needsInstall"
          : "downloaded",
    };
  } catch (e) {
    downloadState = { core, key: setup ? "setupFailed" : "failed" };
    $("problem").textContent = String(e);
  } finally {
    input.readOnly = false;
    $("close").disabled = false;
    $("mode").disabled = false;
    $("engine").disabled = false;
    lock(false);
    displayDownload();
    refresh();
  }
}
$("settings").oncancel = (e) => {
  if (busy) e.preventDefault();
};
$("getXray").onclick = () => download("xray");
$("setupTun").onclick = () => download($("engine").value, true);
$("getSing").onclick = () => download("sing-box");
async function run(action, data) {
  lock(true);
  notice();
  try {
    const result = await command(
      action === "browseTun" ? "browse" : action,
      data,
    );
    if (["load", "open", "new"].includes(action) && result) {
      selected = result;
      $("file").textContent = $("file").title = result.path;
      if (result.resume && result.config.mode === "tun")
        await command(result.resume);
      if (action !== "load" || !result.config.vless) edit();
    } else if (action === "browse" && result) $("xray").value = result;
    else if (action === "browseAssets" && result) {
      $("assets").value = result;
      resetCategories();
    }
    else if (action === "browseTun" && result) $("singBox").value = result;
    else if (action === "save") {
      selected.config = data;
      $("settings").close();
      if (restartNeeded()) await command("restart");
      notice(tr("saved"), "saved");
    } else if (action === "validate") notice(tr("validated"), "validated");
  } catch (e) {
    if ($("settings").open) $("problem").textContent = String(e);
    else notice(e);
  } finally {
    lock(false);
    refresh();
  }
}
const settingsTabs = [$("connectionTab"), $("routeTab")];
function showTab(active) {
  for (const tab of settingsTabs) {
    tab.setAttribute("aria-selected", String(tab === active));
    tab.tabIndex = tab === active ? 0 : -1;
    $(tab.getAttribute("aria-controls")).hidden = tab !== active;
  }
}
for (const tab of settingsTabs) {
  tab.onclick = () => showTab(tab);
  tab.onkeydown = (event) => {
    if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
    event.preventDefault();
    const next = event.key === "Home" ? settingsTabs[0] : event.key === "End"
      ? settingsTabs[1] : settingsTabs.find(item => item !== tab);
    showTab(next);
    next.focus();
  };
}
$("form").addEventListener("invalid", event => {
  if ($("form").querySelector(":invalid") === event.target)
    showTab($("routes").contains(event.target) ? $("routeTab") : $("connectionTab"));
}, true);
let geoPath, geoError;
function geoStatus() {
  const parts = [];
  if (geoPath) {
    $("assets").placeholder = geoPath;
    parts.push(tr("geoReady"), geoPath.split(/[\\/]/).pop());
  }
  if ($("updateGeo").disabled) parts.push(tr("geoChecking"));
  if (geoError) parts.push(tr("geoFailed"), geoError);
  $("geoStatus").textContent = parts.join(" · ");
}
async function updateGeo() {
  if ($("updateGeo").disabled) return;
  $("updateGeo").disabled = true;
  geoError = null;
  geoStatus();
  try {
    const path = await command("updateGeo");
    if (path !== geoPath) resetCategories();
    geoPath = path;
  } catch (error) {
    geoError = String(error);
  } finally {
    $("updateGeo").disabled = false;
    geoStatus();
  }
}
$("updateGeo").onclick = updateGeo;
$("form").onsubmit = (e) => {
  e.preventDefault();
  run("save", {
    xray: $("xray").value.trim(),
    vless: $("vless").value.trim(),
    backend: $("backend").value,
    dns: $("dns").value.trim() || null,
    routing: {
      assets: $("assets").value.trim() || null,
      rules: Array.from($("rules").children, row => {
        const [kind, action] = row.querySelectorAll("select");
        const values = row.querySelector("textarea").value.trim().split(/[\s,،]+/).filter(Boolean);
        return { kind: kind.value, action: action.value, values };
      }),
    },
    ipv4_only: selected.config.ipv4_only || false,
    socks: Number($("socks").value),
    mode: $("mode").value,
    tun_engine: $("engine").value,
    sing_box: $("singBox").value.trim() || null,
  });
};
$("installDns").onclick = async () => {
  $("installDns").disabled = true;
  try {
    await command("installDns");
    $("problem").textContent = tr("dnsInstalled");
  } catch (e) {
    $("problem").textContent = String(e);
  } finally {
    $("installDns").disabled = false;
  }
};
const linkKeys = {type:"network", security:"security", sni:"sni", alpn:"alpn", echConfigList:"echConfigList", fp:"fp"};
function parseLink(value) {
  const url = new URL(value.trim());
  const fields = Object.fromEntries(url.searchParams);
  if (url.protocol !== "vless:" || url.password || !url.hostname) throw new Error();
  return { url, fields };
}
$("editLink").onclick = () => {
  try {
    const { url, fields } = parseLink($("vless").value);
    $("useSni").checked = fields.useSni === "1";
    $("extraFields").replaceChildren();
    for (const [key, id] of Object.entries(linkKeys)) $(id).value = fields[key] || "";
    for (const [key, value] of Object.entries(fields)) {
      if (Object.hasOwn(linkKeys, key) || ["host","path","encryption","useSni"].includes(key)) continue;
      const label = document.createElement("label"), input = document.createElement("input");
      label.textContent = key;
      input.dir = "ltr";
      input.dataset.key = key;
      input.value = value;
      label.append(input);
      $("extraFields").append(label);
    }
    $("address").value = url.hostname;
    $("serverPort").value = url.port || "443";
    $("uuid").value = url.username;
    $("wsHost").value = fields.host || "";
    $("wsHost").placeholder = fields.sni || url.hostname;
    $("wsPath").value = fields.path || "/";
    $("encryption").value = fields.encryption || "none";
    $("problem").textContent = "";
    $("linkDialog").showModal();
  } catch {
    $("problem").textContent = tr("invalidLink");
  }
};
$("cancelLink").onclick = () => $("linkDialog").close();
$("linkDialog").onclose = () => $("linkForm").reset();
$("linkForm").onsubmit = (event) => {
  event.preventDefault();
  const { url, fields } = parseLink($("vless").value);
  url.hostname = $("address").value;
  url.username = $("uuid").value;
  if ($("serverPort").value !== (url.port || "443")) url.port = $("serverPort").value;
  for (const [key, id, fallback] of [
    ["host", "wsHost", ""], ["path", "wsPath", "/"], ["encryption", "encryption", "none"],
  ]) {
    const value = $(id).value;
    if (value === (fields[key] ?? fallback)) continue;
    if (value) url.searchParams.set(key, value);
    else url.searchParams.delete(key);
  }
  const update = (key, value) => {
    if (value === (fields[key] ?? "")) return;
    if (value) url.searchParams.set(key, value);
    else url.searchParams.delete(key);
  };
  update("useSni", $("useSni").checked ? "1" : "");
  for (const [key, id] of Object.entries(linkKeys)) update(key, $(id).value);
  for (const input of $("extraFields").querySelectorAll("input")) update(input.dataset.key, input.value);
  $("vless").value = url.href;
  $("linkDialog").close();
};
$("show").onclick = () => {
  const v = $("vless");
  v.type = v.type === "text" ? "password" : "text";
  $("show").textContent = v.type === "text" ? tr("hide") : tr("show");
};
$("close").onclick = () => $("settings").close();
$("edit").onclick = () => (selected ? edit() : run("new"));
for (const id of ["open", "validate", "restart", "browse", "browseTun", "browseAssets"])
  $(id).onclick = () => run(id);
$("toggle").onclick = () => run(running ? "stop" : "start");
const logModes = $("logMode").querySelectorAll("button");
for (const button of logModes) {
  button.onclick = () => {
    showRequests = button.dataset.text === "requests";
    for (const mode of logModes)
      mode.setAttribute("aria-pressed", String(mode === button));
    $("logs").scrollTop = 0;
    logView();
  };
}
$("filter").oninput = logView;
$("pause").onclick = () => {
  paused = !paused;
  $("pause").textContent = paused ? tr("resume") : tr("pause");
};
function applyLanguage(next) {
  language = next;
  const fa = language === "fa";
  document.documentElement.lang = language;
  document.documentElement.dir = fa ? "rtl" : "ltr";
  for (const el of document.querySelectorAll("[data-text]"))
    el.textContent = tr(el.dataset.text);
  for (const el of document.querySelectorAll("[data-label]"))
    el.setAttribute("aria-label", tr(el.dataset.label));
  for (const button of document.querySelectorAll(".language")) {
    button.textContent = fa ? "English" : "فارسی";
    button.lang = fa ? "en" : "fa";
  }
  logView();
  geoStatus();
  $("filter").placeholder = tr("search") + "…";
  $("xray").placeholder = tr("executable");
  $("show").textContent = tr($("vless").type === "text" ? "hide" : "show");
  $("pause").textContent = tr(paused ? "resume" : "pause");
  if ($("settings").open) syncMode();
  displayDownload();
  if (noticeKey) notice(tr(noticeKey), noticeKey);
  if (previous === undefined) {
    $("state").textContent = tr("checking");
    $("toggle").textContent = tr("start");
  } else renderDetails(previous);
  graph();
}
for (const button of document.querySelectorAll(".language")) {
  button.onclick = () => {
    applyLanguage(language === "fa" ? "en" : "fa");
    try {
      localStorage.setItem("language", language);
    } catch {}
  };
}
let language = "fa";
try {
  if (localStorage.getItem("language") === "en") language = "en";
} catch {}
applyLanguage(language);
window.onresize = graph;
run("load").then(() => {
  geoPath = selected?.geo;
  updateGeo();
  setInterval(updateGeo, 24 * 60 * 60 * 1000);
});
setInterval(refresh, 1000);
