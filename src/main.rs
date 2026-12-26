#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem="windows")]
#[cfg(any(windows,target_os="macos"))]
mod platform;
#[cfg(any(windows,target_os="macos"))]
fn main(){
    if let Err(e)=platform::run(){
        if let Some(p)=platform::diagnostic_file(){let _=std::fs::write(p,format!("ERROR {e}"));}
        else{platform::error(&e);}
        std::process::exit(1);
    }
}
#[cfg(not(any(windows,target_os="macos")))]
fn main(){eprintln!("Mewstep desktop supports Windows and macOS. Use the offline playground in a browser.");}
