//! Yerleşik eklentiler. Her biri sayfada çalışan kısa bir betiktir; dışarıdan kod inmez.

/// (anahtar, simge, tr ad, en ad, tr açıklama, en açıklama, betik, baştan açık)
pub type Addon = (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str, bool);
pub const LIST: [Addon; 8] = [
    ("reklam", "shield", "Reklam engelleyici", "Ad blocker", "Reklam, ölçüm ve izleme istekleri yüklenmez, boş kalan reklam kutuları gizlenir", "Ad, analytics and tracking requests do not load and empty ad boxes are hidden",
        "css('ins.adsbygoogle,.adsbygoogle,[id^=google_ads],[id^=div-gpt-ad],[class^=ad-slot],[class*=\" ad-slot\"],iframe[src*=doubleclick],iframe[src*=googlesyndication],[id^=taboola],[class^=trc_],.OUTBRAIN,[data-ad-client]{display:none!important}')", true),
    ("cerez", "cookie", "Çerez sorularını gizle", "Hide cookie pop-ups", "Yaygın çerez izni pencerelerini kapatır; izin vermiş sayılmazsın", "Hides the common consent pop-ups without agreeing to them",
        "css('#onetrust-consent-sdk,#onetrust-banner-sdk,#CybotCookiebotDialog,#CybotCookiebotDialogBodyUnderlay,#didomi-host,#qc-cmp2-container,.qc-cmp2-container,#usercentrics-root,#sp_message_container,[id^=sp_message_container],.fc-consent-root,#cookie-law-info-bar,.cc-window,#truste-consent-track,.truste_overlay,.truste_box_overlay,.osano-cm-window,#cookiescript_injected,#iubenda-cs-banner,.efilli-layout-dynamic,efilli-layout-dynamic,#cmpbox,#cmpbox2,.cky-consent-container,.cky-overlay{display:none!important}body.didomi-popup-open,html.sp-message-open,body.sp-message-open,body.cmpwrapper,body.ot-overflow-hidden{overflow:auto!important;position:static!important}')", true),
    // Android 13 ve sonrasında işi web motoru yapar; betik yalnız eski telefonlar içindir.
    ("koyu", "dark_mode", "Koyu sayfalar", "Dark pages", "Site kendi koyu temasını kullanır, yoksa Android koyulaştırır", "Sites use their own dark theme, Android darkens the rest",
        "if(d.readyState!='complete')return 0;setTimeout(function(){var x=d.elementFromPoint(innerWidth/2,innerHeight/2),c;for(;x;x=x.parentElement){c=getComputedStyle(x).backgroundColor.match(/[\\d.]+/g);if(c&&(c.length<4||+c[3]>.5))break;c=null}c=c||[255,255,255];if(+c[0]+ +c[1]+ +c[2]<380)return;css('html{background:#fff!important;filter:invert(.91) hue-rotate(180deg)!important}img,video,picture,canvas,iframe,svg image,[style*=background-image]{filter:invert(1) hue-rotate(180deg)!important}picture img{filter:none!important}')},600)", false),
    ("veri", "data_saver_on", "Veri tasarrufu", "Data saver", "Resimler yüklenmez; yavaş bağlantıda sayfa hızlı açılır", "Pictures do not load, so pages open fast on a slow connection", "", false),
    ("oynatma", "play_disabled", "Oynatmayı bana bırak", "Stop autoplay", "Sayfadaki videolar sen dokunmadan başlamaz", "Videos do not start until you tap",
        "var t=0;d.addEventListener('touchend',function(){t=Date.now()},true);d.addEventListener('play',function(e){if(Date.now()-t>6000)e.target.pause()},true);d.querySelectorAll('video,audio').forEach(function(v){v.autoplay=false;v.pause()})", false),
    ("secim", "select_all", "Kopyalama kilidini aç", "Unlock copying", "Yazı seçmeyi engelleyen sitelerde de seçebilirsin", "Select text even on sites that forbid it",
        "css('*{-webkit-user-select:text!important;user-select:text!important}');['copy','cut','contextmenu','selectstart'].forEach(function(n){d.addEventListener(n,function(e){e.stopImmediatePropagation()},true)})", false),
    ("sabit", "keep_off", "Yapışkan çubukları çöz", "Unstick floating bars", "Ekranın üstünü altını kaplayan sabit şeritler sayfayla kayar", "Bars glued to the top and bottom scroll away with the page",
        "function go(){d.querySelectorAll('body *').forEach(function(x){var s=getComputedStyle(x);if((s.position=='fixed'||s.position=='sticky')&&x.offsetHeight<innerHeight*.4&&x.offsetWidth>innerWidth*.7)x.style.setProperty('position','static','important')})}go();setTimeout(go,1500)", false),
    ("yazi", "text_fields", "Kolay okunan yazı", "Readable font", "Bütün sitelerde sade yazı tipi ve geniş satır aralığı", "A plain font and wider line spacing on every site",
        "css('body,p,li,td,a,h1,h2,h3,h4,input,button,article *{font-family:sans-serif!important}p,li{line-height:1.65!important}')", false),
];

