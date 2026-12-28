'use strict';
(async function () {
    const $ = id => document.getElementById(id);
    const append = (parent, tag, cls, label) => {
        const el = document.createElement(tag);
        if (cls) el.className = cls;
        if (label != null) el.textContent = label;
        if (parent) parent.append(el);
        return el;
    };
    const icon = (name, degrees=0) => '<svg aria-hidden="true" style="transform:rotate('+degrees+'deg)"><use href="#i-'+name+'"/></svg>';
    const clamp = (n,lo,hi)=>Math.max(lo,Math.min(n,hi));
    function button(parent, cls, name, onClick) {
        const b=append(parent,'button',cls);
        b.type='button';b.title=name;b.setAttribute('aria-label',name);
        b.onclick=onClick;
        return b;
    }
    const select=(el,on)=>el.setAttribute('aria-pressed',String(on));
    const storageKey='mewstep.local.v1';
    const defaults={cat:0,size:100,speed:1,level:55,mute:false,calm:matchMedia('(prefers-reduced-motion:reduce)').matches,pointer:false};
    let cfg={...defaults};
    try {Object.assign(cfg,JSON.parse(localStorage.getItem(storageKey)||'{}'));} catch{}
    if(!Number.isInteger(cfg.cat)||cfg.cat<0||cfg.cat>3)cfg.cat=0;
    cfg.size=Number.isFinite(+cfg.size)?clamp(+cfg.size,55,135):defaults.size;
    const persist=()=>{try{localStorage.setItem(storageKey,JSON.stringify(cfg));}catch{}};
    const names=['蓝猫','狸花','布偶','奶牛猫'];
    const titles=['待机','散步','奔跑','坐下','加载','趴下','睡觉','醒来','左爪拍地','右爪拍地','双爪拍地','转晕摔倒','呼噜转圈','伸懒腰','喵喵叫','翻滚','拖图标'];
    const moves=[
        ['移动',1,2,.52,[0,1,2,7],'慢移散步，快移奔跑'],
        ['左键',8,0,.2,[8],'左键拍地'],
        ['右键',9,0,.2,[9],'右键拍地，或长按屏幕'],
        ['中键',10,0,.2,[10],'按下滚轮，或三指轻点，双爪拍地'],
        ['毛线球',16,1,.45,[13],'显示或收起毛线球。点击弹出，按住拖动，甩手抛出'],
        ['加载',4,0,.38,[4],'按 L 键'],
        ['滚动',15,0,.51,[15],'滚轮控制翻滚，移动鼠标可以带着猫一起滚'],
        ['音量',14,0,.32,[14],'调整音量或按 V 键'],
        ['轻摇',12,0,.17,[12],'小幅左右摇动鼠标'],
        ['猛摇',11,0,.59,[11],'快速大幅来回摇动'],
        ['拖图标',16,6,.28,[16],'按住右上角的便签，向不同方向拖动'],
        ['休息',6,0,.35,[3,5,6],'停下鼠标让猫咪睡觉']
    ];
    const input=Uint8Array.from(atob(bytes),ch=>ch.charCodeAt(0));
    const {instance}=await WebAssembly.instantiate(input,{});
    const core=instance.exports;
    const count=i=>core.frames(i);
    const duration=i=>core.duration(i);
    const call=(id,val=0)=>core.interact(id,val);
    const pxCache = new Map();
    let cacheBytes=0;
    function render(canvas,cat,clip,dir,frame,n,flags=0,remember=false) {
        const key=[cat,clip,dir,frame,n,flags].join('.');
        if(canvas.dataset.key===key)return;
        let image=pxCache.get(key);
        if(!image){
            const address=core.pixels(cat,clip,dir,frame,n,flags);
            const clamped=new Uint8ClampedArray(core.memory.buffer,address,n*n*4);
            image=new ImageData(remember?clamped.slice():clamped,n,n);
            if(remember){
                while(cacheBytes+n*n*4>24*1024*1024&&pxCache.size){
                    const first=pxCache.keys().next().value;
                    cacheBytes-=pxCache.get(first).data.byteLength;pxCache.delete(first);
                }
                pxCache.set(key,image);cacheBytes+=image.data.byteLength;
            }
        }
        if(canvas.width!==n)canvas.width=canvas.height=n;
        canvas.getContext('2d').putImageData(image,0,0);
        canvas.dataset.key=key;
    }
    let ac=null,bufferBank=[],master,lastFx=0;
    function audioUnlock(){
        if(cfg.mute||cfg.level===0)return;
        try {
            if(!ac){
                ac=new AudioContext();master=ac.createGain();master.gain.value=cfg.level/100;master.connect(ac.destination);
                for(let i=1;i<=4;i++){
                    const p=core.sound_ptr(i),n=core.sound_len(i);
                    bufferBank[i]=ac.decodeAudioData(core.memory.buffer.slice(p,p+n));
                }
            }
            if(ac.state==='suspended')ac.resume().catch(()=>{});
        } catch{}
    }
    const voice=[.97,1.13,1.04,.89],voicePurr=[.94,1.02,1.08,.9],voiceGain=[1,.88,1.06,.94],voiceEcho=[.3,.5,.18,.42],voiceDelay=[620,800,550,720];
    async function sound(i,gain=1,rate=null){
        if(!i||cfg.mute||!cfg.level||document.hidden||!ac||!bufferBank[i])return;
        const now=performance.now();if(i===3&&now-lastFx<125)return;
        lastFx=now;
        try{
            const src=ac.createBufferSource();src.buffer=await bufferBank[i];
            if(cfg.mute||document.hidden)return;
            src.playbackRate.value=rate??(i<=2?voice[cfg.cat]:i===4?voicePurr[cfg.cat]:1);
            const g=ac.createGain();g.gain.value=gain*voiceGain[cfg.cat];
            src.connect(g);g.connect(master);src.start();
            if(i===1&&gain>=1&&Math.random()<voiceEcho[cfg.cat])setTimeout(()=>sound(1,.5),voiceDelay[cfg.cat]);
        }catch{}
    }
    document.addEventListener('pointerdown',audioUnlock,{capture:true});
    document.addEventListener('keydown',audioUnlock,{capture:true});
    const arena=$('arena'),pet=$('pet'),ball=$('ball'),dock=$('dock');
    let gallery=false,spriteSize=300,canvasSize=400,hover=-1,active=-1,last=0,hoverAt=0;
    let pointer=null,holdTimer=0,toastTimer=0,tap=null;
    const touches=new Map();
    const thumbnails=[];
    const demo={clip:1,dir:2,rate:1,frame:0,playing:!cfg.calm,elapsed:0,bones:false};
    const carousel={idx:0,at:0,until:0};
    const winding=document.createElement('canvas');
    function say(text){
        $('toast').textContent=text;$('toast').classList.add('show');
        clearTimeout(toastTimer);toastTimer=setTimeout(()=>$('toast').classList.remove('show'),1250);
    }
    function resize(){
        if(gallery)return;
        const w=arena.clientWidth,h=arena.clientHeight;
        const span=Math.min(w*.34,h*.30,Math.max(160,innerHeight*.206));
        const zoom=cfg.size/100;
        spriteSize=Math.max(1,Math.round(span*zoom));
        canvasSize=clamp(Math.round(spriteSize*Math.min(devicePixelRatio,1.45)),112,510);
        core.resize(w,h,spriteSize,cfg.speed,+cfg.calm,zoom);
        pet.style.width=pet.style.height=spriteSize+'px';
        const hotspot=Math.round(16*zoom);
        if(winding.width!==hotspot*2){
            render(winding,0,0,0,0,hotspot*2,16);
            arena.style.setProperty('--winding','url("'+winding.toDataURL()+'") '+hotspot+' '+hotspot+', default');
        }
        const ballSize=Math.round(core.prop(8)*core.prop(13));
        ball.style.width=ball.style.height=ballSize+'px';
        render(ball.firstElementChild,0,0,0,core.prop(7),Math.max(90,ballSize*2),8);
        arrangeNotes();
    }
    function drawDock(i,animated=false,t=0){
        const [,c,dir,phase]=moves[i];
        const index=animated?Math.floor((t/duration(c))%1*count(c)):Math.floor(phase*count(c));
        render(thumbnails[i],cfg.cat,c,dir*8,index,128,0,animated);
    }
    function preview(i){
        const c=moves[i][1];
        if(i===4){call(6);return;}
        call(7);
        if(i===0){
            const x=arena.clientWidth*.72,y=arena.clientHeight*.53;
            core.point(x,y,0);
        }else if(c===6){call(2,5);}
        else{call(2,c);}
        if(i===7&&cfg.mute)say('已静音，点击扬声器开启声音');
    }
    moves.forEach(([title,c,d,phase,list,hint],i)=>{
        const b=button(dock,'',title,()=>preview(i));b.title=hint;
        append(b,'i');thumbnails.push(append(b,'canvas'));append(b,'span','',title);
        b.addEventListener('pointerenter',e=>{if(e.pointerType==='mouse'){hover=i;hoverAt=performance.now();}});
        b.addEventListener('pointerleave',()=>{hover=-1;drawDock(i);});
    });
    function switchCat(id,quiet=false){
        cfg.cat=id;core.select_cat(id,+quiet);
        [...$('cats').children].forEach((b,i)=>select(b,id===i));
        for(let i=0;i<moves.length;i++)drawDock(i);
        document.title=names[id]+' · 爪爪跟班';
        previewRows(true);persist();
    }
    names.forEach((name,i)=>{
        const b=button($('cats'),'',name,()=>switchCat(i));
        render(append(b,'canvas'),i,0,0,0,88,4);
    });
    function sync(){
        $('size').value=cfg.size;$('size-value').textContent=cfg.size+'%';
        $('volume').value=cfg.level;$('volume-value').textContent=cfg.mute?'静音':cfg.level+'%';
        $('pointer').checked=cfg.pointer;$('calm').checked=cfg.calm;$('speed').value=cfg.speed;
        const quiet=cfg.mute||!cfg.level;
        $('mute').innerHTML=icon(quiet?'quiet':'speaker');
        $('mute').title=quiet?'开启声音 (M)':'静音 (M)';select($('mute'),!quiet);
        arena.classList.toggle('vanish',!cfg.pointer);
        if(master)master.gain.setTargetAtTime(quiet?0:cfg.level/100,ac.currentTime,.015);
        persist();resize();
    }
    $('pointer').onchange=e=>{cfg.pointer=e.target.checked;sync();};
    $('size').oninput=e=>{cfg.size=+e.target.value;sync();};
    $('volume').oninput=e=>{cfg.level=+e.target.value;cfg.mute=!cfg.level;sync();};
    $('volume').onchange=()=>{audioUnlock();call(2,14);if(!cfg.mute&&cfg.level)sound(1,.7);};
    $('speed').onchange=e=>{cfg.speed=+e.target.value;sync();};
    $('calm').onchange=e=>{cfg.calm=e.target.checked;sync();if(cfg.calm)playPause(false);};
    $('mute').onclick=()=>{
        cfg.mute=!(cfg.mute||!cfg.level);
        if(!cfg.mute&&!cfg.level)cfg.level=55;
        sync();if(!cfg.mute){audioUnlock();sound(2);}
    };
    $('reset').onclick=()=>{
        cfg={...defaults};sync();switchCat(0,true);call(5);restoreNotes();options(false);say('已恢复默认设置');
    };
    function options(on){$('options').hidden=!on;$('settings').setAttribute('aria-expanded',String(on));}
    $('settings').onclick=()=>options($('options').hidden);
    $('dismiss').onclick=()=>options(false);
    document.addEventListener('pointerdown',e=>{
        if(!e.target.closest('#options,#settings'))options(false);
        if(!e.target.closest('#context,.sub-menu'))closeMenu();
    });
    const coords=e=>{const r=arena.getBoundingClientRect();return [e.clientX-r.left,e.clientY-r.top];};
    function move(e){const [x,y]=coords(e);core.point(x,y,+(e.pointerType!=='touch' && (e.buttons&1)!==0 && e.type!=='pointerdown'));}
    function finish(e){
        if(e.pointerType==='touch'){
            if(touches.size===2&&touches.has(e.pointerId))call(12);
            touches.delete(e.pointerId);
        }
        clearTimeout(holdTimer);
        if(e.pointerId===pointer){
            if(e.type==='pointerup'){
                core.point(...coords(e),1);
                call(4);
            }else call(11);
            pointer=null;ball.classList.remove('dragging');
        }else if(pointer===null)call(8);
    }
    arena.addEventListener('pointerdown',e=>{
        if(e.target.closest('.note'))return;
        if(e.pointerType==='touch'){
            touches.set(e.pointerId,coords(e));
            if(touches.size>=2){tap=null;clearTimeout(holdTimer);if(touches.size===3)call(0,1);return;}
        }
        move(e);
        if(core.prop(17)){
            if(e.button===2){call(6);return;}
            if(e.button!==0)return;
            e.preventDefault();pointer=e.pointerId;ball.setPointerCapture(pointer);call(3);return;
        }
        if(e.pointerType==='touch'){
            const id=e.pointerId;tap=coords(e);
            holdTimer=setTimeout(()=>{if(touches.size===1&&touches.has(id)){call(0,2);touches.set(id,null);}},490);
        }else{
            if(e.button===0)arena.setPointerCapture(e.pointerId);
            call(10,e.button);
        }
    });
    arena.addEventListener('pointermove',e=>{
        if(e.target.closest('.note'))return;
        if(e.pointerType==='touch'){
            const prev=touches.get(e.pointerId);if(!prev)return;
            const xy=coords(e);touches.set(e.pointerId,xy);
            if(touches.size===2){
                const dx=xy[0]-prev[0],dy=xy[1]-prev[1];
                if(Math.abs(dx)+Math.abs(dy)>2)core.wheel2(dx,dy);
                return;
            }
            if(touches.size>2)return;
            if(tap&&Math.hypot(xy[0]-tap[0],xy[1]-tap[1])>7){clearTimeout(holdTimer);tap=null;}
        }
        move(e);
    });
    arena.onpointerup=e=>{
        if(e.pointerType==='touch'&&touches.size===1&&touches.get(e.pointerId)&&pointer===null&&tap&&holdTimer)call(0,0);
        tap=null;finish(e);
    };
    arena.onpointercancel=e=>{call(11);finish(e);};ball.onlostpointercapture=finish;
    arena.oncontextmenu=e=>e.preventDefault();
    arena.onauxclick=e=>e.preventDefault();
    arena.addEventListener('wheel',e=>{
        if(e.ctrlKey||e.metaKey)return;
        e.preventDefault();
        // One typical wheel detent is three lines or 120 wheel units.
        const unit=e.deltaMode===WheelEvent.DOM_DELTA_LINE?40:e.deltaMode===WheelEvent.DOM_DELTA_PAGE?120:1;
        core.wheel2((e.deltaX||0)*unit,(e.deltaY||0)*unit);
    },{passive:false});
    window.addEventListener('blur',()=>{call(11);pointer=null;touches.clear();clearTimeout(holdTimer);});
    function drawPlay(dt,now){
        const cue=core.step(dt);if(cue)sound(cue);
        const x=core.prop(0),y=core.prop(1),c=core.prop(2),d=core.prop(3),f=core.prop(4);
        pet.style.zIndex=String(core.prop(16));
        pet.style.transform='translate3d('+Math.round(x-spriteSize*.5)+'px,'+Math.round(y-spriteSize*.5)+'px,0)';
        // Live joint interpolation happens inside the same motion engine as the native host.
        render(pet,cfg.cat,c,d,f,canvasSize,512+core.prop(12)*1024);
        ball.hidden=!core.prop(14);
        if(!ball.hidden){
            const bw=Math.round(core.prop(8)*core.prop(13));
            ball.style.transform='translate3d('+Math.round(core.prop(5)-bw*.5)+'px,'+Math.round(core.prop(6)-bw*.5)+'px,0)';
            render(ball.firstElementChild,0,0,0,core.prop(7),Math.max(90,bw*2),8);
        }
        const which=core.prop(15)?4:moves.findIndex(m=>m[4].includes(c));
        if(which!==active){
            if(active>=0)dock.children[active].classList.remove('on');
            if(which>=0)dock.children[which].classList.add('on');
            active=which;
        }
        if(hover>=0&&!cfg.calm){drawDock(hover,true,(now-hoverAt)/1000);carousel.at=now;}
        else if(!cfg.calm){
            // When idle, the dock gently demos each action in turn.
            if(now-carousel.at>2600){carousel.at=now;carousel.idx=(carousel.idx+1)%moves.length;carousel.until=now+2100;}
            drawDock(carousel.idx,now<carousel.until,now<carousel.until?(now-(carousel.until-2100))/1000:0);
        }else drawDock(carousel.idx);
    }
    // The note is a local play prop. File-like actions affect only this page.
    const notes=$('notes'),reader=$('reader'),paper=$('paper');
    function arrangeNotes(){
        [...notes.children].forEach((n,i)=>{
            const x=Number(n.dataset.x??(arena.clientWidth-n.offsetWidth-16));
            const y=Number(n.dataset.y??(18+i*(n.offsetHeight+10)));
            n.style.left=clamp(x,0,Math.max(0,arena.clientWidth-n.offsetWidth))+'px';
            n.style.top=clamp(y,0,Math.max(0,arena.clientHeight-n.offsetHeight))+'px';
        });
    }
    // Undo stack for note moves, renames, tags and lifecycle — Ctrl+Z walks back.
    const undoStack=[];
    function undoable(label,undo){undoStack.push({label,undo});if(undoStack.length>40)undoStack.shift();}
    function performUndo(){const u=undoStack.pop();if(!u)return false;u.undo();say('已撤销 · '+u.label);return true;}
    const TAGS=[['红','#ff5147'],['橙','#ff9f0a'],['黄','#ffd012'],['绿','#32d058'],['蓝','#2f8cff'],['紫','#bf5af2'],['灰','#98989d']];
    function setChip(n){
        n.querySelector('b.chip')?.remove();
        if(n.dataset.tag){const chip=append(n,'b','chip');chip.style.background=n.dataset.tag;}
    }
    function uniqueName(name){
        const taken=[...notes.querySelectorAll('.note span')].map(s=>s.textContent);
        if(!taken.includes(name))return name;
        const m=/^(.*?)(\.[^.]*)?$/.exec(name);let out=name,i=2;
        while(taken.includes(out)){out=m[1]+' '+i+(m[2]||'');i++;}
        return out;
    }
    // Finder-style context menu with separators, submenus, a tag strip and keyboard navigation.
    const menu=$('context');
    let sub=null,menuOwner=null,subTimer=0;
    function menuOpen(){return !menu.hidden;}
    function closeSub(){clearTimeout(subTimer);if(sub){sub.remove();sub=null;}}
    function closeMenu(){clearTimeout(subTimer);closeSub();menu.hidden=true;menu.replaceChildren();menuOwner=null;}
    function menuRows(host,items,onPick){
        for(const item of items){
            if(item==='-'){append(host,'hr');continue;}
            if(item.tags!==undefined){
                const row=append(host,'div','tag-row');row.setAttribute('role','group');row.setAttribute('aria-label','标签颜色');
                for(const [label,color] of TAGS){
                    const dot=append(row,'b');dot.style.background=color;dot.setAttribute('role','menuitemradio');
                    dot.setAttribute('aria-label',label);
                    if(item.tags.dataset.tag===color)dot.classList.add('on');
                    dot.onclick=()=>onPick(()=>{const old=item.tags.dataset.tag||'';item.tags.dataset.tag=color;setChip(item.tags);say('标签 · '+label);undoable('标签',()=>{item.tags.dataset.tag=old;setChip(item.tags);});});
                }
                continue;
            }
            const [label,act]=item;
            const b=button(host,'',label,()=>{
                if(Array.isArray(act)){openSub(b,act);return;}
                closeMenu();if(act)act();
            });
            b.textContent=label;b.setAttribute('role','menuitem');
            if(Array.isArray(act)){
                append(b,'span','arrow','▸');
                b.addEventListener('pointerenter',()=>{clearTimeout(subTimer);subTimer=setTimeout(()=>openSub(b,act),120);});
            }else b.addEventListener('pointerenter',()=>clearTimeout(subTimer));
        }
    }
    function openSub(anchor,items){
        closeSub();
        sub=document.createElement('div');sub.className='pop sub-menu';
        menuRows(sub,items,fn=>{closeMenu();fn();});
        for(const b of sub.querySelectorAll('button'))b.onclick=()=>{closeMenu();const label=b.textContent.replace('▸','');const it=items.find(x=>x!=='-'&&x[0]===label);if(it&&it[1])it[1]();};
        document.body.append(sub);
        const r=anchor.getBoundingClientRect();
        sub.style.left=Math.min(innerWidth-sub.offsetWidth-8,r.right+4)+'px';
        sub.style.top=Math.min(innerHeight-sub.offsetHeight-8,r.top-6)+'px';
    }
    function openMenu(items,x,y,owner){
        closeMenu();menuOwner=owner;
        menuRows(menu,items,fn=>{closeMenu();fn();});
        menu.hidden=false;
        menu.style.left=Math.min(Math.max(8,x),innerWidth-menu.offsetWidth-8)+'px';
        menu.style.top=Math.min(Math.max(8,y),innerHeight-menu.offsetHeight-8)+'px';
    }
    function menuNav(e){
        const panel=sub||menu;
        if(panel.hidden)return false;
        const rows=[...panel.querySelectorAll('button')];
        if(!rows.length)return false;
        let idx=rows.findIndex(b=>b.classList.contains('on'));
        const move=d=>{rows.forEach(b=>b.classList.remove('on'));idx=(idx+(idx<0?(d>0?0:-1):d)+rows.length)%rows.length;rows[idx].classList.add('on');};
        if(e.key==='ArrowDown'){move(1);}
        else if(e.key==='ArrowUp'){move(-1);}
        else if(e.key==='Enter'||e.key===' '){if(idx>=0)rows[idx].click();}
        else if(e.key==='ArrowRight'){if(idx>=0&&rows[idx].querySelector('.arrow'))rows[idx].click();}
        else if(e.key==='ArrowLeft'){if(sub)closeSub();}
        else return false;
        e.preventDefault();return true;
    }
    function noteMenu(n,x,y){
        const name=n.lastElementChild.textContent;
        openMenu([
            ['打开',()=>read(n)],
            ['打开方式',[['文本编辑（默认）',()=>read(n)],'-',['App Store…'],['其他…']]],
            '-',
            ['移到废纸篓',()=>{
                const parent=n.parentNode,next=n.nextSibling,oldX=n.dataset.x,oldY=n.dataset.y;
                n.remove();say('已移到废纸篓 · Ctrl+Z 撤销');
                undoable('移到废纸篓',()=>{parent.insertBefore(n,next);n.dataset.x=oldX;n.dataset.y=oldY;setChip(n);arrangeNotes();});
            }],
            '-',
            ['显示简介',()=>read(n,'info')],
            ['重命名',()=>read(n,'rename')],
            ['压缩“'+name+'”',()=>{
                const z=createNote(uniqueName(name.replace(/\.txt$/,'')+'.zip'),'zip');
                z.dataset.x=String(Number(n.dataset.x||0)+58);z.dataset.y=n.dataset.y;arrangeNotes();
                undoable('压缩',()=>z.remove());
            }],
            ['制作副本',()=>{
                const c=createNote(uniqueName(name.replace(/\.txt$/,'')+' 副本.txt'),'txt');
                c.dataset.x=n.dataset.x;c.dataset.y=String(Number(n.dataset.y||0)+58);arrangeNotes();
                undoable('制作副本',()=>c.remove());
            }],
            ['制作替身',()=>{
                const a=createNote(uniqueName(name.replace(/\.txt$/,'')+' 别名.txt'),'alias');
                a.dataset.x=String(Number(n.dataset.x||0)+58);a.dataset.y=String(Number(n.dataset.y||0)+58);arrangeNotes();
                undoable('制作替身',()=>a.remove());
            }],
            ['快速查看',()=>read(n)],
            '-',
            ['拷贝',()=>say('便签已拷贝')],
            ['共享…',()=>say('便签已准备好共享')],
            '-',
            {tags:n},
            '-',
            ['快捷操作',[['自定…',()=>say('已是全部便签操作')]]],
            ['服务',[['新建文本编辑窗口',()=>read(n)]]]
        ],x,y,n);
    }
    function read(n,type='read'){
        if(reader.open)reader.close();
        $('filename').textContent=n.lastElementChild.textContent;paper.replaceChildren();
        if(type==='read'){
            const kind=n.dataset.kind||'txt';
            if(kind==='zip')paper.innerHTML='<p><b>喵喵.txt</b></p><p>（压扁了，但还是一只猫）</p>';
            else if(kind==='alias')paper.innerHTML='<p>指向「喵喵.txt」的替身。</p><p>原文件还在桌面上。</p>';
            else paper.innerHTML='<p><b>今天的任务</b></p><p>跟上鼠标，左键和右键分别拍地。<br>拨一拨滚轮，再把毛线球抛给我。<br>轻摇鼠标，我会高兴地转圈。<br>摇太快就会晕倒，停一会儿我就睡着啦。</p><p><b>试试键盘</b></p><p>L 加载　V 喵喵叫　M 静音<br>音量加减键也会让我喵喵叫。<br>Ctrl+Z 撤销便签操作。<br>设置里打开方图模式，1:1 截图分享。<br>在动作图鉴里按空格暂停，按左右键逐帧看。</p>';
        }else if(type==='info'){
            const kind={txt:'纯文本便签',zip:'ZIP 归档',alias:'替身'}[n.dataset.kind||'txt'];
            const tag=n.dataset.tag?TAGS.find(t=>t[1]===n.dataset.tag)?.[0]:'无';
            const made=new Date().toLocaleDateString('zh-CN',{weekday:'long',year:'numeric',month:'long',day:'numeric'});
            append(paper,'p','','类型　'+kind);
            append(paper,'p','','大小　'+(n.lastElementChild.textContent.length*3)+' 字节（磁盘上 4 KB）');
            append(paper,'p','','位置　当前页面 · '+names[cfg.cat]+'的桌面');
            append(paper,'p','','创建　'+made);
            append(paper,'p','','标签　'+tag);
        }
        else{
            const old=n.lastElementChild.textContent;
            const form=append(paper,'form'),input=append(form,'input');
            input.value=old;input.maxLength=25;input.setAttribute('aria-label','便签名称');
            const ok=append(form,'button','pill','保存');ok.type='submit';
            form.onsubmit=e=>{e.preventDefault();const v=input.value.trim();
                if(v&&v!==old){n.lastElementChild.textContent=v;undoable('重命名',()=>{n.lastElementChild.textContent=old;arrangeNotes();});arrangeNotes();}
                reader.close();};
        }
        reader.showModal();if(type==='rename')paper.querySelector('input').select();
    }
    function createNote(label,kind='txt'){
        const n=button(notes,'note','打开便签',()=>{});
        n.dataset.kind=kind;
        n.innerHTML='<svg viewBox="0 0 44 54" aria-hidden="true"><path d="M2 1H29L42 14V53H2Z" fill="#fff" stroke="#c3c5c6" stroke-width="1"/><path d="M29 1V14H42" fill="#f2f2f2" stroke="#bfc0c2" stroke-width="1"/><path d="M9 20h25M9 25h20M9 30h23" stroke="#ced0d3"/><use href="#i-paw" x="16" y="35" width="13" height="13" color="#90949a"/></svg>';
        append(n,'span','',label);
        let drag=null;
        n.onpointerdown=e=>{
            if(e.button!==0)return;
            core.point(...coords(e),0);call(10,0);
            drag=[e.clientX,e.clientY,n.offsetLeft,n.offsetTop,0];
            n.setPointerCapture(e.pointerId);
        };
        n.onpointermove=e=>{
            if(!drag)return;
            core.point(...coords(e),1);
            if(Math.hypot(e.clientX-drag[0],e.clientY-drag[1])>6)drag[4]=1;
            n.dataset.x=drag[2]+e.clientX-drag[0];n.dataset.y=drag[3]+e.clientY-drag[1];
            if(drag[4])call(9,clamp((drag[3]-Number(n.dataset.y))/(spriteSize*.7),0,1));
            arrangeNotes();
        };
        n.onpointerup=()=>{
            if(!drag)return;
            const wasDrag=drag[4],from=[drag[2],drag[3]];
            drag=null;
            if(wasDrag)undoable('移动便签',()=>{n.dataset.x=from[0];n.dataset.y=from[1];arrangeNotes();});
            else read(n);
            call(9,0);
        };
        n.onlostpointercapture=()=>{
            if(!drag)return;
            if(drag[4]){const from=[drag[2],drag[3]];undoable('移动便签',()=>{n.dataset.x=from[0];n.dataset.y=from[1];arrangeNotes();});}
            call(8);call(9,0);drag=null;
        };
        n.ondblclick=()=>read(n);
        n.onkeydown=e=>{if(e.key==='Enter'||e.key===' '){e.preventDefault();read(n);}};
        n.oncontextmenu=e=>{e.preventDefault();noteMenu(n,e.clientX,e.clientY);};
        arrangeNotes();
        return n;
    }
    function restoreNotes(){notes.replaceChildren();createNote('喵喵.txt');}
    $('close-note').onclick=()=>reader.close();
    reader.onclick=e=>{const r=reader.getBoundingClientRect();if(e.target===reader&&(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom))reader.close();};
    // The gallery and playground share the same rig, frame indices, directions and timings.
    const clips=$('clips'),dirs=$('dirs'),rates=$('rates'),strips=$('strips');
    const scene=$('scene'),scrub=$('scrub');
    let stripKey='',live=null,lastPreview='',queued=0;
    function playPause(on){
        demo.playing=on;$('run').innerHTML=icon(on?'hold':'play');
        const n=on?'暂停':'播放';$('run').title=n;$('run').setAttribute('aria-label',n);
    }
    function setFrame(frame,stop=true){
        if(stop)playPause(false);demo.frame=(frame+count(demo.clip))%count(demo.clip);
        demo.elapsed=demo.frame/count(demo.clip)*duration(demo.clip);drawGallery(0);
    }
    function chooseClip(c,frame=0,start=!cfg.calm){
        demo.clip=c;scrub.max=count(c)-1;
        [...clips.children].forEach((b,i)=>select(b,i===c));
        playPause(start);setFrame(frame,false);
    }
    function direction(d){
        demo.dir=d;
        for(const el of dirs.querySelectorAll('button'))select(el,+el.dataset.d===d);
        previewRows(true);drawGallery(0);
    }
    function pace(rate){
        demo.rate=rate;[...rates.children].forEach(b=>select(b,Number(b.dataset.rate)===rate));
    }
    function bones(on){
        demo.bones=on;select($('bones'),on);$('bones').textContent=on?'隐藏骨架':'显示骨架';drawGallery(0);
    }
    titles.forEach((label,i)=>{const b=button(clips,'pill',label,()=>chooseClip(i));b.textContent=label;});
    const directions=['下','右下','右','右上','上','左上','左','左下'];
    for(const d of [5,4,3,6,-1,2,7,0,1]){
        if(d<0){append(dirs,'span','pivot','●');continue;}
        const b=button(dirs,'circle','朝'+directions[d],()=>direction(d));b.dataset.d=d;
        b.innerHTML=icon('arrow',90-d*45);
    }
    for(const rate of [.25,.5,1,2]){
        const b=button(rates,'pill',rate+' 倍速',()=>pace(rate));b.textContent=rate+'×';b.dataset.rate=rate;
    }
    $('run').onclick=()=>playPause(!demo.playing);
    $('prev').onclick=()=>setFrame(demo.frame-1);$('next').onclick=()=>setFrame(demo.frame+1);
    $('bones').onclick=()=>bones(!demo.bones);
    scrub.oninput=()=>setFrame(+scrub.value);
    function download(canvas,label){
        canvas.toBlob(blob=>{
            if(!blob)return;
            const a=document.createElement('a');a.download=label+'.png';a.href=URL.createObjectURL(blob);a.click();
            setTimeout(()=>URL.revokeObjectURL(a.href),8000);
        },'image/png');
    }
    $('save').onclick=()=>{
        const target=document.createElement('canvas');
        render(target,cfg.cat,demo.clip,demo.dir*8,demo.frame,800,+demo.bones);
        download(target,names[cfg.cat]+'-'+titles[demo.clip]+'-'+(demo.frame+1));
    };
    async function saveSheet(i,b){
        b.disabled=true;const cat=cfg.cat,dir=demo.dir;
        try{
            const target=document.createElement('canvas'),one=document.createElement('canvas');
            const columns=8,side=192;target.width=columns*side;target.height=Math.ceil(count(i)/columns)*side;
            const ctx=target.getContext('2d');
            for(let j=0;j<count(i);j++){
                render(one,cat,i,dir*8,j,side);
                ctx.drawImage(one,(j%columns)*side,Math.floor(j/columns)*side);
                if(j%4===3)await new Promise(r=>requestAnimationFrame(r));
            }
            download(target,names[cat]+'-'+titles[i]+'-'+directions[dir]+'-'+count(i)+'帧');
        }finally{b.disabled=false;}
    }
    const waiting=new Set();
    function drawRows(){
        queued=0;if(!gallery)return;
        const end=performance.now()+6;
        for(const el of waiting){
            waiting.delete(el);
            if(el.isConnected)render(el,cfg.cat,+el.dataset.clip,demo.dir*8,+el.dataset.frame,105);
            if(performance.now()>end)break;
        }
        if(waiting.size)queued=requestAnimationFrame(drawRows);
    }
    const observer=new IntersectionObserver(entries=>{
        for(const {target,isIntersecting} of entries){
            if(isIntersecting)waiting.add(target);else waiting.delete(target);
        }
        if(gallery&&waiting.size&&!queued)queued=requestAnimationFrame(drawRows);
    },{rootMargin:'100px 100px'});
    function previewRows(refresh=false){
        if(!gallery)return;
        const key=cfg.cat+'-'+demo.dir;
        if(stripKey===key&&!refresh)return;
        stripKey=key;observer.disconnect();waiting.clear();strips.replaceChildren();live=null;lastPreview='';
        titles.forEach((name,c)=>{
            const row=append(strips,'section','strip');const h=append(row,'h2','',name);
            append(h,'span','',count(c)+' 帧 · '+Number(duration(c).toFixed(2))+' 秒');
            const exportBtn=button(h,'small-btn','保存整套'+name+'序列帧',()=>saveSheet(c,exportBtn));
            exportBtn.innerHTML=icon('save');
            const cells=append(row,'div','strip-frames');
            for(let j=0;j<count(c);j++){
                const b=button(cells,'',name+' 第 '+(j+1)+' 帧',()=>{chooseClip(c,j,false);window.scrollTo({top:0,behavior:cfg.calm?'instant':'smooth'});});
                const cell=append(b,'canvas');cell.width=cell.height=105;cell.dataset.clip=c;cell.dataset.frame=j;
                observer.observe(cell);
            }
        });
    }
    function drawGallery(dt){
        if(!gallery)return;
        if(demo.playing){
            demo.elapsed=(demo.elapsed+dt*demo.rate)%duration(demo.clip);
            demo.frame=Math.floor(demo.elapsed/duration(demo.clip)*count(demo.clip));
        }
        const {clip,dir,frame,bones}=demo;
        const key=[cfg.cat,clip,dir,frame,bones].join(':');if(key===lastPreview)return;
        lastPreview=key;
        render(scene,cfg.cat,clip,dir*8,frame,clamp(Math.round(scene.clientWidth*devicePixelRatio),280,570),+bones,true);
        scrub.value=frame;$('count').textContent=(frame+1)+' / '+count(clip)+' 帧';
        if(live)live.classList.remove('live');
        live=strips.children[clip]?.lastElementChild?.children[frame];
        if(live)live.classList.add('live');
    }
    function view(){
        const h=location.hash||'#play';
        const square=['#x','#x-sheet','#x-mechanism'].includes(h);
        document.body.classList.toggle('square',square);
        $('sq-tabs').hidden=!square;
        const tab=h.includes('sheet')?'sheet':h.includes('mechanism')?'mechanism':'play';
        for(const b of $('sq-tabs').children)select(b,b.dataset.tab===tab);
        select($('square-btn'),square);
        gallery=['#sheet','#mechanism','#x-sheet','#x-mechanism'].includes(h);
        document.body.classList.toggle('playing',!gallery);$('gallery').hidden=!gallery;$('play').hidden=gallery;
        $('to-play').toggleAttribute('aria-current',!gallery);$('to-sheet').toggleAttribute('aria-current',gallery);
        (gallery?$('to-sheet'):$('to-play')).setAttribute('aria-current','page');
        options(false);closeMenu();window.scrollTo(0,0);
        if(gallery){
            if(h.includes('mechanism'))bones(true);
            previewRows();lastPreview='';drawGallery(0);
        }else{resize();call(5);}
        last=0;
    }
    $('sq-tabs').addEventListener('click',e=>{
        const b=e.target.closest('button');if(!b)return;
        location.hash=b.dataset.tab==='play'?'#x':b.dataset.tab==='sheet'?'#x-sheet':'#x-mechanism';
    });
    $('square-btn').onclick=()=>{location.hash=document.body.classList.contains('square')?'#play':'#x';options(false);};
    window.addEventListener('keydown',e=>{
        if((e.metaKey||e.ctrlKey)&&e.key.toLowerCase()==='z'&&!e.target.closest('input,textarea')){e.preventDefault();performUndo();return;}
        if(e.key==='Escape'){
            if(sub){closeSub();return;}
            if(menuOpen()){closeMenu();return;}
            options(false);$('context').hidden=true;return;
        }
        if(menuNav(e))return;
        if(e.metaKey||e.ctrlKey||e.altKey||reader.open||e.target.closest('input,select'))return;
        if(e.repeat&&!['ArrowLeft','ArrowRight'].includes(e.key))return;
        const k=e.key.toLowerCase();
        if(k.startsWith('audiovolume')){
            e.preventDefault();audioUnlock();
            if(k.endsWith('up')){call(2,14);sound(1);}
            else if(k.endsWith('down')){call(2,14);sound(1,.45,.9);}
            else $('mute').click();
            return;
        }
        if(k==='m')$('mute').click();
        if(gallery){
            if(k===' '&&!e.target.closest('button')){e.preventDefault();playPause(!demo.playing);}
            if(k==='arrowleft'||k==='arrowright'){e.preventDefault();setFrame(demo.frame+(k==='arrowright'?1:-1));}
            if(k==='b')bones(!demo.bones);
        }else{
            if(k==='l')call(2,4);
            if(k==='v')call(2,14);
            if(k>='1'&&k<='4'&&k.length===1)switchCat(+k-1);
        }
    });
    window.addEventListener('resize',()=>{resize();lastPreview='';});
    window.addEventListener('hashchange',view);
    document.addEventListener('visibilitychange',()=>{
        last=0;if(ac&&document.hidden)ac.suspend().catch(()=>{});
        else if(ac&&!cfg.mute)ac.resume().catch(()=>{});
    });
    function frame(t){
        const dt=last?Math.min(.09,(t-last)/1000):1/60;last=t;
        if(!reader.open&&!document.hidden){if(gallery)drawGallery(dt);else drawPlay(dt,t);}
        requestAnimationFrame(frame);
    }
    restoreNotes();switchCat(cfg.cat,true);sync();direction(2);pace(1);chooseClip(1);view();
    $('boot').hidden=true;requestAnimationFrame(frame);
})().catch(e=>{
    console.error(e);document.getElementById('boot').textContent='游乐场未能启动，请使用支持 WebAssembly 的浏览器打开。';
});
