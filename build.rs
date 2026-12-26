use std::{env,fs,path::{Path,PathBuf},process::Command};
fn resource_compiler()->Option<PathBuf>{
    if let Some(p)=env::var_os("RC"){return Some(p.into());}
    let mut roots:Vec<PathBuf>=Vec::new();
    if let Ok(out)=Command::new("reg.exe").args(["query",r"HKLM\SOFTWARE\Microsoft\Windows Kits\Installed Roots","/v","KitsRoot10"]).output(){
        let s=String::from_utf8_lossy(&out.stdout);
        if let Some((_,dir))=s.split_once("REG_SZ"){roots.push(PathBuf::from(dir.trim()));}
    }
    roots.push(PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10"));
    for root in roots{
        if let Ok(dirs)=fs::read_dir(root.join("bin")){
            let mut bins:Vec<_>=dirs.flatten().map(|d|d.path().join("x64").join("rc.exe")).filter(|p|p.is_file()).collect();
            bins.sort();if let Some(p)=bins.pop(){return Some(p);}
        }
    }
    None
}
fn main(){
    println!("cargo:rerun-if-changed=assets/mewstep.ico");
    println!("cargo:rerun-if-changed=assets/mewstep.rc");
    println!("cargo:rerun-if-changed=assets/tray.png");
    println!("cargo:rerun-if-changed=web/standalone.html");
    println!("cargo:rerun-if-env-changed=RC");
    let out=PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let studio=Path::new("web/standalone.html");
    let html=if studio.is_file() && env::var("CARGO_CFG_TARGET_OS").as_deref()!=Ok("unknown"){
        fs::read(studio).unwrap()
    }else{Vec::new()};
    fs::write(out.join("Mewstep.html"),html).unwrap();
    if env::var("CARGO_CFG_TARGET_OS").as_deref()==Ok("windows") && Path::new("assets/mewstep.ico").is_file(){
        if let Some(rc)=resource_compiler(){
            let res=out.join("Mewstep.res");
            let status=Command::new(rc).args(["/nologo","/fo"]).arg(&res).arg("assets/mewstep.rc").status().unwrap();
            assert!(status.success(),"Resource compilation failed");
            println!("cargo:rustc-link-arg-bin=mewstep={}",res.display());
        }
    }
}
