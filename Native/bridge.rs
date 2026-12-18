#![windows_subsystem="windows"]
use std::{env,fs,path::PathBuf,process::Command,ptr::null};
#[used]
static HOLDER_CAPABILITY:[u8;horizon_mod_package::holder::CAPABILITY.len()]=horizon_mod_package::holder::CAPABILITY;
#[used]
static GAME_IDENTITY:[u8;horizon_mod_package::game_identity::MARK.len()]=horizon_mod_package::game_identity::MARK;

#[link(name="user32")]
unsafe extern "system" {
    fn DialogBoxParamW(module:isize,resource:*const u16,owner:isize,proc:extern "system" fn(isize,u32,usize,isize)->isize,param:isize)->isize;
    fn MessageBoxW(w:isize,body:*const u16,title:*const u16,flags:u32)->i32;
    fn EndDialog(w:isize,code:isize)->i32;
    fn GetDlgItemTextW(w:isize,id:i32,buf:*mut u16,n:i32)->u32;
    fn SetDlgItemTextW(w:isize,id:i32,text:*const u16)->i32;
    fn LoadIconW(module:isize,id:*const u16)->isize;
    fn SendMessageW(w:isize,msg:u32,p:usize,l:isize)->isize;
    fn GetWindowTextW(w:isize,p:*mut u16,len:i32)->i32;
    fn SetWindowTextW(w:isize,title:*const u16)->i32;
    fn EnumThreadWindows(tid:u32,proc:extern "system" fn(isize,isize)->i32,l:isize)->i32;
}
#[link(name="kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name:*const u16)->isize;
    fn GetCurrentThreadId()->u32;
}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain([0]).collect()}
fn note(w:isize,s:&str){unsafe{MessageBoxW(w,wide(s).as_ptr(),wide("Horizon Bridge").as_ptr(),64);}}
fn local()->PathBuf{PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default())}
fn base()->PathBuf{local().join("HorizonLegacy263")}
fn game()->PathBuf{base().join("instance")}
fn name_file()->PathBuf{game().join("bridge-name.txt")}
fn icon(w:isize){
    unsafe{
        let i=LoadIconW(GetModuleHandleW(null()),1usize as *const u16);
        if i!=0 {SendMessageW(w,128,0,i);SendMessageW(w,128,1,i);}
    }
}
extern "system" fn title(w:isize,_:isize)->i32{
    let mut buf=[0u16;128];
    let n=unsafe{GetWindowTextW(w,buf.as_mut_ptr(),128)};
    if n>0 && String::from_utf16_lossy(&buf[..n as usize])=="Horizon" {
        unsafe{SetWindowTextW(w,wide("Horizon Bridge").as_ptr());}
        icon(w);
    }
    1
}
extern "system" fn menu(w:isize,msg:u32,p:usize,_:isize)->isize{
    unsafe{
        match (msg,p&65535){
            (272,_)=>{
                icon(w);
                let name=fs::read_to_string(name_file()).unwrap_or_else(|_|"Player".into());
                SetDlgItemTextW(w,115,wide(name.trim()).as_ptr());
            }
            (273,1)=>{
                let mut buf=[0u16;18];
                let n=GetDlgItemTextW(w,115,buf.as_mut_ptr(),18);
                let name=String::from_utf16_lossy(&buf[..n as usize]);
                if !(1..=16).contains(&n)||!name.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'){
                    note(w,"Ник должен содержать от 1 до 16 букв A-Z, цифр или _");
                }else if fs::write(name_file(),name).is_err(){
                    note(w,"Не удалось сохранить ник");
                }else{EndDialog(w,1);}
            }
            (273,116)=>{
                let dir=game().join("horizon-mods");
                let _=fs::create_dir_all(&dir);
                let manager=local().join("HorizonBridge").join("Mods.jar");
                let java=PathBuf::from(env::var_os("APPDATA").unwrap_or_default()).join(".tlauncher/legacy/Minecraft/jre/x64/bin/javaw.exe");
                if !manager.is_file()||!java.is_file()||Command::new(java).arg("-jar").arg(manager).arg("--mods").spawn().is_err(){
                    let _=Command::new("explorer.exe").arg(dir).spawn();
                }
            }
            (273,117)=>note(w,"К сожалению, мы не смогли сделать онлайн.\nНаслаждайтесь одиночным миром!"),
            (16,_)|(273,2)=>{EndDialog(w,0);}
            _=>return 0,
        }
    }
    1
}
fn run()->Result<(),Box<dyn std::error::Error>>{
    let args:Vec<_>=env::args_os().skip(1).collect();
    if args.is_empty(){
        fs::create_dir_all(game())?;
        let result=unsafe{DialogBoxParamW(GetModuleHandleW(null()),101usize as *const u16,0,menu,0)};
        if result<0{return Err(std::io::Error::last_os_error().into())}
        if result!=1{return Ok(())}
        let res=base().join("resources");
        if !res.join("horizon-resources.json").is_file(){return Err("Не найдены подготовленные ресурсы Horizon 26.3".into())}
        Command::new(env::current_exe()?).current_dir(game()).arg("--developer-single-player")
            .arg("--resources").arg(res).arg("--game-dir").arg(game()).arg("--home").arg(game())
            .arg("--name").arg(fs::read_to_string(name_file())?).spawn()?;
        return Ok(())
    }
    if args[0]!="--compile-wasm-module" && !args.iter().any(|a|a=="--developer-single-player"||a=="--launch-api"||a=="--help"||a=="--gpu-diag"){
        return Err("Доступна только одиночная игра".into())
    }
    let tid=unsafe{GetCurrentThreadId()};
    std::thread::spawn(move||loop{
        std::thread::sleep(std::time::Duration::from_millis(900));
        unsafe{EnumThreadWindows(tid,title,0);}
    });
    std::hint::black_box(&HOLDER_CAPABILITY);
    std::hint::black_box(&GAME_IDENTITY);
    horizon_mod_host::main();
    Ok(())
}
fn main(){if let Err(e)=run(){note(0,&e.to_string());std::process::exit(1)}}
