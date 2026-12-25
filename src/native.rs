use std::{fs,io::Write,ptr::null,mem::zeroed,time::Duration,thread};
use windows_sys::Win32::{Foundation::*,Graphics::Gdi::*,UI::{WindowsAndMessaging::*,Input::KeyboardAndMouse::*},System::{DataExchange::*,Memory::*,Ole::*}};
use crate::render::wide;

pub unsafe fn rect(h:HWND)->RECT{let mut r:RECT=zeroed();GetWindowRect(h,&mut r);r}
pub unsafe fn cursor()->POINT{let mut q:POINT=zeroed();GetCursorPos(&mut q);q}
pub fn contains(r:RECT,q:POINT)->bool{q.x>=r.left&&q.x<r.right&&q.y>=r.top&&q.y<r.bottom}
pub unsafe fn taskbar()->RECT{rect(FindWindowW(wide("Shell_TrayWnd").as_ptr(),null()))}
pub unsafe fn screen_at(p:POINT)->(RECT,RECT){let m=MonitorFromPoint(p,MONITOR_DEFAULTTOPRIMARY);let mut i:MONITORINFO=zeroed();i.cbSize=std::mem::size_of::<MONITORINFO>() as u32;GetMonitorInfoW(m,&mut i);(i.rcMonitor,i.rcWork)}
pub unsafe fn foreground_mode(bounds:RECT,cap:HWND,panel:HWND)->promptbox_rust::CoverMode{
 let f=GetForegroundWindow();
 if f.is_null()||f==cap||f==panel||f==GetShellWindow()||f==GetDesktopWindow()||f==FindWindowW(wide("Shell_TrayWnd").as_ptr(),null()){return promptbox_rust::CoverMode::Normal}
 let r=rect(f);let covers=r.left<=bounds.left&&r.top<=bounds.top&&r.right>=bounds.right&&r.bottom>=bounds.bottom;
 let topmost=(GetWindowLongPtrW(f,GWL_EXSTYLE) as u32&WS_EX_TOPMOST)!=0;
 promptbox_rust::cover_policy(IsWindowVisible(f)!=0,covers,topmost)
}pub unsafe fn show_top(h:HWND){ShowWindow(h,SW_SHOWNOACTIVATE);SetWindowPos(h,HWND_TOPMOST,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE|SWP_SHOWWINDOW);}
pub unsafe fn hit_own(h:HWND)->bool{let r=rect(h);let at=WindowFromPoint(POINT{x:(r.left+r.right)/2,y:(r.top+r.bottom)/2});at==h||GetAncestor(at,GA_ROOT)==h}
pub unsafe fn track(h:HWND){let mut e=TRACKMOUSEEVENT{cbSize:std::mem::size_of::<TRACKMOUSEEVENT>() as u32,dwFlags:TME_LEAVE,hwndTrack:h,dwHoverTime:0};TrackMouseEvent(&mut e);}
pub fn coords(lp:LPARAM)->(i32,i32){((lp as u16 as i16) as i32,((lp>>16) as u16 as i16) as i32)}
pub unsafe fn clipboard(h:HWND,body:&str)->Result<(),String>{
 for _ in 0..6{if OpenClipboard(h)!=0{
  let w=wide(&body.replace("\r\n","\n").replace('\n',"\r\n"));let size=w.len()*2;
  let m=GlobalAlloc(GMEM_MOVEABLE,size);if m.is_null(){CloseClipboard();return Err("内存分配失败".into())}
  let p=GlobalLock(m) as *mut u16;if p.is_null(){GlobalFree(m);CloseClipboard();return Err("剪贴板内存失败".into())}
  std::ptr::copy_nonoverlapping(w.as_ptr(),p,w.len());GlobalUnlock(m);
  if EmptyClipboard()==0||SetClipboardData(CF_UNICODETEXT as u32,m).is_null(){GlobalFree(m);CloseClipboard();return Err("剪贴板写入失败".into())}
  CloseClipboard();return Ok(())
 }thread::sleep(Duration::from_millis(25));}Err("剪贴板占用，请重试".into())
}
pub fn log(event:&str,data:&str){
 let path=promptbox_rust::root().join("promptbox.log");
 let truncate=fs::metadata(&path).is_ok_and(|m|m.len()>64*1024);
 if let Ok(mut f)=fs::OpenOptions::new().create(true).append(!truncate).write(true).truncate(truncate).open(path){let _=writeln!(f,"[{event}] {data}");}}
