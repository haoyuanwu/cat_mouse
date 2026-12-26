const {chromium}=require('playwright-core');
const {pathToFileURL}=require('node:url');
const path=require('node:path');
const root=path.resolve(__dirname,'..');
const url=pathToFileURL(path.join(root,'dist','Mewstep.html')).href;
(async()=>{
 const browser=await chromium.launch({channel:'chrome',headless:true});
 const p=await browser.newPage({viewport:{width:1280,height:860}});
 p.on('pageerror',e=>console.log('ERROR',e.message));
 await p.goto(url+'#play');await p.waitForTimeout(400);
 const probe=async(label)=>{
   const r=await p.evaluate(()=>{
     const el=document.getElementById('pet');
     return {pet:el.style.transform.slice(0,42),key:el.dataset.key.split('.').slice(1,3).join('.')};
   });
   console.log(label,JSON.stringify(r));
 };
 const at=async(x,y)=>p.evaluate(([x,y])=>{
   const el=document.elementFromPoint(x,y);
   return el?el.tagName+'#'+el.id+'.'+el.className:'none';
 },[x,y]);
 console.log('elem(150,720)=',await at(150,720));
 console.log('elem(300,300)=',await at(300,300));
 await probe('t0');
 await p.mouse.click(300,300);
 for(const ms of [100,250,500]){await p.waitForTimeout(ms===100?100:150);await probe('click300,300+'+ms);}
 await p.waitForTimeout(900);
 await probe('rest');
 await p.mouse.click(1000,250);
 for(const ms of [100,250,500]){await p.waitForTimeout(ms===100?100:150);await probe('click1000,250+'+ms);}
 // ball contact probe: get ball rect, walk straight into it
 const ball=await p.locator('#ball').boundingBox();
 const pet0=await p.evaluate(()=>document.getElementById('pet').style.transform);
 console.log('ball-box',JSON.stringify(ball));
 await p.mouse.move(ball.x-260,ball.y+20,{steps:6});
 await p.mouse.move(ball.x+ball.width/2,ball.y+ball.height/2,{steps:22});
 await p.waitForTimeout(300);
 await probe('into-ball');
 const b1=await p.locator('#ball').boundingBox();
 console.log('ball-moved',Math.round(b1.x-ball.x),Math.round(b1.y-ball.y));
 await browser.close();
})().catch(e=>{console.error(e);process.exitCode=1;});
