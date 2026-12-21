"use strict";
const $ = id => document.getElementById(id);
const send = (cmd,props={}) => window.webkit.messageHandlers.clean.postMessage(JSON.stringify({cmd,...props}));
const glyph = {
  plus:'M12 5v14M5 12h14', search:'M17.5 10.5a7 7 0 1 1-14 0 7 7 0 1 1 14 0ZM16 16l5 5',
  reload:'M20 11a8 8 0 1 0-2 6.5M20 4v7h-7',
  sort:'M3 5h12M3 11h8M3 17h4M17 10v10m-4-4 4 4 4-4',
  grid:'M4 3.5h5A1.5 1.5 0 0 1 10.5 5v4A1.5 1.5 0 0 1 9 10.5H5A1.5 1.5 0 0 1 3.5 9V5Q3.5 3.5 5 3.5ZM15 3.5h4q1.5 0 1.5 1.5v4q0 1.5-1.5 1.5h-4q-1.5 0-1.5-1.5V5Q13.5 3.5 15 3.5ZM5 13.5h4q1.5 0 1.5 1.5v4q0 1.5-1.5 1.5H5q-1.5 0-1.5-1.5v-4Q3.5 13.5 5 13.5ZM15 13.5h4q1.5 0 1.5 1.5v4q0 1.5-1.5 1.5h-4q-1.5 0-1.5-1.5v-4q0-1.5 1.5-1.5Z',
  history:'M3 4v6h6M3.5 10a8.7 8.7 0 1 1 1.8 8M12 7.5v5l3.5 2',
  close:'M6 6l12 12M18 6 6 18',
  question:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0ZM9.3 9a2.8 2.8 0 0 1 5.5.6c0 2-2.8 2.2-2.8 4M12 17h.01',
  folder:'M3 19V6a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2ZM3 9h18',
  reveal:'M11 5H6a2 2 0 0 0-2 2v11a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2v-5M14 4h6v6M20 4l-9 9',
  box:'m12 2 9 5v10l-9 5-9-5V7l9-5ZM3 7l9 5 9-5M12 12v10M7.5 4.5 16.5 9.5',
  layers:'m12 3 10 5-10 5L2 8l10-5ZM2 12.5l10 5 10-5M2 17l10 5 10-5',
  gear:'M4 5h3M11 5h9M4 12h9M17 12h3M4 19h5M13 19h7M7 5a2 2 0 1 1 4 0 2 2 0 1 1-4 0ZM13 12a2 2 0 1 1 4 0 2 2 0 1 1-4 0ZM9 19a2 2 0 1 1 4 0 2 2 0 1 1-4 0Z',
  file:'M13 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V9l-6-6ZM13 3v6h6m-10 4h6m-6 4h4',
  state:'M5 4h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V6q0-2 2-2ZM3 9h18M7 6.5h.1m3.4 0h.1M7 13h5m-5 3h9',
  login:'M5 5a10 10 0 1 0 14 0M12 2v11',
  shared:'M7 12a4 4 0 1 0 0-8 4 4 0 1 0 0 8ZM1 20a6 5 0 0 1 12 0m1-16a4 4 0 0 1 0 8m2 3a6 5 0 0 1 6 5',
  plugin:'M8 4H5a2 2 0 0 0-2 2v4a3 3 0 1 1 0 6v3a2 2 0 0 0 2 2h4a3 3 0 1 1 6 0h3a2 2 0 0 0 2-2v-4a3 3 0 1 0 0-6V6a2 2 0 0 0-2-2h-4a3 3 0 1 0-6 0Z',
  check:'M5 12.5 10 17 19 7',dash:'M5 12h14',right:'m9 5 7 7-7 7',
  lock:'M6 10h12q2 0 2 2v7q0 2-2 2H6q-2 0-2-2v-7q0-2 2-2ZM7 10V7a5 5 0 1 1 10 0v3m-5 4v3',
  shield:'M12 2.5c3 2 6 3 8 3.5v6c0 4.5-4.5 8-8 10-3.5-2-8-5.5-8-10V6c2-.5 5-1.5 8-3.5ZM8.5 12l2.5 2.5 5-5',
  alert:'M10.25 4.6a2 2 0 0 1 3.5 0l8.2 14A1.9 1.9 0 0 1 20.2 21H3.8a1.9 1.9 0 0 1-1.75-2.4l8.2-14ZM12 9v5m0 3h.01',
  trash:'M3.5 6h17M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2M5.5 6l1 13q.1 2 2 2h7q1.9 0 2-2l1-13M10 10v7m4-7v7',
  download:'M3 15v3q0 2 2 2h14q2 0 2-2v-3M12 3v12m-5-5 5 5 5-5',
  undo:'M3 11h11c4 0 7 3 7 7v1M9 5l-6 6 6 6',stop:'M5 5h14v14H5z',
  info:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0ZM12 11v5m0-9v.2',
  circle:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0ZM8 12l3 3 5-6',
};
const icon = (name,size=18,weight=1.8)=>`<svg width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${weight}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${glyph[name]||glyph.grid}"/></svg>`;
document.querySelectorAll("[data-icon]").forEach(el=>el.innerHTML=icon(el.dataset.icon,el.dataset.icon==="plus"?21:18));
const h=s=>String(s??"").replace(/[&<>"']/g,c=>({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));
const units=["B","KB","MB","GB","TB","PB","EB"];
function bytes(n,partial=false){
  if (n==null || (partial && !n)) return "—";
  let i=0;while(n>=1000&&i<6){n/=1000;i++}
  return (partial?"≥ ":"")+Number(n.toFixed(!i||n>=100?0:i>2?2:1))+" "+units[i];
}
function formatSize(s){return s?bytes(s.bytes,s.partial):"…"}
const styleOf={
  app:["应用本体","box","azure",1],
  support:["应用支持文件","folder","mint",2],
  preferences:["偏好设置","gear","violet",4],
  cache:["缓存文件","layers","gold",3],
  state:["保存的状态","state","slate",4],
  container:["沙盒容器","box","mint",2],
  logs:["日志与诊断","file","slate",4],
  login:["启动项","login","rose",4],
  helpers:["辅助工具","gear","slate",4],
  extensions:["插件与扩展","plugin","violet",4],
  shared:["共享容器","shared","mint",2]
};
const order=["support","cache","preferences","container","state","logs","login","helpers","extensions","shared"];
const state={apps:[],active:new Set(),hidden:new Set(),selected:-1,epoch:0,ticket:0,sort:"name",filter:"all",mode:"loading",preview:null,chosen:new Set(),open:new Set(),home:"",error:"",history:[],loading:false};
const short=path=>path.startsWith(state.home+"/")?"~"+path.slice(state.home.length):path;
const current=()=>state.apps[state.selected];
const formatDate=(ms,clock=true)=>new Date(ms).toLocaleString("zh-CN",clock?{year:"numeric",month:"short",day:"numeric",hour:"2-digit",minute:"2-digit"}:{year:"numeric",month:"numeric",day:"numeric"});
const btn=(cmd,text,symbol,cls="secondary",attrs="")=>`<button class="${cls}" data-cmd="${cmd}" ${attrs}>${symbol?icon(symbol,16):""}${h(text)}</button>`;
const ib=(cmd,symbol,label,attrs="")=>`<button class="icon-btn small-btn" data-cmd="${cmd}" aria-label="${h(label)}" title="${h(label)}" ${attrs}>${icon(symbol,16)}</button>`;
function empty(symbol,title,detail,extra="",compact=false){
  return `<div class="empty ${compact?"compact":""}">${symbol==="spin"?'<span class="spin"></span>':icon(symbol,compact?29:40,1.55)}<h${compact?3:2}>${h(title)}</h${compact?3:2}>${detail?`<p>${h(detail)}</p>`:""}${extra}</div>`;
}
function appIcon(app,big=false){
  return app?.icon?`<img alt="" draggable="false" src="data:image/png;base64,${app.icon}">`:`<span class="fallback">${icon("grid",big?36:21)}</span>`;
}
function visibleApps(){
  const q=$("query").value.trim().toLocaleLowerCase();
  return state.apps.filter(a=>!state.hidden.has(a.i)
      && (!q||[a.name,a.id,...(a.aliases||[]),a.path.split("/").pop()].join(" ").toLocaleLowerCase().includes(q))
      && (state.filter!=="active"||state.active.has(a.i))
      && (state.filter!=="large"||a.size?.bytes>=1e9))
    .sort((a,b)=>(state.sort==="size"?(b.size?.bytes??-1)-(a.size?.bytes??-1):state.sort==="date"?b.created-a.created:0)
      || a.name.localeCompare(b.name,"zh-Hans",{sensitivity:"base",numeric:true}));
}
function appRow(a,first) {
  const active=state.active.has(a.i),selected=state.selected===a.i&&["scanning","preview","failed"].includes(state.mode);
  return `<div id="app-${a.i}" class="app ${selected?"selected":""}" data-app="${a.i}" role="option" aria-selected="${selected}" tabindex="${selected||first?0:-1}" title="${h(a.path)}${a.created?h('\n添加时间  '+formatDate(a.created*1000,false)):""}">
      <div class="appicon" id="icon-${a.i}">${appIcon(a)}</div>
      <div class="appcopy"><div class="apptitle"><strong class="truncate" dir="auto">${h(a.name)}</strong>${active?'<span class="running-dot" title="运行中" aria-label="运行中"></span>':""}</div>
      <div class="version truncate">${a.version==="—"?"版本未知":h(a.version)}</div></div>
      <span class="appbytes" id="size-${a.i}">${formatSize(a.size)}</span></div>`;
}
function list(){
  if(state.loading&&!state.apps.length)return;
  const apps=visibleApps(),area=$("apps"),pos=area.scrollTop;
  const focus=document.activeElement?.dataset?.app;
  $("count").textContent=state.apps.length-state.hidden.size;
  $("sortButton").classList.toggle("filtering",state.filter!=="all"||state.sort!=="name");

  const has=apps.some(a=>a.i===state.selected);
  if(apps.length)area.innerHTML=apps.map((a,i)=>appRow(a,!has&&i===0||state.mode==="records"&&i===0)).join("");
  else if(state.apps.length>state.hidden.size) area.innerHTML=empty("search","没有匹配的应用",state.filter==="large"?"列表会随容量统计更新。":"",btn("reset","清除筛选","","link"),true);
  else area.innerHTML=empty("grid","没有可管理的应用","也可以拖入 .app 文件。",btn("choose","添加应用","plus"),true);
  area.scrollTop=pos;
  if(focus!==undefined)$("app-"+focus)?.focus({preventScroll:true});
  document.querySelector(".history-btn").classList.toggle("active",state.mode==="records");
}
let listTimer;
function deferList(){
  if(listTimer)return;
  listTimer=setTimeout(()=>{listTimer=null;list()},350);
}
function revealSelection(focus=false){
  const el=$("app-"+state.selected);
  if(el){el.scrollIntoView({block:"nearest"});if(focus)el.focus({preventScroll:true})}
}
function choose(index,focus=false){
  if(!state.apps[index]||state.hidden.has(index)||state.loading||$("busy").open)return;
  state.selected=index;state.mode="scanning";state.ticket=0;state.error="";state.preview=null;
  state.open.clear();state.chosen.clear();
  list();revealSelection(focus);loading(state.apps[index]);
  send("select",{epoch:state.epoch,index});
}
function sorting(){
  const menu=$("sortMenu");
  if(!menu.hidden){closeSort();return}
  const line=(group,val,label)=>`<button data-cmd="${group}" data-value="${val}" aria-pressed="${state[group]===val}"><span>${state[group]===val?icon("check",15,2.2):""}</span>${label}</button>`;
  menu.innerHTML=`<h3>排序方式</h3>${line("sort","name","名称 A–Z")}${line("sort","size","占用空间从大到小")}${line("sort","date","最近添加")}<hr><h3>显示</h3>${line("filter","all","全部应用")}${line("filter","active","运行中")}${line("filter","large","大于等于 1 GB")}`;
  menu.hidden=false;$("sortButton").setAttribute("aria-expanded","true");
}
function closeSort(){$("sortMenu").hidden=true;$("sortButton").setAttribute("aria-expanded","false")}
function groups(){
  const result={};
  (state.preview?.report.hits||[]).forEach((hit,i)=>(result[hit.category]??=[]).push({...hit,i}));
  return order.filter(k=>result[k]).map(k=>[k,result[k]]);
}
const totalOf=hits=>({bytes:hits.reduce((s,a)=>s+a.size.bytes,0),partial:hits.some(a=>a.size.partial)});
function hero(app,p){
  const active=app.installed&&state.active.has(state.selected);
  const total=p?totalOf([{size:p.size},...p.report.hits]):null;
  let segments="",legend="";
  if(p){
    const values=[{bytes:p.size.bytes,partial:p.size.partial},...Array.from({length:3},(_,k)=>totalOf(p.report.hits.filter(row=>styleOf[row.category]?.[3]===k+2)))];
    const labels=["应用本体","应用数据","缓存文件","其他文件"];
    values.forEach((size,i)=>{
      if(!size.bytes&&!size.partial)return;
      if(size.bytes)segments+=`<span style="flex:${size.bytes} 1 0%;background:var(--seg${i+1})"></span>`;
      legend+=`<span><i style="background:var(--seg${i+1})"></i>${labels[i]} <b>${formatSize(size)}</b></span>`;
    });
  }
  const appForIcon=state.apps.find(a=>a.path===app.path);
  return `<div class="hero">
      <div class="identity"><div class="bigicon" id="heroIcon">${app.lookup?'<span class="fallback">'+icon("search",34)+'</span>':appIcon(appForIcon,true)}</div>
        <div class="about">
          <div class="name-line"><h1 class="truncate" title="${h(app.name)}" dir="auto">${h(app.name)}</h1>
          ${!app.installed?'<span class="pill">复查</span>':active?'<span class="pill running">运行中</span>':""}</div>
          <div class="meta">${app.version?`<span class="v truncate">${app.version==="—"?"版本未知":"版本 "+h(app.version)}</span>`:""}
          ${app.id&&app.name!==app.id?`${app.version?'<span class="divide"></span>':""}<span dir="ltr" class="copyable truncate" title="${h(app.id)}">${h(app.id)}</span>`:""}</div>
          ${app.installed?`<button class="path-link" data-cmd="reveal" ${p?"":"disabled"} title="在访达中显示  ${h(app.path)}">${icon("folder",14)}<span class="truncate" dir="ltr">${h(short(app.path))}</span></button>`:'<div class="meta">逐项勾选需要清理的文件</div>'}
        </div>
        <div class="total" title="逻辑大小估算，实际释放空间取决于磁盘共享、压缩和废纸篓状态"><span class="num">${p?formatSize(total):"…"}</span><small>${p?.app.installed===false?"残留大小":"占用空间"}</small></div>
      </div>
      ${segments?`<div class="breakdown"><div class="track" aria-hidden="true">${segments}</div><div class="legend">${legend}</div></div>`:""}
    </div>`;
}
function loading(app){
  $("content").innerHTML=hero(app,null)+empty("spin","正在检查关联文件","会在卸载前列出可清理项目。");
}
function check(label,checked,attrs="",disabled=false,mixed=false){
  return `<label class="chk" title="${h(label)}"><input type="checkbox" ${attrs} aria-label="${h(label)}" ${disabled?"disabled":""} ${checked?"checked":""} ${mixed?"data-mixed":""}>${icon("check",14,3)}<span class="ind">${icon("dash",14,3)}</span></label>`;
}
function symbol(category){
  const [,key,color]=styleOf[category];
  return `<span class="symbol ${color}">${icon(key,18,1.85)}</span>`;
}
function appBundle(p){
  return `<div class="group"><div class="line-item">${check("卸载时将移入废纸篓",true,"",true)}${symbol("app")}
    <div class="line-copy"><div class="row-name">应用本体</div><div class="row-sub truncate path" dir="ltr" title="${h(p.app.path)}">${h(short(p.app.path))}</div></div>
    <span class="bytes">${formatSize(p.size)}</span><div class="action-end">${ib("reveal","reveal","在访达中显示应用")}</div></div></div>`;
}
function detail(row){
  const {path,review,locked,i,reason,size,system}=row;
  return `<div class="detail">${check("选择 "+short(path),state.chosen.has(i),`data-hit="${i}"`,locked)}
    <div class="line-copy"><div class="path wrap" dir="ltr">${h(short(path))}</div><div class="row-sub ${review?"review":""}">${system?"系统级 · ":""}${h(reason)}${size.partial?" · 大小未完全统计":""}</div></div>
    <span class="bytes">${formatSize(size)}</span>
    <div class="action-end">${ib("reveal","reveal","在访达中显示 "+path,`data-i="${i}"`)}</div></div>`;
}
function groupRow(key,rows){
  const [label]=styleOf[key],open=state.open.has(key);
  const selectable=rows.filter(h=>!h.locked),selected=selectable.filter(h=>state.chosen.has(h.i)).length;
  const checked=!!selected&&selected===selectable.length;
  const manual=selectable.some(h=>h.review),locked=selectable.length<rows.length;
  const sub=rows.length===1?short(rows[0].path):[...new Set(rows.map(r=>short(r.path).split("/").slice(0,-1).join("/")))].join("、");
  const labelBadge=manual?'<span class="pill amber">需确认</span>':"";
  return `<div class="group"><div class="line-item clickable" data-toggle="${key}">
    ${check("选择"+label,checked,`data-group="${key}"`,!selectable.length,selected&&!checked)}
    ${symbol(key)}
    <button class="line-copy" data-cmd="toggle" data-key="${key}" aria-expanded="${open}">
      <span class="row-name">${label}${rows.length>1?`<small>${rows.length} 项</small>`:""}${labelBadge}${locked?`<span class="pill">${icon("lock",11)}受保护</span>`:""}</span>
      <span class="row-sub truncate" dir="ltr" title="${h(sub)}">${h(sub||"查看文件路径")}</span>
    </button><span class="bytes">${formatSize(totalOf(rows))}</span>
    <span class="action-end turn ${open?"open":""}">${icon("right",15,2.1)}</span></div>
    ${open?`<div class="details">${rows.map(detail).join("")}</div>`:""}</div>`;
}
function selectedTotal(){
  const p=state.preview;
  const rows=p.report.hits.filter((r,i)=>state.chosen.has(i));
  const size=totalOf([...rows,{size:p.size}]);
  return {count:rows.length+Number(p.app.installed),size,review:rows.some(h=>h.review),locked:p.report.hits.filter(h=>h.locked).length};
}
function footer(p){
  const selected=selectedTotal(),active=p.app.installed&&state.active.has(state.selected);
  const cta=active?btn("quitApp","请求退出","login","primary"):btn("remove",p.app.installed?"卸载应用…":"清理残留…","trash","primary",selected.count?"":"disabled");
  const label=`已选 <b>${selected.count}</b> 项<span class="sep"> · </span><b class="num">${formatSize(selected.size)}</b>`;
  const tip=active?"请先保存工作并退出应用":selected.review?"包含需确认的文件，请核对路径":"移入废纸篓，清空前可放回";
  return `<footer class="bar footer"><div><div class="label" aria-live="polite">${label}</div><div class="note">${icon(selected.review?"alert":"shield",14)}${tip}</div></div><div class="buttons">${!p.app.installed?btn("records","查看记录","","secondary"):""}${cta}</div></footer>`;
}
function render(keep=true){
  const p=state.preview;
  if(!p||state.mode!=="preview")return;
  const sc=$("mainScroll"),offset=keep&&sc?sc.scrollTop:0;
  const active=document.activeElement;
  const focus=active?.dataset?.hit!==undefined?`[data-hit="${active.dataset.hit}"]`:active?.dataset?.group?`[data-group="${active.dataset.group}"]`:active?.dataset?.key?`[data-key="${active.dataset.key}"]`:null;
  const r=p.report,n=r.hits.length,manual=r.hits.filter(h=>h.review&&!h.locked).length;
  const eligible=r.hits.filter(h=>!h.locked).length;
  const all=eligible>0&&eligible===state.chosen.size;
  const actions=eligible?`${p.app.installed&&manual?btn("suggest","推荐选择","","plain-link")+'<span class="divider"></span>':""}${btn("all",all?"取消全选":"全选关联项","","link")}`:"";
  const unmeasured=p.size.partial||r.hits.some(hit=>hit.size.partial);
  const warnings=r.warnings.length;
  const scope=`<div class="scope">${btn("scope",warnings?`${warnings} 条扫描提示`:unmeasured?"部分大小未能统计":"查看扫描范围",warnings||unmeasured?"alert":"shield","plain-link "+(warnings||unmeasured?"issue":""))}</div>`;
  const files=(p.app.installed?appBundle(p):"")+groups().map(([key,rows])=>groupRow(key,rows)).join("");
  $("content").innerHTML=hero(p.app,p)+
   `<div class="list-head bar"><div class="cluster"><h2>${p.app.installed?"卸载清单":"残留清单"}</h2><span class="count">${n+Number(p.app.installed)} 项</span></div>
    <div class="buttons">${actions}${ib("rescan","reload","重新扫描此应用")}</div></div>
    <div class="scroll" id="mainScroll">${state.error?`<div class="alert bad">${icon("alert",17)}<div>${h(state.error)}</div></div>`:""}
    ${files}${!n?empty("circle","未发现其他关联文件",warnings?"部分位置未能读取，请查看扫描提示。":"已检查常见的应用数据和系统组件位置。","",true):""}${scope}</div>`+footer(p);
  document.querySelectorAll("[data-mixed]").forEach(el=>el.indeterminate=true);
  $("mainScroll").scrollTop=offset;
  if(focus)document.querySelector(focus)?.focus({preventScroll:true});
}
function suggest(){
  state.chosen.clear();
  state.preview.report.hits.forEach((hit,i)=>{if(!hit.review&&!hit.locked)state.chosen.add(i)});
}
function setPreview(data){
  state.mode="preview";state.ticket=data.ticket;state.preview=data;state.error="";
  state.open.clear();suggest();list();render(false);
  $("live").textContent=`${data.app.name} 已完成扫描，发现 ${data.report.hits.length} 项关联文件。`;
}


let timer=0;
function toast(text){
  clearTimeout(timer);$("toast").textContent=text;$("toast").hidden=false;
  timer=setTimeout(()=>$("toast").hidden=true,3400);
}
function dialog(title,html){
  const el=$("dialog");
  el.innerHTML=`<div class="dialog-head bar"><h2 id="dialogTitle">${h(title)}</h2>${ib("close","close","关闭")}</div><div class="dialog-scroll">${html}</div>`;
  if(!el.open)el.showModal();
}
function lookup(){
  dialog("查找已卸载应用的残留",`
    <p>填写原应用的名称或应用标识。只输入名称时，会在当前用户的常用目录里查找同名项目。</p>
    <form id="lookupForm">
      <label for="pastName">应用名称</label>
      <input type="text" id="pastName" placeholder="例如 Sketchbook" maxlength="128" autocorrect="off" spellcheck="false" autocomplete="off">
      <label for="pastID">应用标识 <span>Bundle ID</span></label>
      <input type="text" id="pastID" placeholder="例如 org.example.Sketchbook" maxlength="200" autocorrect="off" spellcheck="false" autocomplete="off">
      <div class="warn" id="lookupError" role="alert" hidden></div>
      <div class="bar"><p class="hint">搜索只读，结果均需手动勾选</p><button class="primary" type="submit">${icon("search",15)}开始查找</button></div>
    </form>`);
  $("pastName").focus();
  $("lookupForm").addEventListener("submit",e=>{
    e.preventDefault();
    $("lookupError").hidden=true;
    send("findResidue",{name:$("pastName").value.trim(),id:$("pastID").value.trim()});
  });
}
function help(){
  dialog("使用说明与权限",`
  <p>clean uninstall for mac · 1.0.1 · Apple 芯片</p>
  <h3>选择应用</h3>
  <p>搜索名称或应用标识，或拖入一个 .app。按 ⌘O 也能选择其他位置的应用。绿色圆点表示正在运行，请先保存工作并退出。</p>
  <h3>核对卸载清单</h3>
  <p>点分组展开完整路径，并可在访达中查看。推荐项以精确标识匹配。标有“需确认”的文件可能包含项目、账号数据或共享内容，请核实后勾选。“受保护”的文件不可勾选。</p>
  <h3>移入废纸篓后</h3>
  <p>会自动复查残留，新增或已变化的项目留在清单中。关闭工具前可从卸载记录撤销本次操作。之后可以在废纸篓中手动放回。清空废纸篓后才会释放空间。</p>
  <h3>检查以前卸载的应用</h3>
  <p>从“卸载记录”复查已有记录，或点“查找残留”填写原名称或应用标识。所有结果都需要手动勾选。</p>
  <h3>权限与特殊应用</h3>
  <p>系统保护、文件夹权限或其他账户的数据可能限制扫描。若确实需要检查受限目录，可在系统设置中允许完全磁盘访问并重启本工具。驱动、系统扩展和安全软件请优先使用厂商卸载程序。</p>
  ${btn("privacy","打开完全磁盘访问权限","reveal")}
  <h3>本地记录</h3><p>卸载记录仅保存在本机，最多 40 条。应用不上传文件、不清空废纸篓，也不会强制结束进程。</p>`);
}
function scope(){
  const {report:r,size}=state.preview;
  const partial=[...(size.partial?[state.preview.app.path]:[]),...r.hits.filter(x=>x.size.partial).map(x=>x.path)];
  dialog("扫描范围",`<p>本次按规则检查了 ${r.locations} 个候选位置，自动跳过不存在的目录。</p>
    ${r.warnings.length?`<div class="alert"><div>${r.warnings.map(x=>h(short(x))).join("<br><br>")}</div></div>`:""}
    ${partial.length?`<h3>大小未完全统计</h3><p>部分目录无权读取或包含大量项目，显示的是估计下限。</p><div class="error-list">${partial.map(x=>h(short(x))).join("\n")}</div>`:""}
    ${state.preview.app.lookup&&!state.preview.app.id?"<h3>仅按名称查找</h3><p>本次只在当前用户的应用支持、偏好、缓存、状态和日志位置检查同名项目。系统级目录未参与本次查找。</p>":`
    <h3>当前用户</h3><p>检查资源库中的应用支持、偏好设置、缓存、日志、沙盒、共享容器、启动项、保存状态、WebKit、Cookie 和临时目录等。</p>
    <h3>整台 Mac</h3><p>检查 /Library 下的应用支持、缓存、启动服务、特权辅助工具和部分插件目录。如果存在安装收据，还会交叉核对安装组件。系统级项目可能需要管理员权限。</p>`}
    <h3>保护范围</h3><p>不会追踪符号链接，也不遍历私人文档、其他账户、钥匙串、云端备份或受保护的系统目录。应用自行保存在任意位置的文件可能无法识别。</p>
    ${btn("privacy","打开完全磁盘访问权限","reveal")}`);
}
function recordInfo(r){
  const moved=r.rows.filter(row=>!row.error&&!row.restored);
  const restored=r.rows.filter(row=>row.restored);
  const failed=r.rows.filter(row=>row.error);
  const count=moved.length,volume=bytes(moved.reduce((a,x)=>a+x.bytes,0));
  return {count,volume,restored:restored.length,failed:failed.length};
}
function recordActions(r,full){
  const attr=`data-at="${r.at}"`;
  return `<div class="buttons">${r.restore?btn("recover","撤销本次","undo",full?"secondary":"plain-link",attr):""}${r.rescan&&!full?btn("scanRecord","复查残留","reload","link",attr):""}</div>`;
}
function recordDetails(r){
  return r.rows.map((row,i)=>`<div class="line-item">
    <span style="color:${row.error?"var(--bad)":row.restored?"var(--blueText)":"var(--green)"}">${icon(row.error?"alert":row.restored?"undo":"circle",17)}</span>
    <div class="line-copy"><span class="path wrap" dir="ltr">${h(short(row.source))}</span>
    ${row.error?`<span class="problem wrap">${h(row.error)}</span>`:`<span class="row-sub">${row.restored?"已放回":"已移入废纸篓"}</span>`}</div>
    <span class="bytes">${row.error?"—":bytes(row.bytes)}</span>
    ${row.destination||row.error||row.restored?ib("showRecord","reveal","在访达中显示",`data-at="${r.at}" data-i="${i}"`):""}
    </div>`).join("");
}
function records(data){
  state.mode="records";state.history=data;state.preview=null;state.ticket=0;state.selected=-1;
  $("recentCount").textContent=data.length||"";list();
  const header=`<div class="page-header bar"><div><h1>卸载记录</h1><p>仅在本机保留最近 40 条记录</p></div>${data.length?btn("clearRecords","清空记录","","plain-link"):""}</div>`;
  const items=data.map(r=>{
    const {restored,failed}=recordInfo(r);
    const initial=r.rows.filter(item=>!item.error);
    const original=bytes(initial.reduce((sum,item)=>sum+item.bytes,0));
    return `<section class="record">
      <div class="bar"><div><h3 class="wrap">${h(r.app.name)}</h3><div class="hint">${h(formatDate(r.at))} · ${initial.length} 项 · ${original}${restored?` · 已放回 ${restored} 项`:""}${failed?` · ${failed} 项失败`:""}${r.stopped?" · 已停止":""}</div></div>
      ${recordActions(r,false)}</div>
      <details><summary>查看文件路径</summary>${recordDetails(r)}</details></section>`;
  }).join("");
  $("content").innerHTML=header+(data.length?`<div class="scroll">${items}</div><div class="footer bar"><p class="note">退出后可按记录中的路径，在废纸篓中手动放回文件。</p></div>`:empty("history","暂无卸载记录","完成卸载后，可在这里复查残留和查看文件去向。",btn("back","返回应用列表","grid")));
}
function result(m){
  const p=m.data,r=m.record;
  const {count,volume,failed}=recordInfo(r);
  const remaining=p.report.hits.length,issues=p.report.warnings.length;
  const ok=!r.stopped&&!failed;
  const title=r.stopped?"已停止清理":failed?"部分项目未能移走":r.rows.some(x=>x.source===p.app.path)?"应用已卸载":"清理完成";
  state.mode="result";state.result=m;state.ticket=p.ticket;state.preview=p;state.open.clear();state.chosen.clear();
  const gone=state.apps.find(a=>a.path===p.app.path);
  if(gone)state.hidden.add(gone.i);
  state.selected=-1;
  $("recentCount").textContent=m.history;list();
  const summary=remaining?`仍有 ${remaining} 项关联文件保留在原处，可继续核对。`:"已复查，未发现其他符合规则的残留。";
  $("content").innerHTML=`<div class="result-top"><div class="cluster">
    <div class="big-result ${ok?"":"warn"}">${icon(ok?"check":"alert",29,2.1)}</div>
    <div><h1>${title}</h1><p class="wrap">${h(p.app.name)} · ${count} 项已移入废纸篓 · ${volume}</p></div></div></div>
    <div class="scroll"><div class="${remaining||issues?"alert":"status-box"}">${icon(remaining||issues?"info":"shield",17)}<div>${summary}${issues?` 另有 ${issues} 条扫描提示。`:""}</div></div>
    ${issues?btn("scope","查看扫描提示","info","link"):""}
    ${!m.saved?'<div class="alert">记录保存失败，本次仍可从窗口撤销。</div>':""}
    <section class="record"><div class="bar"><h3>处理结果</h3>${recordActions(r,true)}</div>${recordDetails(r)}</section></div>
    <footer class="bar footer"><p class="note">清空废纸篓后才会释放空间</p><div class="buttons">${remaining?btn("leftovers","复查残留","search","secondary"):""}${btn("back","完成","check","primary")}</div></footer>`;
  $("live").textContent=title;
}
function progress(m){
  if($("dialog").open)$("dialog").close();
  if(!$("busy").open){$("busy").showModal();$("stop").disabled=false;$("stop").textContent="停止";}
  $("jobName").textContent=m.text;$("jobProgress").max=Math.max(1,m.total);
  $("jobProgress").value=m.done;
  $("jobInfo").textContent=m.cancel?`已处理 ${m.done} / ${m.total} 项`:"请等待操作完成";
  $("stop").hidden=!m.cancel;
}
function errorUI(m){
  if(m.scan||!state.preview){
    state.mode="failed";state.preview=null;
    $("content").innerHTML=empty("alert","无法完成扫描",m.message,btn("refresh","刷新列表","reload"));
  }else {state.error=m.message;render(false)}
}
function back(){
  let first=visibleApps()[0];
  if(!first&&state.apps.length>state.hidden.size){$("query").value="";state.filter="all";first=visibleApps()[0];}
  if(first)choose(first.i);
  else {state.mode="empty";state.selected=-1;state.preview=null;state.ticket=0;list();$("content").innerHTML=empty("grid","选择一个应用","可以将 .app 拖入窗口，或从访达中选取。",btn("choose","添加应用","plus"));}
}
function statusUpdate(active){
  const previous=state.active;
  if(active.length===previous.size&&active.every(i=>previous.has(i)))return;
  state.active=new Set(active);list();
  if(previous.has(state.selected)!==state.active.has(state.selected))render();
}
function shortcut(key){
  if($("busy").open)return;
  if($("dialog").open)$("dialog").close();
  if(key==="find"){$("query").focus();$("query").select()}
  else if(key==="history")send("records");
  else if(key==="help")help();
}
window.receive=m=>{
  if(["records","scanning","loading","restored","result","failure"].includes(m.type)&&$("busy").open)$("busy").close();
  switch(m.type){
    case "loading":{
      state.loading=true;state.epoch=m.epoch;
      state.previous=current()?.path;
      if(!$("dialog").open) $("content").innerHTML=empty("spin","正在读取应用列表","");
      if(!state.apps.length)$("apps").innerHTML=empty("spin","正在查找应用","","",true);
      document.querySelector('[data-cmd="refresh"]').classList.add("loading");
      break;
    }
    case "catalog":{
      if(m.epoch!==state.epoch)return;
      document.querySelector('[data-cmd="refresh"]').classList.remove("loading");
      state.loading=false;state.home=m.home;state.hidden.clear();state.active=new Set(m.active);
      state.apps=m.apps.map((a,i)=>({...a,i}));
      $("recentCount").textContent=m.history||"";
      if(m.preferred!=null){$("query").value="";state.filter="all";}
      const apps=visibleApps();
      const idx=m.preferred??apps.find(a=>a.path===state.previous)?.i??apps[0]?.i;
      state.selected=-1;
      if(idx!=null)choose(idx);else {list();if(state.apps.length)filtered();else back()}
      break;
    }
    case "size":{
      if(m.epoch!==state.epoch||!state.apps[m.index])return;
      state.apps[m.index].size=m.size;
      const target=$("size-"+m.index);
      if(target)target.textContent=formatSize(m.size);
      if(state.sort==="size"||state.filter==="large")deferList();
      break;
    }
    case "icon":{
      if(m.epoch!==state.epoch||!state.apps[m.index])return;
      const a=state.apps[m.index];a.icon=m.icon;
      const target=$("icon-"+a.i);
      if(target)target.innerHTML=appIcon(a);
      if($("heroIcon")&&(a.i===state.selected||state.preview?.app.path===a.path))$("heroIcon").innerHTML=appIcon(a,true);
      break;
    }
    case "status":if(m.epoch===state.epoch)statusUpdate(m.active);break;
    case "lookupError":{
      if($("dialog").open&&$("lookupError")){$("lookupError").textContent=m.message;$("lookupError").hidden=false;}
      else toast(m.message);
      break;
    }
    case "scanning":{
      if($("dialog").open&&$("lookupForm"))$("dialog").close();
      if(m.app.installed&&current()?.path!==m.app.path)return;
      if(!m.app.installed){state.selected=-1;list();}
      state.mode="scanning";state.ticket=m.ticket;state.preview=null;loading(m.app);break;
    }
    case "preview":if(state.ticket===m.data.ticket&&state.mode==="scanning")setPreview(m.data);break;
    case "toast":toast(m.text);break;
    case "drop":$("drop").hidden=!m.show;break;
    case "shortcut":shortcut(m.key);break;
    case "records":records(m.records);break;
    case "progress":progress(m);break;
    case "failure":errorUI(m);break;
    case "result":result(m);break;
    case "restored":{
      state.hidden.clear();state.previous=null;
      if(m.errors.length)dialog("部分项目未能放回",`<p>请在卸载记录中查看原路径。</p><div class="error-list">${h(m.errors.join("\n"))}</div>`);
      else toast(m.saved?"项目已放回原位置。":"文件已放回，但记录尚未更新。");
      break;
    }
  }
};
function toggle(key){
  if(state.open.has(key))state.open.delete(key);else state.open.add(key);
  render();
}
function filtered(){
  list();
  const visible=visibleApps();
  if(visible.some(a=>a.i===state.selected))return;
  if(visible.length)choose(visible[0].i);
  else{
    state.mode="empty";state.selected=-1;state.preview=null;state.ticket=0;
    $("content").innerHTML=empty("search","未找到应用","试试其他名称、应用标识，或直接选取一个 .app 文件。",btn("choose","添加应用","plus"));
  }
}
document.addEventListener("click",e=>{
  const action=e.target.closest("[data-cmd]"),row=e.target.closest("[data-app]"),parent=e.target.closest("[data-toggle]");
  if(!e.target.closest(".searchbar"))closeSort();
  if(row){choose(Number(row.dataset.app));return;}
  if(!action&&parent&&!e.target.closest("label")){toggle(parent.dataset.toggle);return;}
  if(!action||action.disabled)return;
  if(state.loading&&!["help","close","privacy","refresh"].includes(action.dataset.cmd))return;
  const {cmd,key,i,value,at}=action.dataset,ticket=state.ticket;
  switch(cmd){
    case "lookup":lookup();break;
    case "help":help();break;
    case "scope":scope();break;
    case "close":$("dialog").close();break;
    case "sort":if(!value){sorting();break}state.sort=value;closeSort();list();revealSelection();break;
    case "filter":state.filter=value;closeSort();filtered();revealSelection();break;
    case "reset":state.filter="all";$("query").value="";filtered();break;
    case "toggle":toggle(key);break;
    case "suggest":suggest();render();break;
    case "all":{
      const hits=state.preview.report.hits;
      const value=state.chosen.size!==hits.filter(h=>!h.locked).length;
      state.chosen.clear();
      if(value)hits.forEach((hit,idx)=>{if(!hit.locked){state.chosen.add(idx);if(hit.review)state.open.add(hit.category)}});
      render();break;
    }
    case "remove":send(cmd,{ticket,items:[...state.chosen].sort((a,b)=>a-b)});break;
    case "rescan":case "quitApp":send(cmd,{ticket});break;
    case "reveal":send(cmd,{ticket,index:i==null?null:Number(i)});break;
    case "showRecord":send(cmd,{at:Number(at),index:Number(i)});break;
    case "scanRecord":case "recover":send(cmd,{at:Number(at)});break;
    case "stop":action.disabled=true;action.textContent="正在停止…";send(cmd);break;
    case "back":back();break;
    case "leftovers":setPreview(state.result.data);break;
    case "choose":case "refresh":case "records":case "clearRecords":case "privacy":send(cmd);break;
  }
});
document.addEventListener("change",e=>{
  const el=e.target,{group,hit}=el.dataset;
  if(!state.preview || (group===undefined&&hit===undefined))return;
  state.preview.report.hits.forEach((row,i)=>{
    if((group===row.category||i===Number(hit))&&!row.locked) {
      if(el.checked){state.chosen.add(i);if(row.review)state.open.add(row.category);}
      else state.chosen.delete(i);
    }
  });
  render();
});
document.addEventListener("keydown",e=>{
  if($("busy").open||$("dialog").open)return;
  const el=document.activeElement;
  if(e.key==="Escape"){
    if(!$("sortMenu").hidden){closeSort();$("sortButton").focus()}
    else if($("query").value){$("query").value="";filtered()}
    else if(state.mode==="records")back();
  }
  if((e.key==="ArrowDown"||e.key==="ArrowUp")&&(el?.dataset.app!==undefined||el===$("query"))){
    e.preventDefault();const arr=visibleApps(),at=arr.findIndex(a=>a.i===state.selected);
    const to=el===$("query")?0:Math.min(arr.length-1,Math.max(0,at+(e.key==="ArrowDown"?1:-1)));
    if(arr[to])choose(arr[to].i,true);
  }
  if(e.key==="Enter"&&el?.dataset.app!==undefined)choose(Number(el.dataset.app),true);
  if(e.key==="Enter"&&el===$("query")){const first=visibleApps()[0];if(first)choose(first.i,true);}
});
$("query").addEventListener("input",e=>{if(!e.isComposing)filtered()});
$("query").addEventListener("compositionend",filtered);
$("query").addEventListener("focus",closeSort);
$("busy").addEventListener("cancel",e=>e.preventDefault());
$("dialog").addEventListener("click",e=>{if(e.target===$("dialog"))$("dialog").close()});
document.addEventListener("contextmenu",e=>{if(!e.target.closest("input,.path,.copyable,.wrap"))e.preventDefault()});
setInterval(()=>{if(!document.hidden&&!state.loading&&!$("busy").open)send("status")},3500);
send("ready");
