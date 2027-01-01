const messages = {
  directTest: ["تست دایرکت", "Test Direct"],
  testDomain: ["آدرس سایت", "Website address"],
  testRun: ["شروع تست", "Run tests"],
  onlyOob: ["فقط OOB", "OOB only"],
  testBase: ["بدون تنظیم اضافه", "No extras"],
  testEarly: ["ارسال جداگانهٔ ۶ بایت اول", "Send first 6 bytes separately"],
  testHint: ["هر روش به‌تنهایی و با گزینه‌های انتخابی تست می‌شود. هر پاسخ معتبر HTTPS، حتی با خطای HTTP، موفق محسوب می‌شود.", "Each method runs alone and with the selected options. Any valid HTTPS response counts as a pass, including HTTP errors."],
  testPrefix: ["۶ بایت اول", "First 6 bytes"],
  testUrgent: ["دادهٔ فوری TCP (OOB)", "TCP urgent data (OOB)"],
  testSplit: ["تقسیم رکورد TLS", "Split TLS record"],
  testMulti: ["چند رکورد TLS", "Multi-record TLS"],
  badDomain: ["یک دامنهٔ معتبر مثل youtube.com وارد کنید.", "Enter a valid domain such as youtube.com."],
  dnsProfileSaveHelp: ["DNS اختصاصی و محافظ TUN برای پروفایل فعلی با دکمهٔ ذخیرهٔ تنظیمات ثبت می‌شوند. سرویس رمزگذاری‌شده با دکمهٔ خودش برای کل برنامه ذخیره می‌شود.", "Save profile DNS and TUN protection with the settings Save button. The encrypted resolver has its own app-wide Save button."],
  dnsModeHelp: ["برای استفاده از DNS اختصاصی پروفایل، گزینهٔ تنظیمات قبلی را انتخاب کنید. برای DNS رمزگذاری‌شده، یکی از سرویس‌ها را انتخاب و ذخیره کنید. محافظ TUN تنظیم جداگانه‌ای است.", "Choose individual settings to use profile DNS. Select and save a provider for encrypted app-wide DNS. TUN protection is a separate setting."],
  dnsBadIps: ["از ۱ تا ۴ آدرس IP معتبر برای سرور وارد کنید.", "Enter 1 to 4 valid server IP addresses."],
  dnsDirectPolicy: ["برای دامنه‌های بدون IP، سیاست DNS پس از خاموش شدن DNS سراسری را هم فعال کنید.", "For unpinned domains, enable the DNS policy for when app DNS is turned off."],
  dnsFallback: ["استفاده از DNS سیستم فقط پس از غیرفعال کردن DNS سراسری", "Use system DNS only when app DNS is turned off"],
  dnsTitle: ["DNS رمزگذاری‌شده (DoH)", "Encrypted DNS (DoH)"],
  dnsScope: ["برای دسترسی مستقیم و همهٔ پروفایل‌های Xray. IPهای ثابت اولویت دارند. برای اعمال تغییر، اتصال‌های فعال را دوباره راه‌اندازی کنید.", "Applies to Direct and all Xray profiles. Fixed IPs take priority. Restart active connections to apply changes."],
  dnsProvider: ["سرویس DNS", "DNS provider"],
  dnsDefault: ["تنظیمات قبلی هر پروفایل و Direct", "Use individual profile and Direct settings"],
  dnsCustom: ["سفارشی", "Custom"],
  dnsUrl: ["نشانی کامل HTTPS", "HTTPS endpoint"],
  dnsIps: ["آدرس‌های سرور (۱ تا ۴ IP با فاصله یا ویرگول)", "Server addresses (1–4 IPs separated by commas or spaces)"],
  dnsSplit: ["تقسیم رکورد TLS برای اتصال مستقیم به DNS", "Split TLS records for direct DNS connections"],
  dnsSplitHelp: ["روی درخواست‌های Direct و یافتن IP سرور Xray اعمال می‌شود. در صورت خطا به DNS سیستم برنمی‌گردد.", "Used for Direct lookups and Xray server bootstrap. No fallback to system DNS."],
  dnsApply: ["ذخیرهٔ DNS برای کل برنامه", "Save app DNS"],
  dnsOverride: ["تنظیم سراسری تب DNS فعال است و اولویت دارد.", "The app-wide DNS setting takes priority."],
  dnsUpdated: ["ذخیره شد. اتصال‌های فعال را دوباره راه‌اندازی کنید.", "Saved. Restart active connections to apply."],
  dnsBadUrl: ["نشانی HTTPS با نام سرور و مسیر وارد کنید. فقط پورت ۴۴۳ و مسیر بدون پارامتر پشتیبانی می‌شود.", "Enter an HTTPS hostname and path on port 443 without query parameters."],
  aniXrayMethodLabel: ["روش اتصال Xray", "Xray connection method"],
  aniMssLabel: ["حداکثر اندازهٔ قطعهٔ TCP به بایت (MSS، آزمایشی)", "TCP MSS in bytes (experimental)"],
  aniMssHelp: ["خالی یعنی خاموش. برای تست ۹۶ را وارد کنید. با همهٔ روش‌های Direct قابل ترکیب است. مقادیر کوچک می‌توانند سرعت را کاهش دهند.", "Leave blank for system default. Try 96 alone or with any Direct method. Small values can reduce throughput."],
  aniMssInvalid: ["MSS باید عدد صحیح بین ۸۸ و ۱۴۶۰ باشد.", "Enter a whole MSS value from 88 to 1460."],
  aniDirectMethodLabel: ["روش اتصال مستقیم", "Direct connection method"],
  aniDefaultMethod: ["پیش‌فرض ANI", "ANI default"],
  aniRecordMethod: ["تقسیم رکورد TLS داخل SNI", "Split TLS record inside SNI"],
  aniWriteMethod: ["ارسال دو مرحله‌ای داخل SNI", "Split TCP write inside SNI"],
  aniXrayMethodHelp: ["برای Multi-record و SNI از پروکسی با TLS بومی و Fragment خاموش استفاده کنید. انتخاب دستی تا بستن برنامه می‌ماند.", "Multi-record and SNI methods require native TLS proxy mode with Fragment off and last until you close the app."],
  aniDirectMethodHelp: ["پس از ذخیره، Direct را از صفحهٔ اصلی شروع کنید. روش‌های SNI تا بستن برنامه می‌مانند.", "Save, then start Direct from the main screen. SNI methods last until the app closes."],
  aniMethodRestart: ["برای اعمال روش جدید، Xray را دوباره راه‌اندازی کنید.", "Restart Xray to apply the new method."],
  aniRecoveryUrgentLabel: ["استفاده از OOB برای Xray پس از قطع اتصال یا پایان مهلت TLS (فقط با Fragment خاموش)", "Use OOB for Xray after a TLS reset or timeout (Fragment must be off)"],
  aniRecoveryLabel: ["بازیابی خودکار اتصال Xray", "Automatic Xray recovery"],
  aniRecoveryHelp: ["برای همهٔ کانفیگ‌ها. اگر اتصال عادی با خطای قابل بازیابی روبه‌رو شود، یک بار دیگر تلاش می‌کند. تغییرات خودکار ذخیره می‌شوند.", "Applies to all profiles. Retry once after a recoverable setup failure. Changes save automatically."],
  aniReconnect: ["ذخیره شد. برای اعمال تغییر، اتصال Xray را دوباره راه‌اندازی کنید.", "Saved. Restart your Xray connection to apply."],
  aniDirectLabel: ["دسترسی مستقیم بدون Xray", "Direct Access without Xray"],
  aniDirectHelp: ["پروکسی محلی بدون رمز است و با خروج از برنامه متوقف می‌شود. فقط مقصدهای مورد اعتماد را وارد کنید.", "The local proxy has no authentication and stops when the app exits. Allow only trusted destinations."],
  aniListenHelp: ["آدرس محلی و پورت ۱۰۲۴ یا بالاتر. برای غیرفعال کردن هر پروتکل، کادر آن را خالی بگذارید.", "Use loopback and port 1024 or higher. Leave a listener blank to disable it."],
  aniAllLabel: ["اجازه به همهٔ دامنه‌های عمومی", "Allow all public domains"],
  aniUrgentLabel: ["روش TCP فوری روی SNI در لینوکس (OOB)", "Linux TCP urgent data at SNI (OOB)"],
  aniMultiLabel: ["تقسیم ClientHello به چند رکورد TLS", "Multi-record TLS"],
  aniPrefixHelp: ["فقط TLS بومی با Fragment خاموش. در روش OOB فقط هنگام تلاش مجدد اعمال می‌شود.", "Native TLS with Fragment off only. In OOB mode this applies only to the retry."],
  aniPrefixLabel: ["۶ بایت اول ClientHello را جدا بفرست و ۵ میلی‌ثانیه مکث کن", "Send the first 6 ClientHello bytes separately and pause for 5 ms"],
  aniRecordSizeLabel: ["اندازهٔ دادهٔ هر رکورد TLS (بایت)", "TLS record payload (bytes)"],
  aniRecordHelp: ["عدد صحیح از ۱ تا ۴۰۹۶، پیش‌فرض ۳۲. اگر اندازه از طول پیام بیشتر باشد، پیام تقسیم نمی‌شود.", "Enter 1–4096 whole bytes. Default 32. A message that fits in one record stays intact."],
  aniRecordInvalid: ["اندازهٔ رکورد باید عدد صحیح بین ۱ و ۴۰۹۶ باشد.", "Enter a whole record size from 1 to 4096."],
  aniSplitLabel: ["تقسیم پیام اولیهٔ TLS برای کاهش اختلال DPI", "Split the TLS ClientHello across records"],
  aniDnsLabel: ["استفاده از DNS سیستم برای نام‌های بدون IP", "Use system DNS for names without an IP"],
  aniHostLabel: ["مقصدهای مجاز", "Allowed destinations"],
  aniHostHelp: ["هر خط یک دامنه یا IP. آدرس‌های ثابت را با فاصله بعد از دامنه بنویسید. همهٔ پورت‌های مقصد مجاز خواهند بود.", "One host per line. Separate optional fixed IP addresses with spaces. All destination ports are allowed."],
  aniInvalid: ["حداقل یک مقصد و یک آدرس شنود وارد کنید. نام مقصدها نباید تکراری باشد.", "Enter a listener and at least one destination. Use each host only once."],
  directLogs: ["دایرکت", "Direct"],
  aniSave: ["ذخیره", "Save"],
  aniMissing: ["ابتدا تنظیمات Direct را در تب ANI ذخیره کنید.", "Save Direct settings in ANI first."],
  aniStart: ["شروع Direct", "Start Direct"],
  aniStarting: ["در حال شروع Direct", "Starting Direct"],
  aniPending: ["در حال توقف Direct", "Stopping Direct"],
  aniStop: ["توقف Direct", "Stop Direct"],
  advancedTab: ["پیشرفته", "Advanced"],
  performanceHelp: ["دانلود WebSocket را با بافر بزرگ‌تر و ارسال گروهی بهینه می‌کند. مصرف حافظه بیشتر می‌شود. روی XHTTP اثری ندارد.", "Batch WebSocket downloads with larger buffers. Uses more memory. No effect on XHTTP."],
  fragmentHelp: ["ارسال اولیهٔ TLS را به قطعات کوچک‌تر تقسیم می‌کند. فاصلهٔ بیشتر می‌تواند اتصال را کند کند.", "Split the first TLS write into smaller chunks. Longer intervals can slow connection setup."],
  chunkSize: ["اندازهٔ قطعه (بایت)", "Chunk size (bytes)"],
  chunkDelay: ["فاصله (میلی‌ثانیه)", "Interval (ms)"],
  muxHelp: ["چند جریان را روی یک اتصال VLESS منتقل می‌کند. سازگاری به سرور بستگی دارد.", "Share a VLESS connection across streams. Requires a compatible server."],
  tcpStreams: ["جریان‌های هم‌زمان TCP", "TCP concurrency"],
  udpStreams: ["جریان‌های هم‌زمان XUDP", "XUDP concurrency"],
  resetAdvanced: ["بازنشانی مقادیر پیش‌فرض", "Reset values to defaults"],
  configsTab: ["کانفیگ‌ها", "Configs"],
  configName: ["نام کانفیگ", "Config name"],
  configType: ["نوع", "Type"],
  configActions: ["عملیات", "Actions"],
  savedLinks: ["کانفیگ‌های ذخیره‌شده", "Saved configs"],
  pasteLinks: ["ورود از کلیپ‌بورد", "Import from clipboard"],
  switchHint: ["انتخاب، لینک را با تنظیمات فعلی ذخیره می‌کند و اتصال را شروع یا راه‌اندازی مجدد می‌کند.", "Selecting a link saves the current settings and starts or restarts the connection."],
  noLinks: ["هنوز کانفیگی ذخیره نشده است.", "No saved configs yet."],
  clipboardError: ["خواندن کلیپ‌بورد ممکن نشد. یک لینک VLESS کپی کنید.", "Could not read the clipboard. Copy a VLESS link."],
  importedLinks: ["تعداد کانفیگ‌های اضافه‌شده", "Configs added"],
  selectLink: ["انتخاب", "Select"],
  selectedLink: ["انتخاب‌شده", "Selected"],
  connectLink: ["اتصال", "Connect"],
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
  application: ["برنامه", "Application"],
  chooseApp: ["انتخاب فایل اجرایی", "Browse for executable"],
  appList: ["فهرست برنامه‌ها", "Application list"],
  searchApp: ["جستجوی برنامه یا مسیر", "Search application or path"],
  noApps: ["برنامه‌ای پیدا نشد", "No matching applications"],
  loadingApps: ["در حال دریافت فهرست برنامه‌ها…", "Loading applications…"],
  appHint: ["فایل اجرایی را انتخاب کنید یا در هر خط نام یک برنامه را بنویسید. برای کل سیستم از TUN با موتور Xray استفاده کنید. در حالت Proxy فقط ترافیک ارسالی به پروکسی بررسی می‌شود.", "Choose an executable or enter one executable name per line. Use Xray TUN for system-wide routing. Proxy mode only sees connections sent to the proxy."],
  viaProxy: ["از طریق VPN", "Via VPN"],
  direct: ["مستقیم (بدون VPN)", "Direct (no VPN)"],
  block: ["مسدود", "Block"],
  moveUp: ["اولویت بالاتر", "Move up"],
  moveDown: ["اولویت پایین‌تر", "Move down"],
  removeRule: ["حذف قانون", "Remove rule"],
  targets: ["مقصدها", "Destinations"],
  dns: ["DNS اختیاری · خالی بگذارید تا از DNS سیستم استفاده شود", "Optional DNS · Leave blank for system DNS"],
  editLink: ["ویرایش فیلدها", "Edit fields"],
  newLink: ["افزودن دستی", "Add manually"],
  editConfig: ["ویرایش متنی", "Edit text"],
  copyConfig: ["کپی کانفیگ", "Copy config"],
  copied: ["لینک کامل کپی شد.", "Full link copied."],
  copyFailed: ["کپی نشد. از ویرایش متنی استفاده کنید.", "Copy failed. Open the text editor to copy manually."],
  deleteConfig: ["حذف", "Delete"],
  deletePrompt: ["این کانفیگ از فهرست حذف شود؟", "Remove this config from the list?"],
  deleteCurrent: ["لینک از فهرست و فایل انتخاب‌شده پاک می‌شود و اتصال در حال اجرا متوقف می‌شود. ادامه می‌دهید؟", "This clears the link from the list and selected file and stops any running connection. Continue?"],
  saveLink: ["ذخیره", "Save"],
  chooseLink: ["ابتدا یک کانفیگ انتخاب کنید.", "Select a config first."],
  duplicateLink: ["این کانفیگ قبلاً ذخیره شده است.", "This config is already saved."],
  applyLink: ["اعمال در لینک", "Apply to link"],
  serverPort: ["پورت سرور", "Server port"],
  invalidLink: ["لینک VLESS با WS یا XHTTP روی TLS وارد کنید.", "Enter a VLESS link with WS or XHTTP over TLS."],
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
  sessionTotals: ["حجم مصرف این اتصال", "Session totals"],
  traffic: ["ترافیک زنده", "Live traffic"],
  period: ["۶۰ ثانیهٔ اخیر", "Last 60 seconds"],
  download: ["↓ دانلود", "↓ Download"],
  upload: ["↑ آپلود", "↑ Upload"],
  requests: ["درخواست‌ها", "Requests"],
  restartLogs: ["برای نمایش درخواست‌ها اتصال را دوباره راه‌اندازی کنید.", "Restart the connection to see requests."],
  logTitle: ["لاگ‌ها", "Logs"],
  resizeLogs: ["تغییر ارتفاع لاگ‌ها", "Resize log drawer"],
  events: ["رویدادها", "Events"],
  order: ["جدیدترین ابتدا", "Newest first"],
  pause: ["مکث", "Pause"],
  settings: ["تنظیمات اتصال", "Connection settings"],
  path: ["مسیر کامل Xray", "Full path to Xray"],
  browse: ["انتخاب فایل", "Browse"],
  link: ["لینک VLESS · WS / XHTTP + TLS", "VLESS link · WS / XHTTP + TLS"],
  show: ["نمایش", "Show"],
  allowLeaks: ["اتصال TUN بدون محافظ DNS را می‌پذیرم. ممکن است درخواست‌های DNS خارج از تونل ارسال شوند.", "Allow TUN without DNS protection. DNS queries may leave the tunnel."],
  noSystemd: ["محافظ به systemd نیاز دارد.", "Protection requires systemd."],
  noNft: ["nftables نصب نیست.", "nftables is missing."],
  noResolved: ["systemd-resolved غیرفعال است یا resolvectl نصب نیست.", "systemd-resolved is inactive or resolvectl is missing."],
  noGuard: ["سرویس محافظ نصب یا فعال نشده است.", "The protection service is missing or disabled."],
  noPkexec: ["برای نصب گرافیکی به pkexec نیاز است.", "Graphical setup requires pkexec."],
  dnsReady: ["محافظ DNS آماده است.", "DNS protection is ready."],
  dnsOff: ["محافظ DNS خاموش است. ممکن است DNS سفارشی روی کل سیستم اعمال نشود.", "DNS protection is off. Custom DNS may not apply system-wide."],
  dnsSetup: ["نصب با مجوز مدیر می‌تواند بسته‌های لازم را نصب و systemd-resolved را فعال کند و DNS سیستم را تغییر دهد.", "Setup may install missing packages, enable systemd-resolved and change system DNS with administrator approval."],
  dnsAgent: ["پنجرهٔ تأیید مدیر در دسترس نیست. عامل احراز هویت Polkit را اجرا کنید یا حالت پروکسی را انتخاب کنید.", "No administrator prompt is available. Start a Polkit agent or choose Proxy."],
  installDns: ["نصب محافظ DNS برای TUN لینوکس", "Install Linux TUN DNS protection"],
  dnsInstalled: ["محافظ نصب شد. اتصال را دوباره راه‌اندازی کنید.", "Protection installed. Restart the connection."],
  useSni: ["استفاده از SNI جداگانه به جای HTTP Host", "Use separate SNI instead of HTTP Host"],
  tlsNote: [
    "WS و XHTTP روی TLS و HTTP/1.1 اجرا می‌شوند. XHTTP از packet-up و SNI لینک استفاده می‌کند. در WS گواهی با اعتماد سیستم بررسی می‌شود و ECH، pcs و اثر انگشت اعمال نمی‌شوند. در XHTTP با ECH یا pcs، هستهٔ Xray مسئول TLS است.",
    "WS and XHTTP use TLS over HTTP/1.1. XHTTP uses packet-up and the link SNI. WS uses system trust and ignores ECH, pcs and fingerprint. XHTTP with ECH or pcs uses Xray TLS.",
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
function command(action, data = null) {
  const method = action === "aniStart" ? savedMethod :
    ["start", "restart"].includes(action) ? $("aniXrayMethod").value : "";
  let chosen = ["sni-write", "sni-record"].includes(method) ? method : null;
  if (["start", "restart"].includes(action) && method === "multi") {
    const size = $("aniXrayRecordSize").valueAsNumber;
    if (!Number.isInteger(size) || size < 1 || size > 4096) throw new Error(tr("aniRecordInvalid"));
    chosen = "multi-record:" + size;
  }
  return invoke("control", { action, data, method: chosen });
}
let selected,
  previous,
  running = false,
  busy = false,
  paused = false,
  logs = "",
  requests = [],
  logMode = "events", directLogs = "",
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
    "pasteLinks",
    "newLink",
    "getXray",
    "getSing",
    "setupTun",
    "proxy",
    "tun",
  ])
    $(id).disabled = value;
  for (const button of $("linkList").querySelectorAll("button")) button.disabled = value;
  $("restart").disabled = value || !running || !selected;
  $("validate").disabled = value || !selected;
  $("toggle").disabled = value || (!running && !selected);
}
function renderDetails(m) {
  running = !!m;
  $("toggleTest").hidden = running;
  if (running && !$("testPanel").hidden) showLogs(false);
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
  if (m) $("state").textContent = "Xray · " + $("state").textContent;
  if (aniRunning || aniPending) $("state").textContent = (m ? $("state").textContent + " + " : "") +
    (aniPending ? tr(aniPending) : "Direct · " + tr("ready"));
  $("state").classList.toggle("live", aniRunning || m?.state === "ready");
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
        (c.mode === "tun" ? "TUN · " + (c.tun_engine || "sing-box") + (c.allow_dns_leaks && !selected?.windows ? " · DNS ⚠" : "") : "Proxy"),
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
    $(key + "Total").textContent = c ? size(m[key]) : "—";
  }
  if (c) samples.push(point);
  samples = samples.filter((s) => point.time - s.time <= 60000);
  previous = m;
  graph();
  lock(busy);
}
function logView() {
  const q = $("filter").value.toLowerCase();
  const source = logMode === "directLogs" ? directLogs : logMode === "requests" ? requests?.join("\n") ?? tr("restartLogs") : logs;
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
    const epoch = aniEpoch;
    const status = await command("aniStatus");
    if (!aniBusy && epoch === aniEpoch) {
      aniRunning = status.phase === "Running";
      aniPending = status.phase === "Starting" ? "aniStarting" : status.phase === "CleanupPending" ? "aniPending" : "";
      renderAni();
    }
    if (!paused) { directLogs = status.logs; logView(); }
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
const dnsPresets = {
  cloudflare: ["cloudflare-dns.com", "1.1.1.1", "1.0.0.1"],
  google: ["dns.google", "8.8.8.8", "8.8.4.4"],
  quad9: ["dns.quad9.net", "9.9.9.9", "149.112.112.112"],
};
let appDnsActive = false;
function reflectResolver(value) {
  appDnsActive = !!value;
  const label = $("aniDns").parentElement.querySelector("span");
  label.dataset.text = appDnsActive ? "dnsFallback" : "aniDnsLabel";
  label.textContent = tr(label.dataset.text);
  for (const el of document.querySelectorAll(".dnsOverride")) el.hidden = !appDnsActive;
  $("aniDns").disabled = !!encryptedDns || $("aniAll").checked;
}
function fillResolver() {
  const choice = $("resolverChoice").value;
  $("dns").disabled = choice !== "default";
  $("resolverOptions").hidden = choice === "default";
  $("resolverUrl").readOnly = $("resolverIps").readOnly = choice !== "custom";
  if (dnsPresets[choice]) {
    const [name, ...ips] = dnsPresets[choice];
    $("resolverUrl").value = "https://" + name + "/dns-query";
    $("resolverIps").value = ips.join(", ");
  }
  $("resolverResult").textContent = "";
}
function readResolver() {
  if ($("resolverChoice").value === "default") return null;
  const url = /^https:\/\/([a-z0-9.-]+)(?::443)?(\/[a-z0-9_.~/-]*)$/i.exec($("resolverUrl").value.trim());
  if (!url) throw tr("dnsBadUrl");
  const addresses = $("resolverIps").value.trim().split(/[\s,،]+/).filter(Boolean);
  if (!addresses.length || addresses.length > 4 || addresses.some(ip => !/^[0-9a-f:.]+$/i.test(ip)))
    throw tr("dnsBadIps");
  return { name: url[1].toLowerCase(), path: url[2], split: $("resolverSplit").checked, addresses };
}
let resolverRequest = 0;
async function appDnsAction(save) {
  const request = ++resolverRequest;
  const result = $("resolverResult");
  $("resolverFields").disabled = true;
  result.classList.remove("failed");
  try {
    const value = save ? await command("saveAppDns", readResolver()) : await command("appDns");
    if (request !== resolverRequest) return;
    reflectResolver(value);
    const match = Object.entries(dnsPresets).find(([, [name, ...ips]]) =>
      value?.name === name && value.path === "/dns-query" && value.addresses.join() === ips.join());
    $("resolverChoice").value = value ? match?.[0] || "custom" : "default";
    $("resolverUrl").value = value ? "https://" + value.name + value.path : "";
    $("resolverIps").value = value?.addresses.join(", ") || "";
    $("resolverSplit").checked = value?.split ?? true;
    fillResolver();
    if (save) {
      result.textContent = tr("dnsUpdated");
      refreshDns();
    }
  } catch (error) {
    result.classList.add("failed");
    result.textContent = String(error);
  } finally {
    if (request === resolverRequest) $("resolverFields").disabled = false;
  }
}
$("resolverChoice").onchange = fillResolver;
$("saveResolver").onclick = () => appDnsAction(true);
let dnsIssues = null;
let dnsRequest = 0;
function renderDns() {
  const off = $("allowLeaks").checked;
  const install = !off && dnsIssues?.length && !dnsIssues.includes("noSystemd") && !dnsIssues.includes("noPkexec");
  $("installDns").hidden = !install;
  $("dnsStatus").textContent = off ? tr("dnsOff") : !dnsIssues ? "" :
    dnsIssues.length ? [...dnsIssues, ...(install ? ["dnsSetup"] : [])].map(tr).join(" ") : tr("dnsReady");
}
async function refreshDns() {
  const request = ++dnsRequest;
  dnsIssues = null;
  renderDns();
  if (selected?.windows || $("mode").value !== "tun" || $("allowLeaks").checked) return;
  try {
    const issues = await command("dnsStatus", !!$("dns").value.trim());
    if (request === dnsRequest) dnsIssues = issues;
  } catch (e) {
    if (request === dnsRequest) $("problem").textContent = String(e);
  }
  renderDns();
}
$("allowLeaks").onchange = () => { syncMode(); refreshDns(); };
$("dns").addEventListener("change", refreshDns);
$("mode").addEventListener("change", refreshDns);
function syncMode() {
  const tun = $("mode").value === "tun";
  $("helper").hidden = !tun;
  $("dnsPanel").hidden = !tun || selected?.windows;
  renderDns();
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
    (JSON.stringify(readAdvanced()) !== JSON.stringify(advancedValues(previous?.connection)) ||
      $("mode").value !== (previous?.connection?.mode || "proxy") ||
      ($("mode").value === "tun" &&
        ($("engine").value !== (previous?.connection?.tun_engine || "sing-box") ||
          (!selected.windows && $("allowLeaks").checked !== !!previous?.connection?.allow_dns_leaks))))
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
  const isApp = () => kind.value === "process";
  const basename = path => path.split(/[\\/]/).pop();
  const entries = () => isApp()
    ? values.value.split("\n").map(v => v.trim()).filter(Boolean)
    : values.value.split(/[\s,،]+/).filter(Boolean);
  const normalize = value => isApp() && !selected?.windows ? value : value.toLowerCase();
  function render() {
    const query = search.value.trim().toLowerCase();
    const chosen = new Set(entries().map(normalize));
    const items = document.createDocumentFragment();
    for (const name of categories) {
      if (!name.toLowerCase().includes(query)) continue;
      const button = document.createElement("button");
      button.type = "button";
      button.dataset.value = name;
      button.textContent = isApp() ? basename(name) + " — " + name : name;
      button.setAttribute("aria-pressed", String(chosen.has(normalize(name))));
      items.append(button);
    }
    list.replaceChildren(items.childElementCount ? items : tr(isApp() ? "noApps" : "noCategories"));
  }
  list.onclick = event => {
    const button = event.target.closest("button");
    if (!button) return;
    const name = button.dataset.value;
    const items = entries();
    const add = button.getAttribute("aria-pressed") !== "true";
    values.value = (add ? [...items, name] : items.filter(v => normalize(v) !== normalize(name))).join("\n");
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
    search.placeholder = tr(search.dataset.label);
    search.disabled = true;
    list.textContent = tr(isApp() ? "loadingApps" : "loadingCategories");
    const source = { kind: kind.value, assets: $("assets").value.trim(), xray: $("xray").value.trim() };
    const key = isApp() ? picker : JSON.stringify(source);
    if (isApp()) categoryCache.set(key, command("applications"));
    else if (!categoryCache.has(key)) categoryCache.set(key, command("categories", source));
    const pending = categoryCache.get(key);
    try {
      const names = await pending;
      if (!picker.open || categoryCache.get(key) !== pending || kind.value !== source.kind) return;
      if (isApp()) categoryCache.delete(key);
      categories = isApp() ? names.sort((a, b) => basename(a).localeCompare(basename(b))) : names;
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
  const apps = row.querySelector(".appPicker");
  apps.querySelector("button").onclick = async () => {
    try {
      const path = await command("browseApp");
      if (!path || kind.value !== "process") return;
      const paths = new Set(values.value.split("\n").filter(Boolean));
      paths.add(path);
      values.value = [...paths].join("\n");
      values.oninput();
    } catch (error) {
      $("problem").textContent = String(error);
    }
  };
  kind.onchange = () => {
    const process = kind.value === "process";
    apps.hidden = !process;
    const block = action.querySelector('[value="block"]');
    block.disabled = block.hidden = process;
    if (process && action.value === "block") action.value = "vpn";
    values.dataset.label = process ? "application" : "targets";
    values.setAttribute("aria-label", tr(values.dataset.label));
    picker.open = false;
    picker.hidden = !process && !["geosite", "geoip"].includes(kind.value);
    const summary = picker.querySelector("summary");
    summary.dataset.text = process ? "appList" : "chooseCategory";
    summary.textContent = tr(summary.dataset.text);
    const search = picker.querySelector("input");
    search.dataset.label = process ? "searchApp" : "searchCategory";
    search.setAttribute("aria-label", tr(search.dataset.label));
    values.placeholder = {
      process: selected?.windows ? "firefox.exe" : "firefox",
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
  appDnsAction(false);
  for (const id of ["xray", "vless", "backend", "socks"]) $(id).value = c[id];
  $("backend").options[1].disabled = selected.windows;
  $("problem").textContent = "";
  downloadState = null;
  displayDownload();
  $("mode").value = mode || c.mode || "proxy";
  $("engine").value = c.tun_engine || "sing-box";
  loadAdvanced(c);
  $("dns").value = c.dns || "";
  $("allowLeaks").checked = !selected.windows && c.allow_dns_leaks === true;
  refreshDns();
  $("assets").value = c.routing?.assets || "";
  resetCategories();
  $("rules").replaceChildren();
  for (const rule of c.routing?.rules || []) addRule(rule);
  showTab(c.vless || mode ? $("connectionTab") : $("configsTab"));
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
async function run(action, data, activate = false) {
  lock(true);
  notice();
  try {
    const config = selected?.config;
    if (["start", "restart"].includes(action) && config?.mode === "tun" &&
        !selected.windows && !config.allow_dns_leaks &&
        (await command("dnsStatus", !!config.dns)).length) {
      edit();
      return;
    }
    const result = await command(
      action === "browseTun" ? "browse" : action,
      data,
    );
    if (["load", "open", "new"].includes(action) && result) {
      selected = result;
      showConfigName();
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
      $("vless").value = data.vless;
      showConfigName();
      $("settings").close();
      if (activate || restartNeeded()) {
        if (!selected.windows && data.mode === "tun" && !data.allow_dns_leaks &&
            (await command("dnsStatus", !!data.dns)).length) {
          edit();
          return;
        }
        await command(running ? "restart" : "start");
      }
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
function advancedValues(c = {}) {
  return {
    performance: c.performance ?? false,
    fragment: { enabled: false, size: 64, interval_ms: 2, ...c.fragment },
    mux: { enabled: false, concurrency: 8, xudp_concurrency: 16, ...c.mux },
  };
}
function loadAdvanced(c) {
  const {performance, fragment, mux} = advancedValues(c);
  $("performance").checked = performance;
  $("fragment").checked = fragment.enabled;
  $("chunkSize").value = fragment.size;
  $("chunkDelay").value = fragment.interval_ms;
  $("mux").checked = mux.enabled;
  $("tcpStreams").value = mux.concurrency;
  $("udpStreams").value = mux.xudp_concurrency;
  syncAdvanced();
}
function readAdvanced() {
  return {
    performance: $("performance").checked,
    fragment: { enabled: $("fragment").checked, size: Number($("chunkSize").value), interval_ms: Number($("chunkDelay").value) },
    mux: { enabled: $("mux").checked, concurrency: Number($("tcpStreams").value), xudp_concurrency: Number($("udpStreams").value) },
  };
}
function syncAdvanced() {
  for (const id of ["fragment", "mux"]) {
    const group = $(id + "Fields");
    group.disabled = !$(id).checked;
    if (group.disabled) {
      for (const input of group.querySelectorAll("input")) {
        if (!input.value || input.validity.rangeOverflow || input.validity.rangeUnderflow || input.validity.stepMismatch)
          input.value = input.defaultValue;
      }
    }
  }
  syncMode();
}
$("advanced").oninput = syncAdvanced;
$("resetAdvanced").onclick = () => loadAdvanced({fragment:{enabled:$("fragment").checked}, mux:{enabled:$("mux").checked}});
let encryptedDns;
let aniBusy = false, aniRunning = false, aniLoaded = false, aniPending = "", aniEpoch = 0;
let savedMethod = "", savedXray = "", hasDirect = false;
let xrayPrefix, directPrefix;
function refreshPrefix() {
  $("aniXrayPrefix").checked = xrayPrefix ?? ["urgent", "sni-write", "sni-record"].includes($("aniXrayMethod").value);
  $("aniDirectPrefix").checked = directPrefix ?? ["split", "sni-write", "sni-record"].includes($("aniDirectMethod").value);
}
function renderAni() {
  const locked = aniBusy || !aniLoaded;
  $("aniRecovery").disabled = locked;
  $("aniXrayMethod").disabled = locked || !$("aniRecovery").checked;
  $("aniXrayRecordRow").hidden = $("aniXrayMethod").value !== "multi";
  $("aniXrayRecordSize").disabled = $("aniXrayMethod").disabled || $("aniXrayRecordRow").hidden;
  $("aniFields").disabled = $("aniSave").disabled = locked || aniRunning || aniPending;
  $("aniDirectMethod").disabled = false;
  $("aniXrayPrefix").disabled = $("aniXrayMethod").disabled;
  $("aniRecordRow").hidden = $("aniRecordSize").disabled = $("aniDirectMethod").value !== "multi";
  $("aniToggle").disabled = aniBusy || aniPending || (!aniLoaded && !aniRunning);
  $("aniToggle").textContent = tr(aniPending || (aniRunning ? "aniStop" : "aniStart"));
  $("aniToggle").classList.toggle("stop", aniRunning);
}
function directSettings() {
  const hosts = Object.create(null);
  for (const line of $("aniHosts").value.split("\n")) {
    if (!line.trim()) continue;
    const [host, ...ips] = line.trim().toLowerCase().split(/\s+/);
    if (Object.hasOwn(hosts, host)) throw tr("aniInvalid");
    hosts[host] = ips;
  }
  const socks5 = $("aniSocks").value.trim() || null;
  const http_connect = $("aniHttp").value.trim() || null;
  if ((!$("aniAll").checked && !Object.keys(hosts).length) || !(socks5 || http_connect)) throw tr("aniInvalid");
  if (appDnsActive && !encryptedDns && !$("aniDns").checked && Object.entries(hosts).some(([host, ips]) => !ips.length && /[a-z]/i.test(host) && !host.includes(":"))) {
    throw tr("dnsDirectPolicy");
  }
  const record = $("aniRecordSize");
  if (!record.disabled && !record.validity.valid) throw tr("aniRecordInvalid");
  const mss = $("aniMss");
  if (!mss.validity.valid) throw tr("aniMssInvalid");
  return { split_prefix: $("aniDirectPrefix").checked, record_size: record.disabled || record.valueAsNumber === 32 ? undefined : record.valueAsNumber, tcp_mss: mss.value === "" ? undefined : mss.valueAsNumber, socks5, http_connect, hosts, encrypted_dns: encryptedDns, all_domains: $("aniAll").checked, split_hello: ["split", "multi"].includes($("aniDirectMethod").value), multi_record: $("aniDirectMethod").value === "multi" || undefined, urgent_sni: $("aniDirectMethod").value === "urgent", system_dns: $("aniDns").checked };
}
async function aniAction(action) {
  if (aniBusy) return;
  ++aniEpoch;
  aniBusy = true;
  $("directSaved").textContent = "";
  if (action === "ani") aniLoaded = false;
  if (action === "aniStart" || action === "aniStop") {
    aniPending = action === "aniStart" ? "aniStarting" : "aniPending";
    renderDetails(previous);
  }
  renderAni();
  $("aniError").textContent = "";
  $("aniNotice").textContent = "";
  try {
    const data = action === "aniSave" ? directSettings() :
      action === "aniRecoveryPrefix" ? $("aniXrayPrefix").checked :
      action === "aniRecoveryUrgent" ? $("aniXrayMethod").value === "urgent" :
      action === "aniRecovery" ? $("aniRecovery").checked : null;
    const result = await command(action, data);
    aniRunning = result.running;
    aniPending = result.lifecycle === "CleanupPending" ? "aniPending" : "";
    if (action === "ani") {
      const d = result.config.direct;
      $("aniRecovery").checked = result.config.recovery;
      $("aniXrayMethodRow").hidden = !!selected?.windows;
      for (const option of $("aniDirectMethod").options)
        option.hidden = !!selected?.windows && !["", "split", "multi"].includes(option.value);
      hasDirect = !!d;
      $("testOobRow").hidden = $("testMssRow").hidden = $("aniMssRow").hidden = !!selected?.windows;
      directPrefix = d?.split_prefix ?? (d?.oob_split_prefix ? true : undefined);
      xrayPrefix = result.config.recovery_split_prefix;
      $("aniRecordSize").value = d?.record_size ?? 32;
      $("aniMss").value = d?.tcp_mss ?? "";
      savedXray = result.config.recovery_urgent ? "urgent" : savedXray === "urgent" ? "" : savedXray;
      savedMethod = d?.multi_record ? "multi" : d?.split_hello ? "split" : d?.urgent_sni ? "urgent" :
        ["split", "multi", "urgent"].includes(savedMethod) ? "" : savedMethod;
      $("aniDirectMethod").value = savedMethod;
      $("aniXrayMethod").value = result.config.recovery ? savedXray : "";
      refreshPrefix();
      $("aniSocks").value = d ? d.socks5 || "" : "127.0.0.1:1080";
      $("aniHttp").value = d ? d.http_connect || "" : "127.0.0.1:8080";
      encryptedDns = d?.encrypted_dns;
      $("aniDns").checked = d ? !!d.system_dns : appDnsActive;
      $("aniAll").checked = !!d?.all_domains;
      $("aniDns").disabled = !!encryptedDns || $("aniAll").checked;
      $("aniHosts").value = Object.entries(d?.hosts || {}).map(([host, ips]) => [host, ...ips].join(" ")).join("\n");
      aniLoaded = true;
    } else if (action === "aniSave") {
      directPrefix = data.split_prefix;
      hasDirect = true;
      savedMethod = $("aniDirectMethod").value;
      $("directSaved").textContent = tr("saved");
    } else if (action.startsWith("aniRecovery")) {
      if (action === "aniRecoveryUrgent") savedXray = $("aniXrayMethod").value;
      $("aniXrayMethod").value = result.config.recovery ? savedXray : "";
      xrayPrefix = result.config.recovery_split_prefix;
      refreshPrefix();
      $("aniNotice").textContent = tr(running ? "aniReconnect" : "saved");
    } else {
      notice();
      renderDetails(previous);
    }
  } catch (e) {
    if (action === "aniStart" || action === "aniStop") {
      aniPending = "";
      renderDetails(previous);
    }
    if (action === "aniRecovery") $("aniRecovery").checked = !$("aniRecovery").checked;
    if (action === "aniRecoveryUrgent") $("aniXrayMethod").value = savedXray;
    if (action.startsWith("aniRecovery")) refreshPrefix();
    $("aniError").textContent = String(e);
    if (!$("settings").open) notice(String(e));
  } finally {
    ++aniEpoch;
    aniBusy = false;
    renderAni();
  }
}
$("aniXrayMethod").onchange = () => {
  const value = $("aniXrayMethod").value;
  refreshPrefix();
  renderAni();
  if (value === "urgent" || savedXray === "urgent") return aniAction("aniRecoveryUrgent");
  savedXray = value;
  $("aniNotice").textContent = running ? tr("aniMethodRestart") : "";
};
$("aniXrayRecordSize").oninput = () => {
  $("aniNotice").textContent = $("aniXrayRecordSize").validity.valid ?
    (running ? tr("aniMethodRestart") : "") : tr("aniRecordInvalid");
};
$("aniXrayPrefix").onchange = () => aniAction("aniRecoveryPrefix");
$("aniDirectPrefix").onchange = () => { directPrefix = $("aniDirectPrefix").checked; };
$("aniDirectMethod").onchange = () => { refreshPrefix(); renderAni(); };
$("aniFields").oninput = () => { $("directSaved").textContent = ""; };
$("aniAll").onchange = () => {
  $("aniDns").disabled = !!encryptedDns || $("aniAll").checked;
  if (!encryptedDns && $("aniAll").checked) $("aniDns").checked = true;
};
$("aniRecovery").onchange = () => aniAction("aniRecovery");
$("aniSave").onclick = () => aniAction("aniSave");
$("aniToggle").onclick = () => {
  if (!aniRunning && !hasDirect) {
    edit();
    showTab($("aniTab"));
    $("aniError").textContent = tr("aniMissing");
    return;
  }
  aniAction(aniRunning ? "aniStop" : "aniStart");
};
$("aniPanel").onkeydown = event => {
  if (event.key === "Enter" && event.target.tagName === "INPUT") event.preventDefault();
};
const settingsTabs = [$("connectionTab"), $("configsTab"), $("routeTab"), $("advancedTab"), $("appDnsTab"), $("aniTab")];
function showTab(active) {
  $("save").hidden = active === $("configsTab") || active === $("aniTab");
  if (active === $("aniTab")) aniAction("ani");
  if (active === $("configsTab")) loadLinks();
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
      ? settingsTabs.at(-1) : settingsTabs[(settingsTabs.indexOf(tab) +
        ((event.key === "ArrowRight") !== (language === "fa") ? 1 : -1) + settingsTabs.length) % settingsTabs.length];
    showTab(next);
    next.focus();
  };
}
$("form").addEventListener("invalid", event => {
  if ($("form").querySelector(":invalid") === event.target)
    showTab($("advanced").contains(event.target) ? $("advancedTab") : $("routes").contains(event.target) ? $("routeTab") : $("connectionTab"));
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
  if (busy || !$("configs").hidden || !$("aniPanel").hidden) return;
  if (!$("vless").value) {
    showTab($("configsTab"));
    $("problem").textContent = tr("chooseLink");
    return;
  }
  run("save", formValues());
};
function formValues() {
  return {
    ...readAdvanced(),
    xray: $("xray").value.trim(),
    vless: $("vless").value.trim(),
    backend: $("backend").value,
    dns: $("dns").value.trim() || null,
    routing: {
      assets: $("assets").value.trim() || null,
      rules: Array.from($("rules").children, row => {
        const [kind, action] = row.querySelectorAll("select");
        const input = row.querySelector("textarea").value;
        const values = kind.value === "process"
          ? input.split("\n").map(line => line.trim()).filter(Boolean)
          : input.split(/[\s,،]+/).filter(Boolean);
        return { kind: kind.value, action: action.value, values };
      }),
    },
    ipv4_only: selected.config.ipv4_only || false,
    socks: Number($("socks").value),
    mode: $("mode").value,
    tun_engine: $("engine").value,
    allow_dns_leaks: !selected.windows && $("allowLeaks").checked,
    sing_box: $("singBox").value.trim() || null,
  };
}
$("installDns").onclick = async () => {
  $("installDns").disabled = true;
  try {
    await command("installDns");
    $("problem").textContent = tr("dnsInstalled");
  } catch (e) {
    $("problem").textContent = String(e).includes("No authentication agent found") ? tr("dnsAgent") : String(e);
  } finally {
    await refreshDns();
    $("installDns").disabled = false;
  }
};
let links = [];
let linkRequest = 0;
function linkInfo(link) {
  const {url, fields} = parseLink(link);
  if (!url.username || !["ws", "xhttp", "splithttp"].includes(fields.type) || fields.security !== "tls")
    throw new Error(tr("invalidLink"));
  let name = url.hash.slice(1);
  try { name = decodeURIComponent(name); } catch {}
  return {name: name.trim() || url.hostname, type: fields.type === "ws" ? "WS" : "XHTTP"};
}
function showConfigName() {
  const file = $("file");
  file.title = selected.path;
  try { file.textContent = linkInfo(selected.config.vless).name; }
  catch { file.textContent = selected.path; }
}
async function copyConfig(link) {
  try {
    if (selected.windows) await navigator.clipboard.writeText(link);
    else await invoke("copy_link", {link});
    $("linkFeedback").textContent = tr("copied");
  } catch { $("linkFeedback").textContent = tr("copyFailed"); }
}
let originalLink = "";
function openRaw(link, deleting = false) {
  originalLink = link;
  const active = link && selected.config.vless.trim() === link;
  $("rawTitle").textContent = deleting ? linkInfo(link).name : tr(link ? "editConfig" : "newLink");
  $("rawFields").hidden = $("rawLink").disabled = deleting;
  $("rawLink").value = deleting ? "" : link;
  $("deleteHint").hidden = !deleting;
  $("deleteHint").textContent = tr(active ? "deleteCurrent" : "deletePrompt");
  $("rawError").textContent = "";
  $("rawSubmit").textContent = tr(deleting ? "deleteConfig" : active && running ? "apply" : "saveLink");
  $("rawDialog").showModal();
  if (deleting) $("rawCancel").focus();
  else $("rawLink").focus();
}
$("newLink").onclick = () => openRaw("");
$("rawCancel").onclick = () => $("rawDialog").close();
$("rawDialog").oncancel = event => { if (busy) event.preventDefault(); };
$("rawDialog").onclose = () => { $("rawLink").value = originalLink = ""; };
$("rawForm").onsubmit = async event => {
  event.preventDefault();
  await saveLink(originalLink, $("rawLink").value.trim(), $("rawDialog"), $("rawError"), $("rawLink").disabled);
};
async function saveLink(old, link, dialog, error, deleting = false) {
  if (busy) return;
  const active = old && selected.config.vless.trim() === old;
  if (!deleting) {
    try {
      if (/\r|\n/.test(link)) throw new Error();
      linkInfo(link);
    } catch { error.textContent = tr("invalidLink"); return; }
    if (old === link) { dialog.close(); return; }
    if (links.includes(link) || link === selected.config.vless.trim()) {
      error.textContent = tr("duplicateLink");
      return;
    }
  }
  ++linkRequest;
  lock(true);
  for (const button of dialog.querySelectorAll("button")) button.disabled = true;
  $("problem").textContent = $("linkFeedback").textContent = "";
  try {
    const restart = active && running && !deleting;
    if (active && deleting && running) await command("stop");
    if (active && !deleting) await command("save", {...selected.config, vless: link});
    links = await command("changeLink", {old, link});
    if (active) {
      selected.config.vless = $("vless").value = link;
      showConfigName();
    }
    dialog.close();
    renderLinks();
    if (restart) await command("restart");
  } catch (e) {
    (dialog.open ? error : $("problem")).textContent = String(e);
  } finally {
    for (const button of dialog.querySelectorAll("button")) button.disabled = false;
    lock(false);
    refresh();
  }
}
function renderLinks() {
  const list = $("linkList");
  list.replaceChildren();
  const current = selected?.config.vless?.trim();
  const items = new Set(links);
  if (current) items.add(current);
  for (const link of items) {
    let info;
    try { info = linkInfo(link); } catch { continue; }
    const row = list.insertRow();
    const name = row.insertCell();
    const title = document.createElement("bdi");
    title.textContent = title.title = info.name;
    if (link === current) {
      row.className = "currentLink";
      row.setAttribute("aria-current", "true");
      const badge = document.createElement("span");
      badge.textContent = "✓ ";
      badge.title = tr("selectedLink");
      name.append(badge);
    }
    name.append(title);
    row.insertCell().textContent = info.type;
    {
      const button = document.createElement("button");
      button.type = "button";
      button.disabled = busy;
      button.textContent = tr(link !== current ? "selectLink" : running ? "restart" : "connectLink");
      button.onclick = async () => {
        if (busy) return;
        if (!$("form").reportValidity()) return;
        const values = {...formValues(), vless: link};
        lock(true);
        try {
          const keep = [link];
          if (current && current.startsWith("vless://")) keep.push(current);
          links = await command("addLinks", keep);
          await run("save", values, true);
        } catch (e) { $("problem").textContent = String(e); }
        finally { lock(false); }
      };
      button.setAttribute("aria-label", button.textContent + " · " + info.name);
      row.insertCell().append(button);
    }
    const actions = row.insertCell();
    actions.className = "configActions";
    for (const [key, handler] of [
      ["copyConfig", () => copyConfig(link)],
      ["editLink", () => openFields(link)],
      ["editConfig", () => openRaw(link)],
      ["deleteConfig", () => openRaw(link, true)],
    ]) {
      const button = document.createElement("button");
      button.type = "button";
      button.disabled = busy;
      button.textContent = tr(key);
      button.setAttribute("aria-label", tr(key) + " · " + info.name);
      button.onclick = handler;
      actions.append(button);
    }
  }
  if (!list.rows.length) {
    const empty = list.insertRow().insertCell();
    empty.colSpan = 4;
    empty.textContent = tr("noLinks");
  }
}
async function loadLinks() {
  const request = ++linkRequest;
  $("linkFeedback").textContent = "";
  renderLinks();
  try {
    const saved = await command("links");
    if (request === linkRequest) { links = saved; renderLinks(); }
  } catch (e) { $("problem").textContent = String(e); }
}
$("pasteLinks").onclick = async () => {
  if (busy) return;
  lock(true);
  ++linkRequest;
  $("problem").textContent = $("linkFeedback").textContent = "";
  try {
    let text;
    try {
      text = selected.windows ? await navigator.clipboard.readText() : await invoke("clipboard_text");
    } catch { throw tr("clipboardError"); }
    const rows = [...new Set(text.split(/\r?\n/).map(line => line.trim()).filter(Boolean))];
    try {
      if (!rows.length) throw new Error();
      rows.forEach(linkInfo);
    } catch { throw tr("invalidLink"); }
    const before = new Set(await command("links"));
    before.add(selected.config.vless?.trim());
    links = await command("addLinks", rows);
    $("linkFeedback").textContent = tr("importedLinks") + " · " + rows.filter(link => !before.has(link)).length;
    renderLinks();
  } catch (e) { $("problem").textContent = String(e); }
  finally { lock(false); }
};
const linkKeys = {type:"network", security:"security", sni:"sni", alpn:"alpn", ech:"echConfigList", pcs:"pcs", fp:"fp"};
function parseLink(value) {
  const url = new URL(value.trim());
  const fields = Object.fromEntries(url.searchParams);
  if (url.protocol !== "vless:" || url.password || !url.hostname) throw new Error();
  return { url, fields };
}
let fieldSource = "";
$("editLink").onclick = () => openFields($("rawLink").value);
function openFields(link) {
  try {
    const { url, fields } = parseLink(link);
    fieldSource = link;
    $("fieldError").textContent = "";
    const restart = running && selected.config.vless.trim() === link;
    $("fieldSubmit").textContent = tr($("rawDialog").open ? "applyLink" : restart ? "apply" : "saveLink");
    $("useSni").checked = fields.useSni === "1" || (fields.useSni == null && ["xhttp","splithttp"].includes(fields.type));
    $("extraFields").replaceChildren();
    for (const [key, id] of Object.entries(linkKeys)) $(id).value = fields[key] || "";
    $("echConfigList").value = fields.ech || fields.echConfigList || "";
    for (const [key, value] of Object.entries(fields)) {
      if (Object.hasOwn(linkKeys, key) || ["host","path","encryption","useSni","echConfigList"].includes(key)) continue;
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
    $("rawError").textContent = "";
    $("linkDialog").showModal();
  } catch {
    $($("rawDialog").open ? "rawError" : "linkFeedback").textContent = tr("invalidLink");
  }
}
$("cancelLink").onclick = () => $("linkDialog").close();
$("linkDialog").oncancel = event => { if (busy) event.preventDefault(); };
$("linkDialog").onclose = () => {
  fieldSource = "";
  $("linkForm").reset();
  $("extraFields").replaceChildren();
};
$("linkForm").onsubmit = async event => {
  event.preventDefault();
  if (busy) return;
  const { url, fields } = parseLink(fieldSource);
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
  update("useSni", $("useSni").checked ? "1" : ["xhttp","splithttp"].includes($("network").value) ? "0" : "");
  for (const [key, id] of Object.entries(linkKeys)) update(key, $(id).value);
  url.searchParams.delete("echConfigList");
  for (const input of $("extraFields").querySelectorAll("input")) update(input.dataset.key, input.value);
  if ($("rawDialog").open) {
    $("rawLink").value = url.href;
    $("linkDialog").close();
  } else {
    await saveLink(fieldSource, url.href, $("linkDialog"), $("fieldError"));
  }
};
$("close").onclick = () => $("settings").close();
$("edit").onclick = () => (selected ? edit() : run("new"));
for (const id of ["open", "validate", "restart", "browse", "browseTun", "browseAssets"])
  $(id).onclick = () => run(id);
$("toggle").onclick = () => run(running ? "stop" : "start");
const drawer = $("logDrawer");
const grip = $("logResize");
const toggleLogs = $("toggleLogs");
function setDrawerHeight(height) {
  const max = Math.floor(innerHeight - document.querySelector("header").offsetHeight);
  const min = Math.min(190, max);
  const size = Math.round(Math.max(min, Math.min(height, max)));
  drawer.style.height = size + "px";
  grip.setAttribute("aria-valuemin", min);
  grip.setAttribute("aria-valuemax", max);
  grip.setAttribute("aria-valuenow", size);
}
const toggleTest = $("toggleTest");
const panel = $("testPanel");
let testGeneration = 0;
function showLogs(open, test = false) {
  const previousButton = panel.hidden ? toggleLogs : toggleTest;
  if (!test) {
    testGeneration++;
    if ($("testRun").disabled) $("testResults").replaceChildren();
  }
  panel.hidden = !test;
  drawer.classList.toggle("testing", test);
  drawer.setAttribute("aria-labelledby", test ? "toggleTest" : "toggleLogs");
  grip.setAttribute("aria-controls", test ? "testPanel" : "logs");
  drawer.inert = !open;
  toggleLogs.setAttribute("aria-expanded", String(open && !test));
  toggleTest.setAttribute("aria-expanded", String(open && test));
  if (open) {
    setDrawerHeight(test ? Math.max(drawer.offsetHeight, 490) : drawer.offsetHeight);
    (test ? $("testHost") : grip).focus();
  } else (previousButton.hidden ? toggleLogs : previousButton).focus();
}
toggleLogs.onclick = () => showLogs(drawer.inert || !panel.hidden);
toggleTest.onclick = () => panel.hidden ? showLogs(true, true) : showLogs(false);
$("closeTest").onclick = $("closeLogs").onclick = () => showLogs(false);

function testDomain(input) {
  const value = input.trim() || "youtube.com";
  const url = new URL(/^https?:\/\//i.test(value) ? value : "https://" + value);
  const host = url.hostname.replace(/\.$/, "");
  if (url.username || url.password || url.port || host.length > 253 ||
      !host.includes(".") || /^\d+(\.\d+)+$/.test(host) ||
      host.split(".").some(label => !/^[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?$/.test(label)))
    throw new Error("Invalid domain");
  return host;
}
$("useTestMss").onchange = () => {
  const field = $("testMss");
  field.disabled = !$("useTestMss").checked;
  if (!field.disabled) {
    if (!field.value) field.value = "96";
    field.focus();
    field.select();
  }
};
$("testOptions").oninput = $("testHost").oninput = () => $("testResults").replaceChildren();
$("testForm").onsubmit = async event => {
  event.preventDefault();
  if (running || panel.hidden || $("testRun").disabled) return;
  const input = $("testHost");
  const results = $("testResults");
  let host;
  try { host = testDomain(input.value); }
  catch { results.textContent = tr("badDomain"); input.focus(); return; }
  input.value = host;
  const generation = ++testGeneration;
  const mssValue = $("useTestMss").checked ? $("testMss").valueAsNumber : null;
  const variants = [{ mss: null, early: false }];
  if ($("testEarly").checked) variants.push({ mss: null, early: true });
  if (Number.isInteger(mssValue))
    variants.push(...variants.map(v => ({ ...v, mss: mssValue })));
  const methods = Array.from($("aniDirectMethod").options)
    .filter(o => !o.hidden && (!$("testOob").checked || o.value === "urgent"))
    .sort((a, b) => Number(b.value === "urgent") - Number(a.value === "urgent"));
  $("testOptions").disabled = input.disabled = $("testRun").disabled = true;
  results.replaceChildren();
  const queue = methods.flatMap(option => variants.map(({ mss, early }) => {
    const row = document.createElement("div");
    const label = document.createElement("span");
    label.dataset.text = ({ urgent: "testUrgent", split: "testSplit", multi: "testMulti" })[option.value] || option.dataset.text;
    label.textContent = tr(label.dataset.text);
    const status = document.createElement("strong");
    status.dir = "ltr";
    status.textContent = "—";
    const title = document.createElement("div");
    const detail = document.createElement("small");
    if (early || !mss) {
      const variant = document.createElement("span");
      variant.dataset.text = early ? "testPrefix" : "testBase";
      variant.textContent = tr(variant.dataset.text);
      detail.append(variant);
    }
    if (mss) {
      const size = document.createElement("bdi");
      size.dir = "ltr";
      size.textContent = "MSS " + mss;
      if (early) detail.append(" + ");
      detail.append(size);
    }
    title.append(label, detail);
    row.append(title, status);
    results.append(row);
    return { mode: option.value || "default", row, status, early, mss };
  }));
  async function nextTest() {
    while (queue.length && generation === testGeneration) {
      const { mode, row, status, mss, early } = queue.shift();
      status.textContent = "…";
      try {
        const { code, ms } = await command("directTest", { host, mode, mss, early });
        const timing = document.createElement("small");
        timing.textContent = ms + " ms · HTTP " + code;
        status.replaceChildren("PASS", timing);
        status.className = "passed";
      } catch (error) {
        status.textContent = "FAILED";
        status.className = "failed";
        const reason = document.createElement("small");
        reason.dir = "auto";
        reason.textContent = String(error).replace(/^Error: /, "");
        status.append(reason);
      }
    }
  }
  try { await Promise.all([nextTest(), nextTest()]); }
  finally { $("testOptions").disabled = input.disabled = $("testRun").disabled = false; }
};
document.addEventListener("keydown", event => {
  if (event.key === "Escape" && !drawer.inert && !document.querySelector("dialog[open]"))
    showLogs(false);
});
let dragOffset;
grip.onpointerdown = event => {
  if (event.button !== 0 || !event.isPrimary) return;
  grip.setPointerCapture(event.pointerId);
  dragOffset = event.clientY - drawer.getBoundingClientRect().top;
};
grip.onpointermove = event => {
  if (grip.hasPointerCapture(event.pointerId))
    setDrawerHeight(innerHeight - event.clientY + dragOffset);
};
grip.onkeydown = event => {
  if (!["ArrowUp", "ArrowDown"].includes(event.key)) return;
  event.preventDefault();
  setDrawerHeight(drawer.offsetHeight + (event.key === "ArrowUp" ? 24 : -24));
};
setDrawerHeight(innerHeight * 0.42);
window.addEventListener("resize", () => setDrawerHeight(drawer.offsetHeight));

const logModes = $("logMode").querySelectorAll("button");
for (const button of logModes) {
  button.onclick = () => {
    logMode = button.dataset.text;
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
  $("pause").textContent = tr(paused ? "resume" : "pause");
  if ($("settings").open) syncMode();
  renderAni();
  if (!$("configs").hidden) renderLinks();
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
  aniAction("ani");
  geoPath = selected?.geo;
  updateGeo();
  setInterval(updateGeo, 24 * 60 * 60 * 1000);
});
setInterval(refresh, 1000);
