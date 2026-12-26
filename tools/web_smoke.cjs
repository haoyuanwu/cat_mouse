// Run with NODE_PATH pointing to a Playwright installation and Chrome on PATH.
const {chromium}=require('playwright-core');
const {pathToFileURL}=require('node:url');
const path=require('node:path');
const fs=require('node:fs');
const assert=require('node:assert/strict');
const root=path.resolve(__dirname,'..');
const proofs=path.join(root,'target','proofs');
const url=pathToFileURL(path.join(root,'dist','Mewstep.html')).href;
fs.mkdirSync(proofs,{recursive:true});
(async()=>{
 const browser=await chromium.launch({channel:'chrome',headless:true});
 const errors=[],requests=[];
 try{
    const p=await browser.newPage({viewport:{width:1440,height:900},acceptDownloads:true});
    p.on('pageerror',e=>{errors.push(e.stack);console.log('ERROR',e.message);});
    p.on('request',e=>{if(/^https?:/.test(e.url()))requests.push(e.url());});
    p.on('console',m=>{if(m.type()==='error')console.log('console error',m.text().slice(0,300));});
    p.setDefaultTimeout(6000);
    const shot=async name=>p.screenshot({path:path.join(proofs,name+'.png'),animations:'disabled'});
    const key=()=>p.locator('#pet').getAttribute('data-key');
    const action=async c=>p.waitForFunction(i=>document.querySelector('#pet').dataset.key?.split('.')[1]===String(i),c,{timeout:2200});
    await p.goto(url+'#play');await p.locator('#pet[data-key]').waitFor();await p.waitForTimeout(320);
    await shot('play');console.log('init',await key(),await p.title());
    assert.equal(await p.locator('#cats button').count(),4);
    assert.equal(await p.locator('#dock button').count(),12);
    assert.deepEqual(await p.locator('#dock span').allTextContents(),['移动','左键','右键','中键','拖毛线球','加载','滚动','音量','轻摇','猛摇','拖图标','休息']);
    await p.mouse.move(600,270);await p.mouse.move(900,450,{steps:16});await shot('follow');
    for(const [btn,c] of [['left',8],['right',9],['middle',10]]){
        await p.mouse.click(690,380,{button:btn});await action(c);console.log('mouse',btn,await key());
    }
    await p.mouse.wheel(0,120);await action(15);
    await p.keyboard.press('l');await action(4);
    await p.keyboard.press('v');await action(14);
    for(let id=0;id<4;id++){
        await p.locator('#cats button').nth(id).click();
        await p.waitForFunction(i=>document.getElementById('pet').dataset.key.startsWith(i+'.'),id);
        assert.equal((await key()).split('.')[0],String(id));
    }
    await p.locator('#settings').click();
    await p.locator('#size').fill('115');await p.locator('#volume').fill('35');
    await p.locator('#speed').selectOption('1.65');
    await shot('options');await p.locator('#dismiss').click();
    await p.locator('#dock button').last().click();await action(5);await action(6);await shot('rest');
    const ball=await p.locator('#ball').boundingBox();
    await p.mouse.move(ball.x+ball.width*.45,ball.y+ball.height*.48);await p.mouse.down();
    await p.mouse.move(400,420,{steps:9});await p.waitForTimeout(100);await shot('yarn');
    const moved=await p.locator('#ball').boundingBox();assert.ok(moved.x<500,'drag yarn');await p.mouse.up();
    const note=await p.locator('.note').boundingBox();
    await p.mouse.move(note.x+note.width/2,note.y+note.height/2);
    await p.mouse.down();await p.mouse.move(820,400,{steps:14});await action(16);await p.waitForTimeout(140);
    await shot('drag-file');await p.mouse.up();
    await p.waitForFunction(()=>document.querySelector('#pet').dataset.key.split('.')[1]!=='16');
    await p.locator('.note').click();assert.ok(await p.locator('#reader').isVisible());await p.locator('#close-note').click();
    await p.locator('#to-sheet').click();await p.waitForTimeout(540);
    assert.equal(await p.locator('#clips button').count(),17);
    assert.equal(await p.locator('#dirs button').count(),8);
    assert.equal(await p.locator('.strip').count(),17);
    await shot('sheet');
    await p.locator('#clips button').nth(10).click();
    await p.locator('#dirs button').nth(6).click();
    await p.locator('#rates button').first().click();await p.locator('#bones').click();
    await p.locator('#scrub').fill('6');await p.locator('#next').click();
    assert.equal(await p.locator('#scrub').inputValue(),'7');
    await shot('rig');
    let d=p.waitForEvent('download');await p.locator('#save').click();let file=await d;await file.saveAs(path.join(proofs,'frame.png'));
    d=p.waitForEvent('download');await p.locator('.strip .small-btn').nth(1).click();file=await d;await file.saveAs(path.join(proofs,'strip.png'));
    await p.locator('#to-play').click();await p.setViewportSize({width:390,height:844});await p.waitForTimeout(450);await shot('mobile');
    await p.locator('#to-sheet').click();await p.waitForTimeout(400);await shot('mobile-sheet');
    assert.equal(await p.evaluate(()=>document.documentElement.scrollWidth),390);
    console.log('requests',requests,'errors',errors);assert.equal(requests.length+errors.length,0);
    console.log('All browser checks passed');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
