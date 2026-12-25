#![cfg_attr(not(debug_assertions), windows_subsystem="windows")]
mod render;mod native;
use std::{cell::RefCell,fs,ptr::{null,null_mut},sync::{mpsc::{self,Receiver,Sender},atomic::{AtomicIsize,Ordering}},thread,time::{Instant,Duration}};
use windows_sys::Win32::{Foundation::*,Graphics::Gdi::*,System::{LibraryLoader::*,Threading::*},UI::{WindowsAndMessaging::*,Input::KeyboardAndMouse::*,Accessibility::{SetWinEventHook,UnhookWinEvent,HWINEVENTHOOK}}};
use promptbox_rust::{self as bank,Prompt,R,CoverMode};
use render::{Hit,wide,W,CAP_W,CAP_H,MAX_ROWS};
const CAPS:&str="HDC.RustPromptCapsule.V3";const PANEL:&str="HDC.RustPromptFlyout.V3";const TICK:usize=1;const HIDE:usize=2;const STATUS:usize=3;const RECOVER:usize=4;const MSG_FOREGROUND:u32=WM_APP+5;const STATUS_MS:u32=2400;const SHOW:u32=WM_APP+4;const WM_MOUSELEAVE:u32=0x02A3;
const MSG_SYNC:u32=WM_APP+3;
static CAP_FOR_EVENT:AtomicIsize=AtomicIsize::new(0);
unsafe extern "system" fn foreground_event(_:HWINEVENTHOOK,_:u32,_:HWND,_:i32,_:i32,_:u32,_:u32){
 let cap=CAP_FOR_EVENT.load(Ordering::Relaxed);if cap!=0{PostMessageW(cap as HWND,MSG_FOREGROUND,0,0);}
}
struct App{cap:HWND,panel:HWND,items:Vec<Prompt>,stage:usize,scroll:usize,panel_open:bool,cap_hover:bool,hover:Hit,modal:bool,busy:bool,status:String,status_start:Option<Instant>,drag:Option<(i32,i32)>,dragged:bool,hide_start:Option<Instant>,bar:RECT,x:i32,remember_x:i32,y:i32,rx:Receiver<R<String>>,tx:Sender<R<String>>,last_hit:Option<bool>,cover_mode:CoverMode,recovery_until:Option<Instant>,root:std::path::PathBuf}thread_local! {static APP:RefCell<Option<App>>=const{RefCell::new(None)};}
impl App{
 unsafe fn render_cap(&self){if let Ok(s)=render::capsule(self.cap_hover){let _=s.update(self.cap,self.x,self.y);}}
 unsafe fn panel_position(&self,h:i32)->(i32,i32){
  let(_,work)=native::screen_at(POINT{x:self.x,y:self.y});
  bank::flyout_position((self.x,self.y,self.x+CAP_W,self.y+CAP_H),(work.left,work.top,work.right,work.bottom),W,h)
 }
 unsafe fn redraw(&mut self){if !self.panel_open{return}if let Ok(s)=render::panel(&self.items,self.stage,self.scroll,self.hover,self.busy,&self.status){let (x,y)=self.panel_position(s.h);let _=s.update(self.panel,x,y);}} unsafe fn place(&mut self){
  self.bar=native::taskbar();if self.bar.right-self.bar.left<CAP_W||self.bar.bottom-self.bar.top<12{return;}
  self.x=self.remember_x.clamp(self.bar.left+5,(self.bar.right-CAP_W-5).max(self.bar.left+5));self.y=self.bar.top+(self.bar.bottom-self.bar.top-CAP_H).max(0)/2;
  self.render_cap();self.ensure_cap();
 }
 unsafe fn stop_recovery(&mut self){KillTimer(self.cap,RECOVER);self.recovery_until=None;}
 unsafe fn ensure_cap(&mut self){
  let(screen,_)=native::screen_at(POINT{x:self.x,y:self.y});
  let mode=native::foreground_mode(screen,self.cap,self.panel);
  if mode!=self.cover_mode{self.cover_mode=mode;native::log("cover",&format!("{mode:?}"));}
  let bar_hidden=self.bar.bottom.min(screen.bottom)-self.bar.top.max(screen.top)<15;
  if bar_hidden||mode==CoverMode::Fullscreen{
   self.hide();ShowWindow(self.cap,SW_HIDE);self.last_hit=None;self.stop_recovery();return;
  }
  // A foreground topmost overlay (e.g. WeChat screenshot) naturally covers the capsule.
  // Never hide it or lift it above the capture layer; leave its native state intact.
  if mode==CoverMode::TopmostOverlay{
   self.hide();self.last_hit=None;self.stop_recovery();return;
  }
  if IsWindowVisible(self.cap)==0||!native::hit_own(self.cap){native::show_top(self.cap);}
  let hit=native::hit_own(self.cap);
  if hit{self.stop_recovery();}else if self.recovery_until.is_none(){
   self.recovery_until=Some(Instant::now()+Duration::from_millis(500));SetTimer(self.cap,RECOVER,45,None);
  }
  if self.last_hit!=Some(hit){self.last_hit=Some(hit);native::log("capsule",&format!("hit={hit}; visible={}",IsWindowVisible(self.cap)!=0));}
 } unsafe fn open(&mut self){if self.modal||self.panel_open||self.dragged||IsWindowVisible(self.cap)==0{return}
  self.panel_open=true;self.hover=Hit::None;self.hide_start=None;KillTimer(self.cap,HIDE);
  self.redraw();native::show_top(self.panel);self.ensure_cap();
 }
 unsafe fn hide(&mut self){if self.panel_open{ShowWindow(self.panel,SW_HIDE);self.panel_open=false;self.hover=Hit::None;KillTimer(self.cap,HIDE);self.hide_start=None;

  }}
 unsafe fn schedule_hide(&mut self){if self.panel_open&&!self.modal{self.hide_start=Some(Instant::now());SetTimer(self.cap,HIDE,350,None);}}
 unsafe fn cancel_hide(&mut self){KillTimer(self.cap,HIDE);self.hide_start=None;}
 unsafe fn hover_cap(&mut self){native::track(self.cap);self.cancel_hide();if !self.cap_hover{self.cap_hover=true;self.render_cap();}if !self.modal{self.open();}}
 fn panel_hit(&self,x:i32,y:i32)->Hit{render::hit(x,y,&render::displayed(&self.items,self.stage,self.scroll))}
 unsafe fn move_panel(&mut self,x:i32,y:i32){
  native::track(self.panel);self.cancel_hide();let h=self.panel_hit(x,y);
  if let Hit::Tab(stage)=h{if self.stage!=stage{self.stage=stage;self.scroll=0;self.hover=h;self.redraw();return}}
  if h!=self.hover{self.hover=h;self.redraw();}
 } unsafe fn click_panel(&mut self,x:i32,y:i32){
  match self.panel_hit(x,y){
   Hit::Tab(_)=>{}
   Hit::Card(i)=>{if native::clipboard(self.panel,&self.items[i].body).is_ok(){self.hide();}else{self.status="复制失败，请重试".into();self.redraw();}}
   Hit::Sync=>{self.run_sync();}
   Hit::None=>{}
  }
 }
 unsafe fn run_sync(&mut self){
  if self.busy{return}KillTimer(self.cap,STATUS);self.status_start=None;self.busy=true;self.status="同步中".into();self.redraw();
  let tx=self.tx.clone();let cap=self.cap as usize;let root=self.root.clone();
  thread::spawn(move||{let _=tx.send(bank::get_remote(&root));unsafe{PostMessageW(cap as HWND,MSG_SYNC,0,0);}});
 }
 unsafe fn synced(&mut self){
  if let Ok(result)=self.rx.try_recv(){
   self.busy=false;
   match result.and_then(|text|bank::accept_remote(&self.root,&text)){
    Ok(items)=>{self.items=items;self.scroll=0;self.status="同步完成".into();self.status_start=Some(Instant::now());SetTimer(self.cap,STATUS,STATUS_MS,None);native::log("sync","GET verified; status shown");}
    Err(e)=>{self.status="同步失败，保留旧词库".into();native::log("sync error",&e);}
   }
   self.redraw();
  }
 } unsafe fn right_cap(&mut self){
  self.modal=true;self.hide();let menu=CreatePopupMenu();AppendMenuW(menu,MF_STRING,1,wide("退出提示词工具").as_ptr());let q=native::cursor();SetForegroundWindow(self.cap);let c=TrackPopupMenu(menu,TPM_RETURNCMD|TPM_RIGHTBUTTON|TPM_NONOTIFY,q.x,q.y,0,self.cap,null());DestroyMenu(menu);self.modal=false;if c==1{PostQuitMessage(0);}
 }
 unsafe fn wheel(&mut self,w:WPARAM){let delta=((w>>16) as u16 as i16) as i32;let max=self.items.iter().filter(|x|x.stage==self.stage).count().saturating_sub(MAX_ROWS);if delta<0{self.scroll=(self.scroll+1).min(max)}else{self.scroll=self.scroll.saturating_sub(1)}self.hover=Hit::None;self.redraw();}
}
unsafe extern "system" fn wnd(h:HWND,m:u32,w:WPARAM,l:LPARAM)->LRESULT{
 let handled=APP.with(|cell|{
  let Ok(mut cell)=cell.try_borrow_mut()else{return None;};let Some(a)=cell.as_mut()else{return None;};let cap=h==a.cap;
  match m{
   WM_MOUSEACTIVATE=>return Some(MA_NOACTIVATE as isize),
   WM_NCHITTEST=>return Some(HTCLIENT as isize),
   WM_ERASEBKGND=>return Some(1),
   WM_PAINT=>{let mut ps:PAINTSTRUCT=std::mem::zeroed();BeginPaint(h,&mut ps);EndPaint(h,&ps);return Some(0)}
   WM_MOUSEMOVE=>{
      let (x,y)=native::coords(l);
      if cap{
       if let Some((start_x,app_x))=a.drag{
        let q=native::cursor();let dx=q.x-start_x;if dx.abs()>5 {a.dragged=true;a.hide();}
        if a.dragged{a.x=(app_x+dx).clamp(a.bar.left+5,(a.bar.right-CAP_W-5).max(a.bar.left+5));a.render_cap();}
       }else{a.hover_cap();}
      }else{a.move_panel(x,y);}
      return Some(0)
   }
   WM_MOUSELEAVE=>{if cap{a.cap_hover=false;a.render_cap();}else{a.hover=Hit::None;a.redraw();}a.schedule_hide();return Some(0)}
   WM_LBUTTONDOWN=>{if cap{let p=native::cursor();a.drag=Some((p.x,a.x));a.dragged=false;SetCapture(h);}return Some(0)}
   WM_LBUTTONUP=>{
    let(x,y)=native::coords(l);
    if cap{let moved=a.dragged;a.drag=None;a.dragged=false;ReleaseCapture();if moved{a.remember_x=a.x;let _=bank::atomic(&a.root.join("capsule-x.txt"),&a.x.to_string());a.ensure_cap();}else{a.open();}}
    else{a.click_panel(x,y)}
    return Some(0)
   }
   WM_RBUTTONUP=>{if cap{a.right_cap()}return Some(0)}
   WM_MOUSEWHEEL=>{if !cap{a.wheel(w);}return Some(0)}
   WM_TIMER=>{if cap{match w{
     TICK=>{let bar=native::taskbar();if bar.left!=a.bar.left||bar.right!=a.bar.right||bar.top!=a.bar.top||bar.bottom!=a.bar.bottom{a.place();}else{a.ensure_cap();}},
     HIDE=>{let q=native::cursor();let inside_cap=native::contains(native::rect(a.cap),q);let inside_panel=a.panel_open&&native::contains(native::rect(a.panel),q);let elapsed=a.hide_start.map(|x|x.elapsed().as_millis() as u64).unwrap_or(350);if bank::should_hide(elapsed,inside_cap,inside_panel,a.modal){a.hide();a.ensure_cap();}else if inside_cap||inside_panel||a.modal{a.cancel_hide();}},
     RECOVER=>{if a.recovery_until.is_some_and(|until|Instant::now()<until){a.ensure_cap();}else{a.stop_recovery();}},
     STATUS=>{if let Some(start)=a.status_start{if start.elapsed().as_millis()>=STATUS_MS as u128{KillTimer(a.cap,STATUS);a.status_start=None;if a.status=="同步完成"{a.status.clear();a.redraw();native::log("sync",&format!("status cleared after {}ms",start.elapsed().as_millis()));}}}else{KillTimer(a.cap,STATUS);}},
     _=>{}
    }}return Some(0)}
   SHOW=>{a.open();return Some(0)}
   MSG_FOREGROUND=>{a.ensure_cap();return Some(0)}
   MSG_SYNC=>{a.synced();return Some(0)}
   WM_CLOSE=>{if cap{PostQuitMessage(0);}else{a.hide();}return Some(0)}
   WM_DESTROY=>{if cap{PostQuitMessage(0);}return Some(0)}
   _=>{}
  }
  None
 });if let Some(v)=handled{v}else{DefWindowProcW(h,m,w,l)}
}
unsafe fn create_window(cls:&str,title:&str,w:i32,h:i32)->HWND{
 let instance=GetModuleHandleW(null());let class=wide(cls);
 let wc=WNDCLASSW{lpfnWndProc:Some(wnd),hInstance:instance,lpszClassName:class.as_ptr(),hCursor:LoadCursorW(null_mut(),IDC_ARROW),hIcon:LoadIconW(instance,101usize as *const u16),..std::mem::zeroed()};
 RegisterClassW(&wc);
 CreateWindowExW(WS_EX_LAYERED|WS_EX_TOPMOST|WS_EX_TOOLWINDOW|WS_EX_NOACTIVATE,class.as_ptr(),wide(title).as_ptr(),WS_POPUP,0,0,w,h,null_mut(),null_mut(),instance,null())
}
#[cfg(feature="diagnostics")]
unsafe fn selftest()->R<String>{
 let root=bank::root();let items=bank::load(&root)?;let remote=bank::get_remote(&root)?;
 if bank::parse(&remote)?!=items{return Err("缓存与 Git 不一致".into())}
 for stage in 0..3{
  let hover=render::displayed(&items,stage,0).first().copied().map(Hit::Card).unwrap_or(Hit::None);
  let mut p=render::panel(&items,stage,0,hover,false,if stage==0{"同步完成"}else{""})?;
  p.png(&root.join(format!("diagnostic-preview-{stage}.png")))?;
 }
 let mut cap=render::capsule(false)?;cap.png(&root.join("diagnostic-capsule.png"))?;
 Ok("PASS: raw Git GET; cache matches; three previews; no write request".into())
}fn main(){unsafe{
 let args:Vec<_>=std::env::args().collect();
 #[cfg(feature="diagnostics")]
 if args.iter().any(|a|a=="--self-test"){let r=selftest();native::log("selftest",&match &r{Ok(s)=>s.clone(),Err(e)=>format!("FAIL: {e}")});std::process::exit(if r.is_ok(){0}else{1});}
 let mutex=CreateMutexW(null(),1,wide(r"Local\HDC.PromptBox.RustV3").as_ptr());if mutex.is_null(){return}
 if GetLastError()==ERROR_ALREADY_EXISTS{
   if args.iter().any(|a|a=="--show"){let h=FindWindowW(wide(CAPS).as_ptr(),null());if !h.is_null(){PostMessageW(h,SHOW as u32,0,0);}}
   CloseHandle(mutex);return
 }
 let root=bank::root();
 let items=match bank::load(&root){Ok(v)=>v,Err(e)=>{native::log("runtime",&format!("ERROR {e}"));CloseHandle(mutex);return}};
 let cap=create_window(CAPS,"AI 提示词 Rust",CAP_W,CAP_H);let panel=create_window(PANEL,"AI 提示词库 Rust",W,420);
 if cap.is_null()||panel.is_null(){native::log("runtime","ERROR native windows");CloseHandle(mutex);return}
 let bar=native::taskbar();let x=fs::read_to_string(root.join("capsule-x.txt")).ok().and_then(|s|s.trim().parse().ok()).unwrap_or(bar.right-940);let (tx,rx)=mpsc::channel();
 let a=App{cap,panel,items,stage:0,scroll:0,panel_open:false,cap_hover:false,hover:Hit::None,modal:false,busy:false,status:String::new(),status_start:None,drag:None,dragged:false,hide_start:None,bar,x,remember_x:x,y:bar.top,rx,tx,last_hit:None,cover_mode:CoverMode::Normal,recovery_until:None,root};
 APP.with(|c|*c.borrow_mut()=Some(a));
 APP.with(|c|{let mut c=c.borrow_mut();let a=c.as_mut().unwrap();a.place();if args.iter().any(|x|x=="--show"){a.open();}});
 CAP_FOR_EVENT.store(cap as isize,Ordering::Relaxed);
 let hook=SetWinEventHook(EVENT_SYSTEM_FOREGROUND,EVENT_SYSTEM_FOREGROUND,null_mut(),Some(foreground_event),0,0,WINEVENT_OUTOFCONTEXT|WINEVENT_SKIPOWNPROCESS);
 SetTimer(cap,TICK,850,None);
 native::log("runtime",&format!("RUNNING RUST V7 READONLY; pid={}; no global hotkey; hover_delay=350ms; foreground_hook={}; native layered",std::process::id(),!hook.is_null()));
 let mut msg:MSG=std::mem::zeroed();while GetMessageW(&mut msg,null_mut(),0,0)>0{TranslateMessage(&msg);DispatchMessageW(&msg);}
 CAP_FOR_EVENT.store(0,Ordering::Relaxed);if !hook.is_null(){UnhookWinEvent(hook);}KillTimer(cap,TICK);KillTimer(cap,HIDE);KillTimer(cap,STATUS);KillTimer(cap,RECOVER);DestroyWindow(panel);DestroyWindow(cap);ReleaseMutex(mutex);CloseHandle(mutex);
}}
