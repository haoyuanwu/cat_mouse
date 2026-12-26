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
 const key=async l=>console.log(l,await p.evaluate(()=>document.getElementById('pet').dataset.key.split('.').slice(1,3).join('.')));
 await p.mouse.move(640,400);
 await p.mouse.down();
 await p.waitForTimeout(280);
 await key('held-280ms');          // hold has precedence over striking
 await p.waitForTimeout(400);
 await key('held-680ms');          // no repeat while stationary
 await p.mouse.up();
 await p.waitForTimeout(120);
 await key('after-release');       // release does not add another strike
 // quick tap = strike
 await p.mouse.click(700,420);
 await p.waitForTimeout(80);
 await key('tap-80ms');            // expect 8/9/10.x strike
 // drag: press + move = carry following
 await p.mouse.move(400,300);await p.mouse.down();
 await p.mouse.move(700,500,{steps:12});
 await p.waitForTimeout(150);
 await key('dragging');
 await p.mouse.up();
 // A wheel gesture rotates in place.
 await p.waitForTimeout(600);
 const b0=await p.evaluate(()=>document.getElementById('pet').style.transform);
 await p.mouse.wheel(0,240);await p.waitForTimeout(200);
 await key('wheel-down');
 const b1=await p.evaluate(()=>document.getElementById('pet').style.transform);
 console.log('position-before-and-during-wheel',b0.slice(0,34),'->',b1.slice(0,34));
 await browser.close();
})().catch(e=>{console.error(e);process.exitCode=1;});
