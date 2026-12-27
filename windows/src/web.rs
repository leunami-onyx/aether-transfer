pub const INDEX_HTML: &str = r##"<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Aether Transfer</title>
<link rel="icon" href="/favicon.ico" sizes="any">
<link rel="apple-touch-icon" href="/logo.png">
<style>
*{box-sizing:border-box}body{margin:0;font-family:Segoe UI,system-ui,sans-serif;background:#0f1622;color:#e8eef7}
header{padding:14px 18px;background:#16202f;display:flex;flex-wrap:wrap;gap:10px;align-items:center}
h1{font-size:19px;margin:0 14px 0 0}h1 span{color:#2dd4bf}
input,select,button{background:#1d2a3d;color:#e8eef7;border:1px solid #31435c;border-radius:8px;padding:8px 11px;font-size:14px}
button{cursor:pointer}button:hover{background:#273952}button:disabled{opacity:.45;cursor:default}
.primary{background:#0d9488;border-color:#0d9488;color:#fff;font-weight:600}
main{padding:14px 18px;max-width:1180px;margin:0 auto}
#crumbs{margin:4px 0 12px;font-size:14px;display:flex;flex-wrap:wrap;gap:5px;align-items:center}
#crumbs button{padding:5px 9px;background:#16202f}#crumbs button.cur{border-color:#2dd4bf;color:#2dd4bf;font-weight:600}
#nav{display:flex;flex-wrap:wrap;gap:8px;align-items:center;padding:10px 18px;background:#111b29;border-bottom:1px solid #223148}
#nav .sep{width:1px;height:24px;background:#31435c;margin:0 2px}
#nav button.active{background:#0d9488;border-color:#0d9488;color:#fff;font-weight:700}
#quick{display:flex;flex-wrap:wrap;gap:7px;align-items:center;margin:0 0 10px}
#quick .lbl{color:#9fb3c8;font-size:13px;font-weight:600}
.chip{padding:5px 9px;border-radius:999px;font-size:13px;max-width:320px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.chip .x{color:#f87171;margin-left:5px}
#help{display:none;background:#16202f;border:1px solid #31435c;border-radius:10px;padding:11px 14px;margin:0 0 12px;font-size:13px;color:#c7d5e6}
kbd{background:#0f1622;border:1px solid #40536d;border-bottom-width:2px;border-radius:5px;padding:1px 6px;font-family:inherit}
table{width:100%;border-collapse:collapse;background:#141e2c;border-radius:10px;overflow:hidden}
th,td{padding:9px 11px;text-align:left;border-bottom:1px solid #223148;font-size:14px}
th{color:#9fb3c8;font-weight:600}tr:hover td{background:#18263a}
.name{cursor:pointer}.name:hover{color:#2dd4bf}.dir{color:#fbbf24}
.meta{color:#9fb3c8;white-space:nowrap}.acts button{padding:5px 9px;font-size:13px;margin-left:5px}
#status{margin:10px 0;color:#9fb3c8;font-size:13px;min-height:18px}
#viewer{display:none;position:fixed;inset:0;background:rgba(5,8,13,.94);z-index:9;padding:18px;text-align:center}
#viewer img,#viewer video{max-width:96vw;max-height:84vh;border-radius:8px}
#viewer .bar{margin-bottom:10px;display:flex;gap:8px;justify-content:center;flex-wrap:wrap}
#login{display:none;max-width:360px;margin:12vh auto;background:#16202f;padding:26px;border-radius:14px;text-align:center}
#login input{font-size:24px;letter-spacing:8px;text-align:center;width:190px}
.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(150px,1fr));gap:12px}
.card{background:#141e2c;border-radius:10px;padding:8px;cursor:pointer}
.card img,.card .ph{width:100%;height:105px;object-fit:cover;border-radius:7px;background:#1d2a3d;display:flex;align-items:center;justify-content:center;font-size:34px}
.card div{font-size:12px;margin-top:6px;word-break:break-all}
.card{position:relative}.card .selBox{position:absolute;top:7px;left:7px;width:19px;height:19px;z-index:2;accent-color:#0d9488}
.card.picked{outline:2px solid #2dd4bf}tr.picked td{background:#123a3a!important}
.selBox{width:17px;height:17px;accent-color:#0d9488;cursor:pointer}
#selBar{display:none;gap:8px;align-items:center;flex-wrap:wrap;background:#123a3a;border:1px solid #0d9488;border-radius:10px;padding:8px 11px;margin:0 0 11px;font-size:14px}
@media(max-width:640px){.hideS{display:none}th,td{padding:8px 6px}}
/* ===== Identitas visual web profile: hitam kosmik, pixel retro,
   orbit brush, aksen oranye/biru, mono uppercase, sudut tegas ===== */
:root{--paper:#F2F0EA;--ink:#121210;--muted:#9A978E;--line:#2A2A27;
--blue:#4D7CFE;--accent:#FF3B12;--black:#0E0E0D}
body{background:
 radial-gradient(1px 1px at 12% 22%,#fff8 50%,transparent 51%),
 radial-gradient(1px 1px at 78% 12%,#fff7 50%,transparent 51%),
 radial-gradient(2px 2px at 88% 64%,#fff6 50%,transparent 51%),
 radial-gradient(1px 1px at 34% 78%,#fff6 50%,transparent 51%),
 radial-gradient(1px 1px at 58% 38%,#fff5 50%,transparent 51%),
 radial-gradient(900px 520px at 88% -10%,#1E4FD833,transparent 60%),
 radial-gradient(700px 460px at -10% 110%,#FF3B121f,transparent 60%),
 var(--black);background-attachment:fixed;color:var(--paper);
 font-family:Inter,system-ui,"Segoe UI",sans-serif;min-height:100vh}
body::before{content:"";position:fixed;right:-190px;top:-190px;width:460px;height:460px;
 border:2px solid #F2F0EA2b;border-radius:50%;pointer-events:none;z-index:0;
 box-shadow:0 0 0 52px transparent,0 0 0 54px #F2F0EA14,0 0 0 118px transparent,0 0 0 120px #F2F0EA0d}
body::after{content:"";position:fixed;right:38px;top:64px;width:13px;height:13px;
 background:var(--accent);pointer-events:none;z-index:0;box-shadow:-128px 118px 0 -3px var(--blue),-238px 34px 0 -4px var(--paper)}
header,#nav{position:relative;z-index:1;background:rgba(14,14,13,.88);backdrop-filter:blur(10px)}
header{border-bottom:1px solid var(--line)}
#nav{background:rgba(18,18,16,.82);border-bottom:1px solid var(--line)}
main{position:relative;z-index:1;max-width:1280px}
h1{font-weight:900;letter-spacing:-.03em;text-transform:uppercase}
h1 span{color:var(--accent)}
input,select,button{background:#1A1A18;color:var(--paper);border:1px solid #3a3a36;border-radius:2px}
button{font-family:Consolas,"JetBrains Mono",monospace;font-size:12px;letter-spacing:.06em;text-transform:uppercase}
button:hover{background:var(--paper);color:var(--ink);border-color:var(--paper)}
button:disabled:hover{background:#1A1A18;color:var(--paper)}
.primary{background:var(--accent);border-color:var(--accent);color:#fff}
.primary:hover{background:#fff;color:var(--ink);border-color:#fff}
#nav button.active{background:var(--paper);border-color:var(--paper);color:var(--ink)}
#crumbs button{background:rgba(26,26,24,.9)}
#crumbs button.cur{border-color:var(--accent);color:#FF7A5C}
table{background:rgba(20,20,19,.92);border:1px solid var(--line);border-radius:2px}
th{color:var(--muted);font-family:Consolas,monospace;font-size:11px;letter-spacing:.12em;text-transform:uppercase}
th,td{border-bottom:1px solid #242422}
tr:hover td{background:#22221f}
tr.picked td{background:#3a1c12!important}
.name:hover{color:#FF7A5C}.dir{color:#FFB59F}
.meta{color:var(--muted)}
.card{background:rgba(20,20,19,.94);border:1px solid var(--line);border-radius:2px}
.card img,.card .ph{border-radius:2px;background:#1A1A18}
.card.picked{outline:2px solid var(--accent)}
.selBox{accent-color:var(--accent)}
#selBar{background:#2a140d;border-color:var(--accent);border-radius:2px}
#help,#login{background:rgba(20,20,19,.96);border:1px solid var(--line);border-radius:2px;color:#D8D4CA}
#quick .lbl{font-family:Consolas,monospace;text-transform:uppercase;letter-spacing:.12em;font-size:11px}
.chip{border-radius:2px}
kbd{background:#000;border-color:#444;border-radius:2px}
#status{font-family:Consolas,monospace;font-size:12px;letter-spacing:.05em}
@media(max-width:1366px){main{padding:12px 14px}#colHead .colWrap{padding:0 14px}header,#nav{padding-left:14px;padding-right:14px}}
@media(prefers-reduced-motion:reduce){*{animation:none!important;transition:none!important}}
/* Polish 0.1.3: hierarki, komponen seragam, state jelas */
header{gap:8px}header h1{margin-right:18px}
header input,header select,header button,#nav button{min-height:38px}
#q{min-width:220px;flex:0 1 300px}
button{transition:background .12s,color .12s,border-color .12s}
button:focus-visible,input:focus-visible,select:focus-visible{outline:2px solid var(--blue);outline-offset:2px}
#nav{gap:7px}#driveBtns{display:inline-flex;gap:7px;flex-wrap:wrap}
#crumbs{font-family:Consolas,monospace;font-size:12.5px}
#crumbs button{min-height:32px}
table{border-collapse:separate;border-spacing:0}

thead th{background:#171714}
table{table-layout:fixed}
table th:nth-child(1),table td:nth-child(1){width:42px}
table th:nth-child(3),table td:nth-child(3){width:110px}
table th:nth-child(4),table td:nth-child(4){width:190px}
table th:nth-child(5),table td:nth-child(5){width:130px}
th,td{padding:10px 12px;vertical-align:middle}
td.name{font-weight:550;word-break:break-word}
.badge{display:inline-block;min-width:38px;text-align:center;padding:3px 6px;margin-right:8px;
 border:1px solid #3a3a36;background:#1A1A18;color:var(--muted);
 font-family:Consolas,monospace;font-size:10px;font-weight:700;letter-spacing:.08em;vertical-align:1px}
.badge.bHeif{color:#FF7A5C;border-color:#6e2a18}
.acts button{min-width:92px;min-height:34px}
.grid{grid-template-columns:repeat(auto-fill,minmax(168px,1fr));gap:14px}
.card{padding:10px;transition:border-color .12s,transform .12s}
.card:hover{border-color:#55534c}
.card img,.card .ph{height:118px}
.card .ph{font-family:Consolas,monospace}
.card .cname{font-size:12.5px;line-height:1.35;min-height:34px;word-break:break-word}
.empty{border:1px dashed #44423c;background:rgba(20,20,19,.88);padding:34px 22px;text-align:center;
 display:flex;flex-direction:column;gap:7px;color:var(--muted)}
.empty b{color:var(--paper);font-size:16px}
.phBig{display:inline-block;border:1px solid #6e2a18;color:#FF7A5C;padding:26px 34px;
 font-family:Consolas,monospace;font-weight:800;letter-spacing:.18em}
#viewer{background:rgba(8,8,7,.96)}
#viewer .bar{align-items:center}#vName{font-family:Consolas,monospace;font-size:13px;word-break:break-all}
#login{border-top:3px solid var(--accent);box-shadow:0 24px 70px #000a}
#login h1{font-size:30px}
#pin{background:#0B0B0A;border-color:#44423c;border-radius:2px;padding:10px 6px}
.chip{min-height:32px}
#selBar{position:sticky;top:10px;z-index:3;box-shadow:0 12px 34px #0008}
@media(max-width:760px){#q{min-width:150px;flex:1}header h1{width:100%}.acts button{min-width:78px}}
#more{text-align:center;padding:18px 0 30px}
#more button{min-height:42px;padding:10px 22px}
#more .meta{display:block;margin-bottom:10px;font-family:Consolas,monospace;font-size:12px}
.card .ph.folderPh{color:var(--blue);background:linear-gradient(160deg,#1d2a44,#141414)}
.card .ph.folderPh svg{width:64px;height:64px}

.nameCell{display:flex;align-items:center;gap:12px;min-height:48px}
.nameCell .nm{min-width:0;word-break:break-word}
.listThumb,.listPh{width:56px;height:40px;flex:0 0 56px;object-fit:cover;
 background:#1A1A18;border:1px solid var(--line);border-radius:2px;
 display:flex;align-items:center;justify-content:center;
 font-family:Consolas,monospace;font-size:10px;font-weight:700;
 letter-spacing:.08em;color:var(--muted)}
.listPh.folderPh{color:var(--blue);background:linear-gradient(160deg,#1d2a44,#141414)}
.listPh svg{width:24px;height:24px}
.listPh.bHeif{color:#FF7A5C}




#dock{position:sticky;top:0;z-index:6;background:rgba(14,14,13,.94);
 backdrop-filter:blur(12px);border-bottom:1px solid var(--line);
 box-shadow:0 14px 34px #0009}
#dock header,#dock #nav{position:static;background:transparent;backdrop-filter:none}
#dock header{border-bottom:1px solid #242422;padding:10px 18px;
 flex-wrap:nowrap;overflow-x:auto;scrollbar-width:thin}
#dock #nav{padding:8px 18px;flex-wrap:nowrap;overflow-x:auto;scrollbar-width:thin}
#dock header>* ,#dock #nav>*{flex:0 0 auto}
#dock header h1{font-size:18px;white-space:nowrap}
#dock header input,#dock header select,#dock header button,#dock #nav button{min-height:36px;white-space:nowrap}
#dock #selBar{position:static;margin:0;padding:8px 18px;border:0;
 border-top:1px solid var(--accent);border-radius:0;box-shadow:none;flex-wrap:nowrap;overflow-x:auto;white-space:nowrap}

#colHead{display:none;background:#171714;border-top:1px solid #242422}
#colHead .colWrap{max-width:1280px;margin:0 auto;padding:0 18px}
#colHead table{background:transparent;border:0;border-radius:0}
#colHead th{border-bottom:0;padding-top:8px;padding-bottom:8px;background:#171714}
@media(max-width:760px){
 #dock header,#dock #nav, #dock header h1{width:auto;font-size:16px}
 #q{min-width:170px;flex:0 0 190px}
 }

/* ===== 0.2.0: compact dock. Two rows + column header.
   Row 1 brand/search/sort/view/selection, row 2 navigation +
   breadcrumb + favorites, row 3 list column header. Controls
   32px, tight padding: dock ~118px instead of ~170px. ===== */
#dock header{padding:7px 16px;gap:7px}
#dock header h1{font-size:16px;margin-right:8px}
#dock header input,#dock header select,#dock header button{min-height:32px;padding:5px 10px}
#dock #nav{padding:6px 16px;gap:6px;align-items:center}
#dock #nav button{min-height:30px;padding:4px 9px}
#dock #crumbs{margin:0;flex-wrap:nowrap;white-space:nowrap;display:flex;gap:4px;align-items:center}
#dock #crumbs button{min-height:28px;padding:3px 8px}
#dock #quick{margin:0;flex-wrap:nowrap;white-space:nowrap;display:flex;gap:6px;align-items:center}
#dock .chip{min-height:28px;padding:3px 8px}
#dock #selBar{padding:6px 16px}
#colHead th{padding-top:5px;padding-bottom:5px;font-size:10.5px}
#q{min-width:180px;flex:0 1 240px}
@media(max-width:760px){#dock header,#dock #nav{padding-left:10px;padding-right:10px}}
.brandMark{width:34px;height:34px;vertical-align:-10px;margin-right:8px;image-rendering:pixelated}
#login .brandMark{width:96px;height:96px;display:block;margin:0 auto 10px;image-rendering:pixelated}
.credit{color:var(--muted);font-size:12px;line-height:1.5;margin-top:16px}
footer.credit{max-width:1280px;margin:0 auto;padding:18px;text-align:center;border-top:1px solid var(--line)}
</style></head><body>
<div id="login"><img class="brandMark" src="/logo.png" alt="" aria-hidden="true"><h1>Aether <span>Transfer</span></h1>
<p>Enter the 6-digit PIN from the app on the server computer.</p>
<input id="pin" inputmode="numeric" maxlength="6" placeholder="------">
<p><button class="primary" onclick="doLogin()">Sign in</button></p><p id="loginErr" style="color:#f87171"></p><p class="credit">Conceived, designed, and directed by Imanuel. Developed with AI assistance, tested on real hardware.</p></div>
<div id="app" style="display:none">
<div id="dock"><header><h1><img class="brandMark" src="/logo.png" alt="" aria-hidden="true">Aether <span>Transfer</span></h1>
<select id="root" onchange="goRoot()"></select>
<input id="q" placeholder="Search file names..." onkeydown="if(event.key==='Enter')doSearch()">
<button onclick="doSearch()">Search</button>
<select id="sort" onchange="store.set('at_sort',this.value);shown=PAGE;render()"><option value="name">Name A-Z</option><option value="new">Newest</option><option value="old">Oldest</option>
<option value="big">Largest</option><option value="type">Type</option></select>
<button id="viewBtn" onclick="toggleView()">Grid view</button>
<button onclick="selectAllVisible()" title="Select all items in this folder/search, including ones not shown yet (Ctrl+A)">Select all</button>
<button id="dlSel" onclick="downloadSelected()" disabled>Download selected (0)</button>
<span id="upWrap" style="display:none"><input type="file" id="upFiles" multiple style="max-width:210px">
<button class="primary" onclick="doUpload()">Upload to this folder</button></span>
</header>
<nav id="nav" aria-label="Folder navigation">
<button id="backBtn" onclick="goBack()" title="Back (Alt+Left)">← Back</button>
<button id="fwdBtn" onclick="goForward()" title="Forward (Alt+Right)">Forward →</button>
<button id="upBtn" onclick="goUp()" title="Up one folder (Alt+Up)">↑ Up</button>
<button id="homeBtn" onclick="goHome()" title="Go to this drive's root">⌂ Home</button>
<span class="sep"></span><span id="driveBtns"></span>
<span class="sep"></span>
<button id="pinBtn" onclick="togglePin()" title="Pin this folder to favorites">Pin folder</button>
<button onclick="toggleHelp()" title="Keyboard shortcuts">Shortcut</button>
<span class="sep"></span><div id="crumbs"></div><div id="quick"></div>
</nav>
<div id="selBar"><b id="selInfo"></b>
<button class="primary" onclick="downloadSelected()">Download selected ZIP</button>
<button onclick="clearSelection()">Clear selection</button>
<span class="meta">Ctrl+click select individually · Shift+click select a range · Ctrl+A all · Esc clear</span></div>
<div id="colHead"><div class="colWrap"><table><thead><tr><th><input type="checkbox" id="selAllBox" class="selBox" title="Select all items in this folder" onclick="selectAllVisible()"></th><th>Name</th><th class="hideS">Size</th><th class="hideS">Modified</th><th></th></tr></thead></table></div></div>
</div>
<main><div id="help"><b>Shortcut:</b> <kbd>Alt</kbd>+<kbd>←</kbd> back · <kbd>Alt</kbd>+<kbd>→</kbd> forward · <kbd>Alt</kbd>+<kbd>↑</kbd> up one folder · <kbd>/</kbd> search files · <kbd>Ctrl</kbd>+<kbd>A</kbd> select all · Ctrl+click / Shift+click multi-select · <kbd>Esc</kbd> close preview / clear selection</div>
<div id="status"></div><div id="list"></div><div id="more"></div></main><footer class="credit">Conceived, designed, and directed by Imanuel. Developed with AI assistance, tested on real hardware.</footer>
</div>
<div id="viewer"><div class="bar"><span id="vName"></span>
<button id="vDl">Download</button><button onclick="closeViewer()">Close</button></div><div id="vBody"></div></div>
<script>
let roots=[],root=0,path="",items=[],grid=false,uploadOn=false,publicMode=false,expiresIn=null;
const PAGE=100;let shown=PAGE,navSeq=0,navAbort=null;
let hist=[],histIdx=-1,searchQ="";
let selected=new Map(),selRoot=-1,lastPick=-1; // path -> {dir,size}
const store={get(k,d){try{return JSON.parse(localStorage.getItem(k))??d}catch(e){return d}},
set(k,v){try{localStorage.setItem(k,JSON.stringify(v))}catch(e){}}};
let favs=store.get("at_favs",[]);
try{localStorage.removeItem("at_recents")}catch(e){}
const $=id=>document.getElementById(id);
const esc=s=>s.replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const fmt=n=>{if(n<1024)return n+" B";const u=["KB","MB","GB","TB"];let i=-1;do{n/=1024;i++}while(n>=1024&&i<3);return n.toFixed(n<10?1:0)+" "+u[i]};
const isHeif=n=>/\.(heic|heif|heics|heifs)$/i.test(n),isImg=n=>/\.(jpg|jpeg|png|gif|webp|bmp|avif|heic|heif|heics|heifs)$/i.test(n),isVid=n=>/\.(mp4|webm|mov|m4v|mkv)$/i.test(n),isAud=n=>/\.(mp3|wav|m4a|ogg|flac)$/i.test(n);
const fileUrl=(p,dl)=>"/file?root="+root+"&path="+encodeURIComponent(p)+(dl?"&download=1":"");
const posterUrl=p=>"/poster?root="+root+"&path="+encodeURIComponent(p);
const previewUrl=p=>"/preview?root="+root+"&path="+encodeURIComponent(p);
const folderSvg='<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d="M3 7.5A1.5 1.5 0 0 1 4.5 6h4l2 2.5h9A1.5 1.5 0 0 1 21 10v7.5a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17.5z" fill="currentColor" fill-opacity=".16"/><path d="M3 10h18"/></svg>';
// Thumbnail dimuat sangat malas: hanya dekat viewport, maks 6
let posterQueue=[],posterActive=0,posterGen=0;
function posterFail(img){if(!img.isConnected)return;
const list=img.classList.contains("listThumb");
img.outerHTML='<div class="'+(list?"listPh":"ph")+(isHeif(img.alt)?" bHeif":"")+'">'+esc(img.dataset.badge||"FILE")+'</div>'}
function queuePoster(img){if(img.dataset.queued||img.dataset.done)return;
img.dataset.queued="1";posterQueue.push(img);pumpPosters()}
// placeholder badge hanya muncul setelah kegagalan sungguhan dua kali.
function pumpPosters(){while(posterActive<6&&posterQueue.length){
const img=posterQueue.shift();delete img.dataset.queued;
if(!img.isConnected||img.dataset.gen!=posterGen||img.dataset.done)continue;
posterActive++;const gen=posterGen;let settled=false;
const done=ok=>{if(settled)return;settled=true;clearTimeout(timer);
if(gen===posterGen)posterActive=Math.max(0,posterActive-1);
if(ok)img.dataset.done="1";
else if(img.isConnected&&gen===posterGen&&!img.dataset.retried){
img.dataset.retried="1";
setTimeout(()=>{if(img.isConnected&&img.dataset.gen==posterGen)queuePoster(img)},1500)}
else if(gen===posterGen)posterFail(img);
pumpPosters()};
const timer=setTimeout(()=>done(false),25000);
img.onload=()=>done(true);img.onerror=()=>done(false);
img.src=img.dataset.poster+(img.dataset.retried?"&retry=1":"")}}
const posterObs=("IntersectionObserver" in window)?new IntersectionObserver(es=>{
for(const e of es)if(e.isIntersecting){posterObs.unobserve(e.target);
queuePoster(e.target)}},{rootMargin:"200px"}):null;
function nearViewport(img){const r=img.getBoundingClientRect();
return r.bottom>-200&&r.top<innerHeight+200}
function lazyPosters(){posterGen++;posterQueue=[];posterActive=0;
if(posterObs)posterObs.disconnect();
document.querySelectorAll("img[data-poster]").forEach(img=>{img.dataset.gen=posterGen;
// Yang sudah terlihat langsung antre tanpa menunggu observer,
// sisanya lazy lewat IntersectionObserver.
if(nearViewport(img)||!posterObs)queuePoster(img);
else posterObs.observe(img)});
const gen=posterGen;setTimeout(()=>{if(gen!==posterGen)return;
document.querySelectorAll("img[data-poster]").forEach(img=>{
if(!img.dataset.done&&!img.dataset.queued&&!img.getAttribute("src")
&&nearViewport(img))queuePoster(img)})},900);
pumpPosters()}
const moreObs=("IntersectionObserver" in window)?new IntersectionObserver(es=>{
for(const e of es)if(e.isIntersecting)loadMore()},{rootMargin:"400px"}):null;
function loadMore(){if(shown<items.length){shown=Math.min(items.length,shown+PAGE);render()}}
async function api(u,opt={}){const ctl=opt.signal?null:new AbortController();
const timer=ctl?setTimeout(()=>ctl.abort(),25000):null;
try{const r=await fetch(u,{...opt,signal:opt.signal||ctl.signal});
if(r.status===401){showLogin();throw new Error("auth")}return r}
finally{if(timer)clearTimeout(timer)}}
function showLogin(){$("app").style.display="none";$("login").style.display="block";$("pin").focus()}
async function doLogin(){const r=await fetch("/login",{method:"POST",headers:{"Content-Type":"application/x-www-form-urlencoded"},body:"pin="+encodeURIComponent($("pin").value)});
if(r.ok){$("login").style.display="none";init()}else $("loginErr").textContent=(await r.text())||"Incorrect PIN. Try again."}
$("pin").addEventListener("keydown",e=>{if(e.key==="Enter")doLogin()});
async function init(){const info=await(await api("/api/info")).json();roots=info.roots;uploadOn=info.upload;publicMode=!!info.public;expiresIn=info.expires_in;
$("upWrap").style.display=uploadOn?"inline":"none";
$("root").innerHTML=roots.map((r,i)=>`<option value="${i}">${esc(r)}</option>`).join("");
$("app").style.display="block";
const sv=store.get("at_sort","name");if([...$("sort").options].some(o=>o.value===sv))$("sort").value=sv;
grid=!!store.get("at_grid",false);$("viewBtn").textContent=grid?"List view":"Grid view";
navigate(0,"")}
function goRoot(){navigate(+$("root").value,"")}
function sameState(a,b){return a&&b&&a.root===b.root&&a.path===b.path&&(a.q||"")===(b.q||"")}
async function navigate(r,p,q=""){if(selRoot!==-1&&selRoot!==r){selected.clear();lastPick=-1}
const st={root:r,path:p,q};
if(!sameState(hist[histIdx],st)){hist=hist.slice(0,histIdx+1);hist.push(st);histIdx=hist.length-1}
await applyState(st)}
async function applyState(st){root=st.root;path=st.path;searchQ=st.q||"";$("root").value=root;
shown=PAGE;const seq=++navSeq;
if(navAbort)navAbort.abort();navAbort=new AbortController();
if(searchQ){$("q").value=searchQ;await runSearch(searchQ,seq)}else{$("q").value="";await load(path,seq)}
if(seq===navSeq)syncNav()}
function goBack(){if(histIdx>0){histIdx--;applyState(hist[histIdx])}}
function goForward(){if(histIdx<hist.length-1){histIdx++;applyState(hist[histIdx])}}
function goUp(){if(searchQ)return navigate(root,path);
if(!path)return;const p=path.split("/").filter(Boolean);p.pop();navigate(root,p.join("/"))}
function goHome(){navigate(root,"")}
function toggleHelp(){const h=$("help");h.style.display=h.style.display==="block"?"none":"block"}
function stateLabel(st){const base=(roots[st.root]||"").replace(/\\$/,"");
return st.path?base+"\\"+st.path.replaceAll("/","\\"):base}
function isPinned(){return favs.some(f=>f.root===root&&f.path===path)}
function togglePin(){if(isPinned())favs=favs.filter(f=>!(f.root===root&&f.path===path));
else favs.unshift({root,path});favs=favs.slice(0,12);store.set("at_favs",favs);syncNav()}
function unpin(i){favs.splice(i,1);store.set("at_favs",favs);syncNav()}
function jumpFav(i){const f=favs[i];if(f&&roots[f.root]!==undefined)navigate(f.root,f.path)}
function syncNav(){$("backBtn").disabled=histIdx<=0;$("fwdBtn").disabled=histIdx>=hist.length-1;
$("upBtn").disabled=!searchQ&&!path;$("homeBtn").disabled=!searchQ&&!path;
$("pinBtn").textContent=isPinned()?"Unpin":"Pin folder";
$("driveBtns").innerHTML=roots.map((r,i)=>`<button class="${i===root?"active":""}" onclick="navigate(${i},'')" title="Open ${esc(r)}">${esc(r.replace(/\\$/,""))}</button>`).join(" ");
let h="";
if(favs.length)h+='<span class="lbl">Favorites:</span>'+favs.map((f,i)=>`<button class="chip" onclick="jumpFav(${i})" title="${esc(stateLabel(f))}">${esc(stateLabel(f))}<span class="x" onclick="event.stopPropagation();unpin(${i})">✕</span></button>`).join("");
$("quick").innerHTML=h;$("quick").style.display=h?"flex":"none"}
document.addEventListener("keydown",e=>{
const tag=(e.target.tagName||"").toLowerCase(),typing=tag==="input"||tag==="textarea"||tag==="select";
if(e.altKey&&e.key==="ArrowLeft"){e.preventDefault();goBack()}
else if(e.altKey&&e.key==="ArrowRight"){e.preventDefault();goForward()}
else if(e.altKey&&e.key==="ArrowUp"){e.preventDefault();goUp()}
else if(e.key==="/"&&!typing){e.preventDefault();$("q").focus();$("q").select()}
else if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==="a"&&!typing){e.preventDefault();selectAllVisible()}
else if(e.key==="Escape"){if($("viewer").style.display==="block")closeViewer();else clearSelection()}});
async function load(p,seq){path=p;$("status").textContent="Loading...";$("more").innerHTML="";
try{const r=await api("/api/list?root="+root+"&path="+encodeURIComponent(p),{signal:navAbort.signal});
if(seq!==navSeq)return;
if(!r.ok)throw new Error(r.status);const d=await r.json();
if(seq!==navSeq)return;
items=d.items;crumbs();render();syncNav()}
catch(e){if(seq!==navSeq||e.name==="AbortError")return;
if(e.message!=="auth"){$("status").textContent="Failed to load folder.";
$("list").innerHTML='<div class="empty"><b>This folder could not be loaded.</b><span>The server may have stopped, the folder may have moved, or the network dropped.</span><span><button class="primary" onclick="applyState(hist[histIdx])">Try again</button></span></div>'}}}
function crumbs(){if(searchQ){$("crumbs").innerHTML=`<button onclick="navigate(${root},'${esc(path)}')">← Search results in ${esc(roots[root]||"")}</button><span>“${esc(searchQ)}”</span>`;return}
const parts=path.split("/").filter(Boolean);
let h=`<button class="${parts.length?"":"cur"}" onclick="navigate(${root},'')">${esc(roots[root]||"")}</button>`;let acc="";
parts.forEach((part,i)=>{acc+=part;const a=acc;
h+=`<span>›</span><button class="${i===parts.length-1?"cur":""}" onclick="navigate(${root},'${esc(a)}')">${esc(part)}</button>`;acc+="/"});
$("crumbs").innerHTML=h}
function doSearch(){const q=$("q").value.trim();if(!q)return navigate(root,path);navigate(root,path,q)}
async function runSearch(q,seq){$("status").textContent="Searching...";$("more").innerHTML="";
try{const r=await api("/api/search?root="+root+"&q="+encodeURIComponent(q),{signal:navAbort.signal});
if(seq!==navSeq)return;
if(!r.ok)throw new Error(r.status);const d=await r.json();
if(seq!==navSeq)return;
items=d.items;crumbs();render();syncNav()}
catch(e){if(seq!==navSeq||e.name==="AbortError")return;
if(e.message!=="auth"){$("status").textContent="Search failed.";
$("list").innerHTML='<div class="empty"><b>Search failed.</b><span>The server did not answer the search request.</span><span><button class="primary" onclick="applyState(hist[histIdx])">Try again</button></span></div>'}}}
function sorted(){const s=$("sort").value,a=[...items];
a.sort((x,y)=>(y.dir-x.dir)||(s==="new"?y.mtime-x.mtime:s==="old"?x.mtime-y.mtime:s==="big"?y.size-x.size:s==="type"?(x.ext<y.ext?-1:x.ext>y.ext?1:x.name.localeCompare(y.name)):x.name.localeCompare(y.name)));return a}
function toggleView(){grid=!grid;shown=PAGE;store.set("at_grid",grid);$("viewBtn").textContent=grid?"List view":"Grid view";render()}
function icon(it){return it.dir?"":isHeif(it.name)?"HEIC":isImg(it.name)?"IMG":isVid(it.name)?"VID":isAud(it.name)?"AUD":"FILE"}
function badge(it){return `<span class="badge ${isHeif(it.name)?"bHeif":""}">${icon(it)}</span>`}
// Kotak visual baris daftar: folder ikon SVG ringan saja (tanpa
// sama dengan grid, file lain badge. Semua 56x40 tetap.
function listThumb(it){return it.dir?`<div class="listPh folderPh">${folderSvg}</div>`
:(isImg(it.name)||isVid(it.name))?`<img class="listThumb" decoding="async" data-poster="${posterUrl(it.path)}" data-badge="${icon(it)}" alt="${esc(it.name)}">`
:`<div class="listPh">${icon(it)}</div>`}
function pickKey(p){return p}
function togglePick(it,idx,ev){
if(selRoot!==root){selected.clear();selRoot=root}
if(ev&&ev.shiftKey&&lastPick>=0){const a=sorted(),lo=Math.min(lastPick,idx),hi=Math.max(lastPick,idx);
for(let i=lo;i<=hi;i++)selected.set(a[i].path,{dir:a[i].dir,size:a[i].size||0})}
else if(selected.has(it.path))selected.delete(it.path);
else selected.set(it.path,{dir:it.dir,size:it.size||0});
lastPick=idx;render()}
function clickItem(ev,idx){const it=sorted()[idx];if(!it)return;
if(ev&&(ev.ctrlKey||ev.metaKey||ev.shiftKey)){ev.preventDefault();togglePick(it,idx,ev);return}
openItem(it.path,it.dir)}
function checkPick(ev,idx){ev.stopPropagation();const it=sorted()[idx];if(it)togglePick(it,idx,ev)}
function selectAllVisible(){if(selRoot!==root){selected.clear();selRoot=root}
for(const it of sorted())selected.set(it.path,{dir:it.dir,size:it.size||0});render()}
function clearSelection(){selected.clear();lastPick=-1;render()}
function selInfo(){const n=selected.size;let bytes=0,dirs=0;
for(const v of selected.values()){if(v.dir)dirs++;else bytes+=v.size}
$("dlSel").disabled=!n;$("dlSel").textContent="Download selected ("+n+")";
$("selBar").style.display=n?"flex":"none";
const sab=$("selAllBox");if(sab){sab.checked=items.length>0&&n>=items.length;sab.indeterminate=n>0&&n<items.length}
$("selInfo").textContent=n+" selected"+(dirs?" ("+dirs+" folder)":"")+(bytes?" · file "+fmt(bytes):"")}
function render(){const a=sorted(),view=a.slice(0,shown);
$("status").textContent=(searchQ?a.length+" search results":a.length+" items")
+(a.length>view.length?" · showing "+view.length+" first":"")
+(publicMode?" · PUBLIC MODE read-only"+(expiresIn!=null?" · ends in ~"+Math.ceil(expiresIn/60)+" min":""):(uploadOn?"":" · read-only mode"));
if(!a.length){$("colHead").style.display="none";$("list").innerHTML='<div class="empty"><b>No items.</b><span>This folder is empty, or the search found no matching files.</span></div>';$("more").innerHTML="";selInfo();return}
const moreHtml=a.length>view.length?`<span class="meta">Showing ${view.length} of ${a.length} items</span><button id="moreBtn" onclick="loadMore()">Load ${Math.min(PAGE,a.length-view.length)} more</button>`:"";
if(grid){$("colHead").style.display="none";$("list").innerHTML='<div class="grid">'+view.map((it,i)=>`<div class="card ${selected.has(it.path)?"picked":""}" onclick="clickItem(event,${i})">
<input type="checkbox" class="selBox" ${selected.has(it.path)?"checked":""} onclick="checkPick(event,${i})" title="Select">
${it.dir?`<div class="ph folderPh">${folderSvg}</div>`
:(isImg(it.name)||isVid(it.name))?`<img decoding="async" data-poster="${posterUrl(it.path)}" data-badge="${icon(it)}" alt="${esc(it.name)}">`
:`<div class="ph">${badge(it)}</div>`}
<div class="cname">${esc(it.name)}<br><span class="meta">${it.dir?"folder":fmt(it.size)}</span></div></div>`).join("")+"</div>";
$("more").innerHTML=moreHtml;selInfo();lazyPosters();
if(moreObs&&$("moreBtn"))moreObs.observe($("moreBtn"));return}
$("colHead").style.display="block";$("list").innerHTML="<table>"+
view.map((it,i)=>`<tr class="${selected.has(it.path)?"picked":""}"><td><input type="checkbox" class="selBox" ${selected.has(it.path)?"checked":""} onclick="checkPick(event,${i})"></td>
<td class="name ${it.dir?"dir":""}" onclick="clickItem(event,${i})"><div class="nameCell">${listThumb(it)}<span class="nm">${esc(it.name)}</span></div></td>
<td class="meta hideS">${it.dir?"—":fmt(it.size)}</td>
<td class="meta hideS">${it.mtime?new Date(it.mtime*1000).toLocaleString("en-GB"):""}</td>
<td class="acts" style="text-align:right">${it.dir?`<button onclick="dlZip('${esc(it.path)}')">ZIP</button>`:
`<button onclick="location.href='${fileUrl(it.path,1)}'">Download</button>`}</td></tr>`).join("")+"</table>";$("more").innerHTML=moreHtml;selInfo();lazyPosters();
if(moreObs&&$("moreBtn"))moreObs.observe($("moreBtn"))}
function downloadSelected(){if(!selected.size)return;
const f=document.createElement("form");f.method="POST";f.action="/zip-selected";f.style.display="none";
const add=(n,v)=>{const i=document.createElement("input");i.name=n;i.value=v;f.appendChild(i)};
add("root",selRoot);add("paths",JSON.stringify([...selected.keys()]));
document.body.appendChild(f);f.submit();f.remove()}
function dlZip(p){location.href="/zip?root="+root+"&path="+encodeURIComponent(p)}
function openItem(p,dir){if(dir)return navigate(root,p);
const name=p.split("/").pop();$("vName").textContent=name;
$("vDl").onclick=()=>location.href=fileUrl(p,1);
if(isVid(name)){const ext=name.split(".").pop().toLowerCase();
const probe=document.createElement("video");
const hevc=probe.canPlayType('video/mp4; codecs="hvc1"')||probe.canPlayType('video/mp4; codecs="hev1"');
$("vBody").innerHTML=`<video id="vVid" controls autoplay playsinline poster="${posterUrl(p)}" src="${fileUrl(p)}"></video>
<p id="vNote" class="meta">${ext==="mkv"?"Browsers often reject the MKV container even when it contains H.265. If it does not play, download the file.":hevc?"":"This browser may not decode H.265/HEVC. If you see a black screen or an error, download the file."}</p>`;
const v=$("vVid");v.addEventListener("error",()=>{const n=$("vNote");if(n)n.innerHTML=
"This video cannot play in the browser (the H.265/HEVC codec or "+esc(ext.toUpperCase())+" container is not supported by this browser). The original file is intact; use the Download button above.";
v.outerHTML=`<img src="${posterUrl(p)}" alt="" onerror="this.outerHTML='<div class=phBig>VIDEO</div>'">`},true)}
else if(isHeif(name)){$("vBody").innerHTML=`<img id="vImg" src="${previewUrl(p)}" alt="${esc(name)}">
<p id="vNote" class="meta">JPEG preview of the original HEIC/HEIF photo. Downloading still gives the original HEIC/HEIF file, unchanged.</p>`;
$("vImg").addEventListener("error",()=>{$("vBody").innerHTML=
`<div class="phBig">HEIC</div><p>HEIC/HEIF preview is unavailable from this server. The original file is intact; use the Download button above to copy it.</p>`})}
else $("vBody").innerHTML=isImg(name)?`<img src="${fileUrl(p)}" alt="${esc(name)}">`:
isAud(name)?`<audio controls autoplay src="${fileUrl(p)}" style="width:90%"></audio>`:
`<p>Preview is unavailable for this file type. Use the Download button above to copy the original file.</p>`;
$("viewer").style.display="block"}
function closeViewer(){$("viewer").style.display="none";$("vBody").innerHTML=""}
async function doUpload(){const fs=$("upFiles").files;if(!fs.length)return alert("Choose a file first.");
for(const f of fs){$("status").textContent="Uploading "+f.name+" ("+fmt(f.size)+")...";
const fd=new FormData();fd.append("file",f);
const r=await api("/upload?root="+root+"&path="+encodeURIComponent(path),{method:"POST",body:fd});
if(!r.ok){alert("Upload failed: "+await r.text());break}}
$("status").textContent="Upload complete.";load(path);syncNav()}

init().catch(()=>{});
</script></body></html>"##;
