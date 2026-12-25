use std::{collections::{HashSet},fs,path::{Path,PathBuf},process::{Command,Stdio},io::{Read,Write},thread,time::{Duration,Instant,SystemTime,UNIX_EPOCH}};
use std::os::windows::process::CommandExt;


pub const STAGES:[&str;3]=["开始前","进行时","完成后"];
pub type R<T>=Result<T,String>;
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Prompt{pub id:String,pub title:String,pub body:String,pub stage:usize}
pub fn norm(s:&str)->String{s.replace("\r\n","\n").replace('\r',"\n").trim_matches(&['\u{feff}','\n'][..]).to_owned()}
pub fn parse(s:&str)->R<Vec<Prompt>>{
 let mut result=Vec::new();let mut stage=None;let mut current=None::<Prompt>;let mut body=Vec::new();let mut active=false;let mut seen=HashSet::new();
 let normalized=norm(s);
 for line in normalized.lines(){
  if active{
   if line=="<!-- /prompt -->"{
    let mut p=current.take().ok_or("缺少标题")?;
    p.body=body.join("\n").trim_matches('\n').to_owned();body.clear();active=false;
    if p.body.trim().is_empty(){return Err("提示词正文不能为空".into())}result.push(p);
   }else{body.push(line.to_owned());}continue;
  }
  if let Some(g)=line.strip_prefix("## "){if let Some(i)=STAGES.iter().position(|&x|x==g){if current.is_some(){return Err("缺少正文".into())}stage=Some(i);continue;}}
  if let Some(head)=line.strip_prefix("### ["){
   let (id,title)=head.split_once("] ").ok_or("标题格式不正确")?;
   if current.is_some()||id.is_empty()||id.len()>64||!id.chars().all(|c|c.is_ascii_alphanumeric()||c=='-'||c=='_')||!seen.insert(id.to_ascii_lowercase())||title.trim().is_empty(){return Err("标题或ID格式错误".into())}
   current=Some(Prompt{id:id.into(),title:title.trim().into(),body:String::new(),stage:stage.ok_or("缺少阶段")?});continue;
  }
  if line=="<!-- prompt -->"{if current.is_none(){return Err("缺少标题".into())}active=true;}
  else if line=="<!-- /prompt -->"||line.starts_with("### "){return Err("正文标记错误".into())}
 }
 if active||current.is_some()||result.is_empty(){return Err("词库为空或格式不完整".into())}Ok(result)
}
pub fn should_hide(ms:u64,in_capsule:bool,in_panel:bool,modal:bool)->bool{ms>=350&&!in_capsule&&!in_panel&&!modal}
// Bottom-taskbar panels center on the capsule and float 10px above the work area.
pub fn flyout_position(cap:(i32,i32,i32,i32),work:(i32,i32,i32,i32),w:i32,h:i32)->(i32,i32){
 let (cl,ct,cr,cb)=cap;let (wl,wt,wr,wb)=work;let gap=10;
 let x=(cl+(cr-cl-w)/2).clamp(wl+gap,(wr-w-gap).max(wl+gap));
 let y=if ct>=wb {wb-h-gap}else if cb<=wt {wt+gap}else if ct-h-gap>=wt+gap {ct-h-gap}else{cb+gap};
 (x,y.clamp(wt+gap,(wb-h-gap).max(wt+gap)))
}pub fn root()->PathBuf{std::env::current_exe().ok().and_then(|p|p.parent().map(Path::to_path_buf)).unwrap_or_else(||PathBuf::from("."))}
pub fn load(root:&Path)->R<Vec<Prompt>>{
 let text=fs::read_to_string(root.join("PROMPTS.md")).map_err(|e|e.to_string())?;parse(&text)
}
pub fn accept_remote(root:&Path,text:&str)->R<Vec<Prompt>>{
 let items=parse(text)?;atomic(&root.join("PROMPTS.md"),text)?;Ok(items)
}pub fn atomic(p:&Path,contents:&str)->R<()>{
 let tmp=p.with_extension(format!("{}.tmp",unique_id()));
 {let mut file=fs::File::create(&tmp).map_err(|e|e.to_string())?;file.write_all(contents.as_bytes()).map_err(|e|e.to_string())?;file.sync_all().map_err(|e|e.to_string())?;}
 fs::rename(&tmp,p).map_err(|e|e.to_string())
}
pub fn unique_id()->String{format!("{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos())}
const DEFAULT_REPO:&str="HDC327/promptbox-rust";
pub fn repo_endpoint(repo:&str)->R<String>{
 let valid=|v:&str|!v.is_empty()&&v!="."&&v!=".."&&v.chars().all(|c|c.is_ascii_alphanumeric()||matches!(c,'-'|'_'|'.'));
 let (owner,name)=repo.trim().split_once('/').ok_or("source.txt 应为 owner/repo")?;
 if !valid(owner)||!valid(name){return Err("source.txt 仓库格式无效".into())}
 Ok(format!("repos/{owner}/{name}/contents/PROMPTS.md?ref=main"))
}
fn source(root:&Path)->R<String>{
 let repo=match fs::read_to_string(root.join("source.txt")){
  Ok(v)=>v,
  Err(e) if e.kind()==std::io::ErrorKind::NotFound=>DEFAULT_REPO.into(),
  Err(_)=>return Err("source.txt 读取失败".into())
 };
 repo_endpoint(&repo)
}
fn gh_executable()->PathBuf{
 std::env::var_os("ProgramFiles").map(PathBuf::from).map(|p|p.join("GitHub CLI").join("gh.exe")).filter(|p|p.is_file()).unwrap_or_else(||"gh.exe".into())
}
fn drain(mut stream:impl Read+Send+'static)->thread::JoinHandle<Vec<u8>>{
 thread::spawn(move||{let mut bytes=Vec::new();let _=stream.read_to_end(&mut bytes);bytes})
}
// Read-only raw Markdown; no token or local profile is included in the request body.
pub fn get_remote(root:&Path)->R<String>{
 let endpoint=source(root)?;
 let mut child=Command::new(gh_executable()).args(["api","--method","GET","-H","Accept: application/vnd.github.raw+json",&endpoint])
  .env("GH_PROMPT_DISABLED","1").env("GH_NO_UPDATE_NOTIFIER","1").creation_flags(0x08000000)
  .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|_|"请先安装 GitHub CLI".to_owned())?;
 let out=drain(child.stdout.take().ok_or("Git 无输出")?);let err=drain(child.stderr.take().ok_or("Git 无错误输出")?);
 let start=Instant::now();
 let status=loop{
  if let Some(s)=child.try_wait().map_err(|_|"Git 进程状态失败")?{break s;}
  if start.elapsed()>Duration::from_secs(60){let _=child.kill();let _=child.wait();return Err("Git 请求超时".into())}
  thread::sleep(Duration::from_millis(30));
 };
 let text=out.join().map_err(|_|"Git 读取失败")?;let _=err.join();
 if !status.success(){return Err("Git 读取失败，请检查仓库、网络或登录权限".into())}
 String::from_utf8(text).map_err(|_|"Git 正文非 UTF-8".into())
}#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum CoverMode{Normal,TopmostOverlay,Fullscreen}
pub fn cover_policy(visible:bool,covers_screen:bool,topmost:bool)->CoverMode{
 if !visible||!covers_screen{CoverMode::Normal}else if topmost{CoverMode::TopmostOverlay}else{CoverMode::Fullscreen}
}
#[cfg(test)] mod tests;
