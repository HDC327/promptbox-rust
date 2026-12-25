use std::{collections::HashMap,ptr::null_mut,slice};
use windows_sys::Win32::{Foundation::*,Graphics::Gdi::*,UI::WindowsAndMessaging::*};
use promptbox_rust::{Prompt,STAGES};
#[cfg(feature="diagnostics")] use std::{fs::File,path::Path};
pub const W:i32=436;pub const CAP_W:i32=116;pub const CAP_H:i32=30;pub const HEADER:i32=56;pub const ROW:i32=88;pub const FOOTER:i32=54;pub const MAX_ROWS:usize=6;
const SYNC_X:i32=W-72;const SYNC_W:i32=56;const SYNC_Y:i32=10;const SYNC_H:i32=32;const TAB_X:i32=16;const TAB_STRIDE:i32=135;const TAB_Y:i32=8;const TAB_H:i32=35;const CARD_X:i32=12;const PANEL:u32=0x252830;const BORDER:u32=0x3f4550;const TEXT:u32=0xf5f6f9;const MUTED:u32=0x9fa9b8;const CYAN:u32=0x65cce6;const HOVER:u32=0x353a44;const LINE:u32=0x333842;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]pub enum Hit{None,Tab(usize),Card(usize),Sync}
pub fn displayed(items:&[Prompt],stage:usize,scroll:usize)->Vec<usize>{items.iter().enumerate().filter(|(_,p)|p.stage==stage).map(|(i,_)|i).skip(scroll).take(MAX_ROWS).collect()}
pub fn panel_height(n:usize)->i32{HEADER+(n.max(1) as i32)*ROW+FOOTER}
pub fn hit(x:i32,y:i32,display:&[usize])->Hit{
 let h=panel_height(display.len());let footer=h-FOOTER;
 if x>=SYNC_X&&x<SYNC_X+SYNC_W&&y>=SYNC_Y&&y<SYNC_Y+SYNC_H{return Hit::Sync}
 if y>=footer+TAB_Y&&y<footer+TAB_Y+TAB_H&&x>=TAB_X&&x<W-TAB_X{return Hit::Tab(((x-TAB_X)/TAB_STRIDE).min(2) as usize)}
 if y>=HEADER&&y<footer&&x>=CARD_X&&x<W-CARD_X{let row=((y-HEADER)/ROW) as usize;if row<display.len(){return Hit::Card(display[row]);}}
 Hit::None
}
fn no_start(c:char)->bool{"，。！？、；：,.!?;:%％‰…）】》」』〕〉”’］｝)]}・·—～".contains(c)}
fn no_end(c:char)->bool{"（【《「『〔〈“‘［｛([{".contains(c)}
// Fit real glyph widths. Once the first line is full, obey Chinese line-break rules.
fn fit_end(chars:&[char],start:usize,suffix:&str,fits:&mut impl FnMut(&str)->bool)->usize{
 let mut lo=start;let mut hi=chars.len();
 while lo<hi{let mid=lo+(hi-lo+1)/2;let mut s=chars[start..mid].iter().collect::<String>();s.push_str(suffix);if fits(&s){lo=mid}else{hi=mid-1}}
 lo
}
fn trim_spaces(chars:&[char],mut i:usize)->usize{while i<chars.len()&&chars[i].is_whitespace(){i+=1}i}
pub fn preview_lines(body:&str,mut fits:impl FnMut(&str)->bool)->[String;2]{
 let text=body.split_whitespace().collect::<Vec<_>>().join(" ");let chars=text.chars().collect::<Vec<_>>();
 let mut lines=[String::new(),String::new()];if chars.is_empty(){return lines}
 let raw=fit_end(&chars,0,"",&mut fits);let mut end=raw;
 if end<chars.len(){
  while end>0{
   let prev=chars[..end].iter().rev().find(|c|!c.is_whitespace()).copied();
   let next=chars.get(trim_spaces(&chars,end)).copied();
   if !prev.is_some_and(no_end)&&!next.is_some_and(no_start){break}
   end-=1;
  }
  if end==0{end=raw}
 }
 lines[0]=chars[..end].iter().collect::<String>().trim_end().to_owned();
 let start=trim_spaces(&chars,end);if start>=chars.len(){return lines}
 let full=fit_end(&chars,start,"",&mut fits);
 if full==chars.len(){lines[1]=chars[start..].iter().collect();return lines}
 let mut end=fit_end(&chars,start,"…",&mut fits);
 while end>start&&(chars[end-1].is_whitespace()||no_end(chars[end-1])){end-=1}
 lines[1]=chars[start..end].iter().collect::<String>();lines[1].push('…');lines
}pub struct Surface{pub w:i32,pub h:i32,dc:HDC,bmp:HBITMAP,old:HGDIOBJ,bits:*mut u32,fonts:HashMap<(i32,bool),HFONT>}
pub fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(std::iter::once(0)).collect()}
impl Surface{
 pub unsafe fn new(w:i32,h:i32)->Result<Self,String>{
  let dc=CreateCompatibleDC(null_mut());if dc.is_null(){return Err("CreateCompatibleDC".into())}
  let mut info:BITMAPINFO=std::mem::zeroed();info.bmiHeader.biSize=std::mem::size_of::<BITMAPINFOHEADER>() as u32;info.bmiHeader.biWidth=w;info.bmiHeader.biHeight=-h;info.bmiHeader.biPlanes=1;info.bmiHeader.biBitCount=32;info.bmiHeader.biCompression=BI_RGB;
  let mut bits=null_mut();let bmp=CreateDIBSection(dc,&info,DIB_RGB_COLORS,&mut bits,null_mut(),0);
  if bmp.is_null()||bits.is_null(){DeleteDC(dc);return Err("CreateDIBSection".into())}
  let old=SelectObject(dc,bmp as HGDIOBJ);let mut s=Self{w,h,dc,bmp,old,bits:bits as *mut u32,fonts:HashMap::new()};s.pixels().fill(0);Ok(s)
 }
 fn pixels(&mut self)->&mut[u32]{unsafe{slice::from_raw_parts_mut(self.bits,(self.w*self.h) as usize)}}
 fn over(dst:u32,rgb:u32,a:u8)->u32{
  let a=a as u32;let inv=255-a;let da=(dst>>24)&255;let al=a+(da*inv+127)/255;
  let component=|shift:u32|{(((rgb>>shift)&255)*a+((dst>>shift)&255)*inv+127)/255};
  (al<<24)|(component(16)<<16)|(component(8)<<8)|component(0)
 }
 pub fn round(&mut self,x:i32,y:i32,w:i32,h:i32,rad:f32,c:u32){
  let sw=self.w;let sh=self.h;let px=self.pixels();let cx=x as f32+w as f32/2.0;let cy=y as f32+h as f32/2.0;let hx=w as f32/2.0-rad;let hy=h as f32/2.0-rad;
  for yy in y.max(0)..(y+h).min(sh){for xx in x.max(0)..(x+w).min(sw){
   let qx=(xx as f32+0.5-cx).abs()-hx;let qy=(yy as f32+0.5-cy).abs()-hy;
   let d=(qx.max(0.0).powi(2)+qy.max(0.0).powi(2)).sqrt()+qx.max(qy).min(0.0)-rad;
   let a=((0.5-d).clamp(0.0,1.0)*255.0).round() as u8;
   if a>0{let i=(yy*sw+xx) as usize;px[i]=Self::over(px[i],c,a);}
  }}
 }
 unsafe fn font(&mut self,size:i32,bold:bool)->HFONT{
  let face=wide("Microsoft YaHei UI");
  *self.fonts.entry((size,bold)).or_insert_with(||CreateFontW(-size,0,0,0,if bold{600}else{400},0,0,0,DEFAULT_CHARSET as u32,OUT_DEFAULT_PRECIS as u32,CLIP_DEFAULT_PRECIS as u32,ANTIALIASED_QUALITY as u32,DEFAULT_PITCH as u32,face.as_ptr()))
 }
 unsafe fn measure(&mut self,text:&str,size:i32,bold:bool)->i32{
  let font=self.font(size,bold);if font.is_null(){return i32::MAX}
  let old=SelectObject(self.dc,font as HGDIOBJ);let t=wide(text);let mut extent=SIZE{cx:0,cy:0};
  let ok=GetTextExtentPoint32W(self.dc,t.as_ptr(),(t.len()-1) as i32,&mut extent);SelectObject(self.dc,old);
  if ok!=0{extent.cx}else{i32::MAX}
 } pub unsafe fn text(&mut self,s:&str,x:i32,y:i32,w:i32,h:i32,size:i32,bold:bool,c:u32,center:bool){
  if w<=0||h<=0{return}
  let font=self.font(size,bold);
  if font.is_null(){return}
  let old=SelectObject(self.dc,font as HGDIOBJ);SetBkMode(self.dc,TRANSPARENT as i32);SetTextColor(self.dc,((c&255)<<16)|(c&0xff00)|((c>>16)&255));
  let mut r=RECT{left:x,top:y,right:x+w,bottom:y+h};let txt=wide(s);
  let mut format=DT_NOPREFIX|DT_END_ELLIPSIS|DT_SINGLELINE|DT_VCENTER;if center{format|=DT_CENTER}
  DrawTextW(self.dc,txt.as_ptr(),(txt.len()-1) as i32,&mut r,format);SelectObject(self.dc,old);GdiFlush();
  // GDI can zero alpha while rasterizing glyphs. Text is only placed inside fully opaque content areas.
  let sw=self.w;let sh=self.h;let px=self.pixels();
  for yy in y.max(0)..(y+h).min(sh){for xx in x.max(0)..(x+w).min(sw){px[(yy*sw+xx) as usize]|=0xff000000;}}
 }
 pub unsafe fn update(&self,hwnd:HWND,x:i32,y:i32)->bool{
  let pt=POINT{x,y};let src=POINT{x:0,y:0};let size=SIZE{cx:self.w,cy:self.h};let blend=BLENDFUNCTION{BlendOp:AC_SRC_OVER as u8,BlendFlags:0,SourceConstantAlpha:255,AlphaFormat:AC_SRC_ALPHA as u8};let dc=GetDC(null_mut());
  let ok=UpdateLayeredWindow(hwnd,dc,&pt,&size,self.dc,&src,0,&blend,ULW_ALPHA)!=0;ReleaseDC(null_mut(),dc);ok
 }
 #[cfg(feature="diagnostics")]
 pub fn png(&mut self,path:&Path)->Result<(),String>{
  let w=self.w as u32;let h=self.h as u32;let mut buf=Vec::with_capacity((w*h*4) as usize);
  for &v in self.pixels().iter(){let a=(v>>24)&255;for shift in [16,8,0]{buf.push(if a==0{0}else{(((v>>shift)&255)*255/a).min(255) as u8})}buf.push(a as u8)}
  let f=File::create(path).map_err(|e|e.to_string())?;let mut enc=png::Encoder::new(f,w,h);enc.set_color(png::ColorType::Rgba);enc.set_depth(png::BitDepth::Eight);enc.write_header().map_err(|e|e.to_string())?.write_image_data(&buf).map_err(|e|e.to_string())
 }
}
impl Drop for Surface{fn drop(&mut self){unsafe{SelectObject(self.dc,self.old);for (_,font) in self.fonts.drain(){DeleteObject(font as HGDIOBJ);}DeleteObject(self.bmp as HGDIOBJ);DeleteDC(self.dc);}}}
pub unsafe fn capsule(hover:bool)->Result<Surface,String>{
 let mut s=Surface::new(CAP_W,CAP_H)?;s.round(0,0,CAP_W,CAP_H,15.0,if hover{0x5b7595}else{0x465d7b});
 let label="AI 提示词";let text_w=s.measure(label,13,true).clamp(1,CAP_W-28);
 let group_w=7+5+text_w;let x=(CAP_W-group_w)/2;
 s.round(x,11,7,7,3.5,CYAN);s.text(label,x+12,4,text_w+2,22,13,true,TEXT,false);Ok(s)
}
pub unsafe fn panel(items:&[Prompt],stage:usize,scroll:usize,hover:Hit,busy:bool,status:&str)->Result<Surface,String>{
 let display=displayed(items,stage,scroll);let h=panel_height(display.len());let footer=h-FOOTER;let mut s=Surface::new(W,h)?;
 s.round(0,0,W,h,10.0,BORDER);s.round(1,1,W-2,h-2,9.0,PANEL);
 s.text("AI 提示词",20,13,90,28,17,true,TEXT,false);
 if !status.is_empty(){s.text(status,114,13,230,28,12,false,MUTED,false);}
 s.round(SYNC_X,SYNC_Y,SYNC_W,SYNC_H,7.0,if hover==Hit::Sync&&!busy{HOVER}else{0x30343e});
 s.text("同步",SYNC_X+4,SYNC_Y,SYNC_W-8,SYNC_H,13,true,if busy{MUTED}else{TEXT},true); s.round(20,HEADER-3,W-40,1,0.0,LINE);
 for (row,&ix) in display.iter().enumerate(){
  let p=&items[ix];let y=HEADER+row as i32*ROW;
  if hover==Hit::Card(ix){s.round(CARD_X,y+3,W-2*CARD_X,ROW-6,8.0,HOVER);}
  s.text(&p.title,24,y+9,W-48,22,14,true,TEXT,false);
  let lines=preview_lines(&p.body,|t|s.measure(t,13,false)<=W-48);
  s.text(&lines[0],24,y+37,W-48,18,13,false,MUTED,false);
  s.text(&lines[1],24,y+57,W-48,18,13,false,MUTED,false);
  if row+1<display.len(){s.round(24,y+ROW-1,W-48,1,0.0,LINE);}
 }
 if display.is_empty(){s.text("此阶段还没有提示词",20,HEADER+14,W-40,48,14,false,MUTED,true);}
 s.round(20,footer,W-40,1,0.0,LINE);
 for i in 0..3{
  let x=TAB_X+i as i32*TAB_STRIDE;let selected=i==stage;
  if selected||hover==Hit::Tab(i){s.round(x,footer+TAB_Y,TAB_STRIDE-5,TAB_H,7.0,if selected{0x344b57}else{HOVER});}
  s.text(STAGES[i],x+5,footer+TAB_Y,TAB_STRIDE-15,TAB_H,14,selected,if selected{CYAN}else{MUTED},true);
 }
 Ok(s)
}
#[cfg(test)]
mod layout_tests{
 use super::*;
 #[test]fn capsule_group_is_visually_centered(){
  for hover in [false,true]{
   let mut surface=unsafe{capsule(hover).unwrap()};let mut min=CAP_W;let mut max=-1;
   for (i,pixel) in surface.pixels().iter().enumerate(){
    if (pixel>>8)&255>=170{let x=i as i32%CAP_W;min=min.min(x);max=max.max(x);}
   }
   let right=CAP_W-1-max;println!("hover={hover}; left={min}; right={right}");
   assert!(max>=min&&(min-right).abs()<=2,"hover={hover}; left={min}; right={right}");
  }
 }
 fn test_lines(t:&str)->[String;2]{preview_lines(t,|s|s.chars().count()<=27)}
 #[test]fn footer_stays_bottom_for_each_stage(){for n in [0,1,3,6]{let d=(0..n).collect::<Vec<_>>();let y=panel_height(n)-FOOTER+25;assert_eq!(hit(80,y,&d),Hit::Tab(0));assert_eq!(hit(216,y,&d),Hit::Tab(1));assert_eq!(hit(351,y,&d),Hit::Tab(2));assert_eq!(hit(W-60,24,&d),Hit::Sync);}}
 #[test]fn preview_keeps_two_spaced_lines(){let text="中".repeat(80);let lines=test_lines(&text);assert!(!lines[0].is_empty());assert!(lines[1].ends_with('…'));}
 #[test]fn no_closing_punctuation_at_line_start(){
  let lines=test_lines(&("中".repeat(27)+"，后续"));assert!(!lines[1].starts_with('，'),"{:?}",lines);
 }
 #[test]fn no_opening_punctuation_at_line_end(){
  let lines=test_lines(&("中".repeat(26)+"（示例说明）"));assert!(!lines[0].ends_with('（'),"{:?}",lines);
 }
 #[test]fn compact_sync_hitbox(){
  assert_eq!(hit(W-90,24,&[0]),Hit::None);
  assert_eq!(hit(W-42,24,&[0]),Hit::Sync);
 } #[test]fn multiple_punctuation_stays_with_previous_text(){
  let lines=test_lines(&("中".repeat(27)+"？！）下一行"));assert!(!lines[1].chars().next().is_some_and(no_start),"{:?}",lines);
 }
 #[test]fn ellipsis_reserves_measured_width(){
  let lines=test_lines(&"中".repeat(100));assert_eq!(lines[1].chars().count(),27);assert!(lines[1].ends_with('…'));
 }}