/// Betiği bir sayfada yalnız bir kez çalışacak biçimde sarar. Betik 0 döndürürse (sayfa hazır değil) sonra yinelenir.
pub fn wrap(key: &str, js: &str) -> String {
    format!("(function(){{try{{var w=window,d=document,k='wk_{key}';if(w[k]||!d.documentElement)return;function css(t){{var s=d.createElement('style');s.textContent=t;d.documentElement.appendChild(s)}}var r=(function(){{{js}}})();if(r!==0)w[k]=1}}catch(e){{}}}})()")
}

/// Okuma görünümü: sayfanın asıl yazısını bulur, gerisini atar.
pub const READER: &str = r#"(function(){try{var d=document,best=null,top=0;
d.querySelectorAll('article,main,[role=main],section,div').forEach(function(x){var n=0;x.querySelectorAll(':scope>p,:scope>div>p,:scope>section>p').forEach(function(p){n+=p.textContent.length});if(x.tagName=='ARTICLE')n*=1.5;if(n>top){top=n;best=x}});
if(!best||top<300)return;
var t=(d.querySelector('h1')||{}).textContent||d.title,out=d.createElement('div'),seen=[];
best.querySelectorAll('p,h2,h3,h4,ul,ol,blockquote,pre,img,figure').forEach(function(x){if(seen.some(function(s){return s.contains(x)}))return;if(x.closest('nav,aside,footer,form,button'))return;if(x.tagName=='IMG'&&(x.naturalWidth<200))return;seen.push(x);var c=x.cloneNode(true);c.querySelectorAll('script,style,iframe,button,form').forEach(function(y){y.remove()});[c].concat([].slice.call(c.querySelectorAll('*'))).forEach(function(y){var a=['src','srcset','href','alt'];[].slice.call(y.attributes||[]).forEach(function(z){if(a.indexOf(z.name)<0)y.removeAttribute(z.name)})});out.appendChild(c)});
var b=d.createElement('body'),h=d.createElement('h1');h.textContent=t.trim();b.appendChild(h);b.appendChild(out);
var s=d.createElement('style');s.textContent='html{background:#121212!important;filter:none!important}body{background:#121212!important;color:#e8e8e8!important;font:19px/1.7 sans-serif!important;max-width:38em;margin:0 auto!important;padding:22px 20px 60px!important}h1{font-weight:300!important;font-size:34px;line-height:1.2;color:#fff}h2,h3,h4{font-weight:400;color:#fff}img,figure{max-width:100%!important;height:auto!important;margin:12px 0;filter:none!important}a{color:#6fb1ff}pre{overflow:auto;background:#222;padding:12px}blockquote{border-left:3px solid #6fb1ff;margin:0;padding-left:14px;color:#bbb}';
d.head.querySelectorAll('style,link[rel=stylesheet]').forEach(function(x){x.remove()});d.querySelectorAll('body style').forEach(function(x){x.remove()});d.documentElement.replaceChild(b,d.body);d.head.appendChild(s);scrollTo(0,0)}catch(e){}})()"#;
