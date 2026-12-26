//! One transient replacement for OCR_NORMAL. All other cursor roles stay with Windows.
use super::*;
use std::{io::{Read,Write},os::windows::process::CommandExt,process::{Command,Stdio,Child}};

fn original()->AppResult<HCURSOR>{
    let raw=unsafe{LoadCursorW(Z,IDC_ARROW)};
    if raw.is_null(){return Err(os_err("读取当前光标失败"));}
    // CopyCursor is the Win32 macro for CopyIcon. Never give a shared handle to SetSystemCursor.
    let own=unsafe{CopyIcon(raw)};
    if own.is_null(){Err(os_err("备份当前光标失败"))}else{Ok(own)}
}
fn restore(saved:HCURSOR)->bool{
    unsafe{SetSystemCursor(saved,OCR_NORMAL)!=0 || SystemParametersInfoW(SPI_SETCURSORS,0,Z,0)!=0}
}
pub(super) fn hotspot(cursor:HCURSOR)->Option<(u32,u32)>{
    let mut info=ICONINFO::default();
    unsafe{
        if GetIconInfo(cursor,&mut info)==0{return None;}
        if !info.hbmColor.is_null(){DeleteObject(info.hbmColor);}
        if !info.hbmMask.is_null(){DeleteObject(info.hbmMask);}
    }
    Some((info.xHotspot,info.yHotspot))
}
pub(super) fn make(size:u32)->AppResult<HCURSOR>{
    let mut pixmap=Pixmap::new(size,size).ok_or("毛线球尺寸无效")?;
    art::yarn_cursor(&mut pixmap);
    let mut surface=Surface::new(size)?;
    surface.copy(pixmap.data());
    unsafe{
        // CreateIconIndirect requires *unselected* color and mask bitmaps.
        SelectObject(surface.dc,surface.old);
        let stride=size.div_ceil(16)*2;
        let mut bits=vec![0xffu8;(stride*size) as usize];
        for (i,p) in pixmap.data().chunks_exact(4).enumerate(){
            if p[3]>0{let i=i as u32;bits[(i/size*stride+(i%size)/8)as usize]&=!(0x80>>((i%size)%8));}
        }
        let mask=CreateBitmap(size as i32,size as i32,1,1,bits.as_ptr().cast());
        if mask.is_null(){return Err(os_err("创建光标遮罩失败"));}
        let icon=CreateIconIndirect(&ICONINFO{fIcon:0,xHotspot:size/2,yHotspot:size/2,hbmMask:mask,hbmColor:surface.bmp});
        DeleteObject(mask);
        if icon.is_null(){Err(os_err("创建毛线球光标失败"))}else{Ok(icon)}
    }
}

/// A blocked pipe costs no timer wakeups. EOF after arming means the UI died before restoring.
/// The helper takes its own copy of the user's cursor *before* the first change.
pub(super) fn watch(){
    let mut input=std::io::stdin().lock();
    let mut msg=[0u8;1];
    if input.read_exact(&mut msg).is_err()||msg!=[b'B']{return;}
    let Ok(backup)=original() else{return;};
    let mut output=std::io::stdout().lock();
    if output.write_all(b"+").and_then(|_|output.flush()).is_ok()
        && input.read_exact(&mut msg).is_ok() && msg==[b'A']
        && (input.read_exact(&mut msg).is_err()||msg!=[b'C']){
        restore(backup);
    }else{
        unsafe{DestroyCursor(backup);}
    }
}
fn guard()->std::io::Result<Child>{
    let mut child=Command::new(std::env::current_exe()?).arg("--cursor-guard")
        .creation_flags(0x08000000).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let mut token=[0u8;1];
    child.stdin.as_mut().unwrap().write_all(b"B")?;
    child.stdout.take().unwrap().read_exact(&mut token)?;
    if token!=[b'+']{return Err(std::io::Error::other("备份光标失败"));}
    child.stdin.as_mut().unwrap().write_all(b"A")?;
    Ok(child)
}
struct Active{backup:HCURSOR,watcher:Child}
impl Active{
    fn install()->AppResult<Self>{
        let size=unsafe{GetSystemMetrics(SM_CXCURSOR)}.clamp(32,256)as u32;
        let icon=make(size)?;
        let mut watcher=match guard(){
            Ok(w)=>w,Err(e)=>{unsafe{DestroyCursor(icon);}return Err(format!("无法启用光标恢复保护 · {e}"));}
        };
        let backup=match original(){
            Ok(b)=>b,Err(e)=>{
                unsafe{DestroyCursor(icon);}let _=watcher.stdin.take().unwrap().write_all(b"C");let _=watcher.wait();return Err(e);
            }
        };
        let active=Self{backup,watcher};
        if unsafe{SetSystemCursor(icon,OCR_NORMAL)}==0{return Err(os_err("Windows 无法更换普通箭头"));}
        Ok(active)
    }
}
impl Drop for Active{
    fn drop(&mut self){
        let success=restore(self.backup);
        if let Some(mut pipe)=self.watcher.stdin.take(){
            if success{let _=pipe.write_all(b"C");}
        }
        let _=self.watcher.wait();
    }
}
#[derive(Default)]
pub(super) struct Pointer(Option<Active>);
impl Pointer{
    pub(super) fn set(&mut self,enabled:bool)->AppResult<()>{
        if !enabled{self.0=None;}
        else if self.0.is_none(){self.0=Some(Active::install()?);}
        Ok(())
    }
    pub(super) fn check(&mut self)->AppResult<()>{
        if let Some(active)=&mut self.0{
            if active.watcher.try_wait().ok().flatten().is_some(){
                self.0=None;
                return Err("光标恢复保护已停止，已还原原来的鼠标指针。".to_string());
            }
        }
        Ok(())
    }
}
