//! командная оболочка
use alloc::{collections::VecDeque,string::{String,ToString}};
use pc_keyboard::{Keyboard,layouts,ScancodeSet1,HandleControl,DecodedKey,KeyCode};
use futures_util::StreamExt;
use crate::println;
// длина строки
const MAX_LINE:usize=72;
const COMMANDS:[&str;28]=["help","clear","about","uptime","mem","calc","echo","history","reboot","version","pwd","ls","cd","mkdir","touch","write","append","cat","rm","rmdir","fsinfo","save","load","snake","import","export","ramread","ramwrite"];
#[derive(Clone)]
pub struct InputLine{bytes:[u8;MAX_LINE],len:usize,cursor:usize}
impl InputLine{
 pub fn new()->Self{Self{bytes:[0;MAX_LINE],len:0,cursor:0}}
 pub fn text(&self)->&str{core::str::from_utf8(&self.bytes[..self.len]).unwrap()}
 pub fn insert(&mut self,b:u8)->bool{
  if !(0x20..=0x7e).contains(&b)||self.len==MAX_LINE{return false}
  // сдвиг символов
  self.bytes.copy_within(self.cursor..self.len,self.cursor+1);self.bytes[self.cursor]=b;
  self.len+=1;self.cursor+=1;true
 }
 pub fn backspace(&mut self){if self.cursor>0{self.cursor-=1;self.delete();}}
 pub fn delete(&mut self){if self.cursor<self.len{self.bytes.copy_within(self.cursor+1..self.len,self.cursor);self.len-=1;}}
 pub fn left(&mut self){self.cursor=self.cursor.saturating_sub(1);}
 pub fn right(&mut self){self.cursor=(self.cursor+1).min(self.len);}
 pub fn set(&mut self,text:&str){*self=Self::new();for b in text.bytes(){self.insert(b);}}
 fn draw(&self){crate::vga_buffer::draw_input(self.text(),self.cursor);}
}
fn accent(args:core::fmt::Arguments<'_>){crate::vga_buffer::colored(0x0b,args)}
fn error(message:&str){crate::vga_buffer::colored(0x0c,format_args!("{}\n",message));}
fn welcome(){
 accent(format_args!("Welcome to Rust OS\n"));
 println!("An educational operating system by Golovacheva, BPS2402.");
 println!("Type help to see commands. English keyboard layout.");
 println!("Up/Down: history  Left/Right: edit  Tab: complete");
 println!("Ctrl+L: clear screen  Ctrl+U: clear line\n");
}
pub async fn run(){
 let mut stream=crate::task::keyboard::ScancodeStream::new();
 let mut keyboard=Keyboard::new(ScancodeSet1::new(),layouts::Us104Key,HandleControl::MapLettersToUnicode);
 let mut line=InputLine::new();let mut history:VecDeque<String>=VecDeque::new();
 let mut selected:Option<usize>=None;let mut draft=InputLine::new();
 welcome();
 if let Ok(true) = crate::filesystem::FS.lock().load() { println!("Saved files loaded."); }
 line.draw();
 while let Some(code)=stream.next().await{
  let decoded=match keyboard.add_byte(code){Ok(Some(e))=>keyboard.process_keyevent(e),_=>None};
  match decoded{
   Some(DecodedKey::Unicode('\n'))|Some(DecodedKey::Unicode('\r'))=>{
    println!();let text=line.text().trim();
    if !text.is_empty(){
     // история команд
     if history.back().map(|s|s.as_str())!=Some(text){if history.len()==16{history.pop_front();}history.push_back(text.to_string());}
     if text == "snake" {
      play_snake(&mut stream, &mut keyboard).await;
     } else {
      execute(text,&history);
     }
    }
    line=InputLine::new();selected=None;
   }
   Some(DecodedKey::Unicode('\u{8}'))=>line.backspace(),
   Some(DecodedKey::Unicode('\u{7f}'))=>line.delete(),
   Some(DecodedKey::Unicode('\u{c}'))=>{crate::vga_buffer::clear_console();},
   Some(DecodedKey::Unicode('\u{15}'))=>{line=InputLine::new();selected=None;},
   Some(DecodedKey::Unicode('\u{3}'))=>{println!("^C");line=InputLine::new();selected=None;},
   Some(DecodedKey::Unicode('\t'))=>{
    // дополнение команды
    let prefix=line.text();let mut matches=COMMANDS.iter().filter(|c|c.starts_with(prefix));
    if let Some(first)=matches.next(){if matches.next().is_none(){line.set(first);}}
   }
   Some(DecodedKey::Unicode(ch)) if ch.is_ascii_graphic()||ch==' '=>{line.insert(ch as u8);},
   Some(DecodedKey::RawKey(KeyCode::ArrowLeft))=>line.left(),
   Some(DecodedKey::RawKey(KeyCode::ArrowRight))=>line.right(),
   Some(DecodedKey::RawKey(KeyCode::Home))=>line.cursor=0,
   Some(DecodedKey::RawKey(KeyCode::End))=>line.cursor=line.len,
   Some(DecodedKey::RawKey(KeyCode::Delete))=>line.delete(),
   Some(DecodedKey::RawKey(KeyCode::ArrowUp)) if !history.is_empty()=>{
    let i=match selected{None=>{draft=line.clone();history.len()-1},Some(i)=>i.saturating_sub(1)};
    selected=Some(i);line.set(&history[i]);
   }
   Some(DecodedKey::RawKey(KeyCode::ArrowDown))=>{
    if let Some(i)=selected{if i+1<history.len(){selected=Some(i+1);line.set(&history[i+1]);}else{selected=None;line=draft.clone();}}
   }
   _=>{}
  }
  line.draw();
 }
}
async fn play_snake(
    stream: &mut crate::task::keyboard::ScancodeStream,
    keyboard: &mut Keyboard<layouts::Us104Key, ScancodeSet1>,
) {
    use core::{future::poll_fn, task::Poll};
    use crate::{interrupts::timer_ticks, snake::{Game, TIMER}};
    let mut game = Game::new(timer_ticks());
    crate::vga_buffer::clear_console();
    game.draw();
    poll_fn(|cx| {
        TIMER.register(cx.waker());
        if game.tick(timer_ticks()) { game.draw(); }
        for _ in 0..32 {
            match stream.poll_next_unpin(cx) {
                Poll::Ready(Some(code)) => {
                    let key = keyboard.add_byte(code).ok().flatten().and_then(|event| keyboard.process_keyevent(event));
                    if game.key(key) { return Poll::Ready(()); }
                }
                Poll::Ready(None) => return Poll::Ready(()),
                Poll::Pending => return Poll::Pending,
            }
        }
        cx.waker().wake_by_ref();
        Poll::Pending
    }).await;
    TIMER.take();
    crate::vga_buffer::clear_console();
}

pub fn split_command(input:&str)->(&str,&str){
 let input=input.trim();match input.find(char::is_whitespace){Some(i)=>(&input[..i],input[i..].trim()),None=>(input,"")}
}
fn execute(input:&str,history:&VecDeque<String>){
 // разбор команды
 let(cmd,args)=split_command(input);
 if !args.is_empty()&&!matches!(cmd,"calc"|"echo"|"ls"|"cd"|"mkdir"|"touch"|"write"|"append"|"cat"|"rm"|"rmdir"|"import"|"export"|"ramwrite") {error("This command does not take arguments. Type help.");return}
 match cmd{
  "help"=>{
   accent(format_args!("Commands\n"));
   println!("  help          Show this list");println!("  clear         Clear the console");
   println!("  about         About the OS and its author");println!("  uptime        Time since boot");
   println!("  mem           Heap memory statistics");println!("  calc EXPR     Integer arithmetic: + - * / % and parentheses");
   println!("  echo TEXT     Print text");println!("  history       Last 16 commands");
   println!("  version       Shell version");println!("  reboot        Restart the virtual computer");
   println!("  pwd / ls [DIR] / cd DIR / mkdir DIR");
   println!("  touch FILE / write FILE TEXT / append FILE TEXT");
   println!("  cat FILE / rm FILE / rmdir DIR / fsinfo");
   println!("  save / load   Save files or restore them from disk");
   println!("  ls /shared    List shared files on Mac");
   println!("  Use /shared/FILE with cat, write, append or touch");
   println!("  import FILE / export FILE   Exchange with Mac shared folder");
   println!("  ramread / ramwrite NUMBER   Exchange numbers with Mac RAM");
   println!("  snake         Play Snake");
  }
  "import"|"export"=>match crate::shared::transfer(args,cmd=="export") {
   Ok(())=>println!("Transfer complete."),
   Err(e)=>error(e),
  },
  "ramread"=>match crate::shared_ram::read() {
   Ok(value)=>println!("Mac -> Rust OS: {}",value),
   Err(e)=>error(e),
  },
  "ramwrite"=>match args.parse::<u64>() {
   Ok(value)=>match crate::shared_ram::write(value) {
    Ok(())=>println!("Rust OS -> Mac: {}",value),
    Err(e)=>error(e),
   },
   Err(_)=>error("Usage: ramwrite NONNEGATIVE_INTEGER"),
  },
  "save"=>match crate::filesystem::FS.lock().save() {
   Ok(())=>println!("Files saved."),
   Err(e)=>error(e),
  },
  "load"=>match crate::filesystem::FS.lock().load() {
   Ok(true)=>println!("Saved files loaded."),
   Ok(false)=>println!("No saved files."),
   Err(e)=>error(e),
  },
  "pwd"=>println!("{}",crate::filesystem::FS.lock().cwd()),
  "fsinfo"=>{
   let fs=crate::filesystem::FS.lock();let(entries,bytes)=fs.usage();
   println!("RAM filesystem | use save to keep files after reboot");
   println!("Entries: {}/24 | file data: {} bytes",entries,bytes);
   println!("Limit: 1024 bytes/file, 96 bytes/path. Names: A-Z a-z 0-9 . _ -");
  }
  "ls"|"cd"|"mkdir"|"touch"|"write"|"append"|"cat"|"rm"|"rmdir"=>{
   let (path,text) = if matches!(cmd,"write"|"append") { split_command(args) } else { (args,"") };
   if let Some(result)=crate::shared::command(cmd,path,text) {
    if let Err(message)=result { error(message); }
    return;
   }
   let mut fs=crate::filesystem::FS.lock();
   let result=match cmd{
    "ls"=>fs.list(args,|name,dir,size|{if dir{println!("{}/",name)}else{println!("{}  {} bytes",name,size)}}),
    "cd"=>fs.cd(args),
    "mkdir"=>fs.create(args,true),
    "touch"=>fs.create(args,false),
    "write"|"append"=>{let(path,text)=split_command(args);fs.write(path,text,cmd=="append")},
    "cat"=>fs.read(args).map(|text|println!("{}",text)),
    "rm"=>fs.remove(args,false),
    "rmdir"=>fs.remove(args,true),
    _=>unreachable!(),
   };
   if let Err(message)=result{error(message)}
  }
  "clear"=>crate::vga_buffer::clear_console(),
  "about"=>{accent(format_args!("Rust OS / Shell 1.0\n"));println!("Author: Golovacheva | Group: BPS2402");println!("Built in Rust, based on Philipp Oppermann's OS course.");println!("x86_64 | VGA | interrupts | paging | heap | async tasks");},
  "version"=>println!("Rust OS Shell 1.0"),
  "uptime"=>{let s=crate::interrupts::uptime_millis()/1000;println!("Uptime: {}h {}m {}s",s/3600,s/60%60,s%60);},
  "mem"=>{
   let(live,peak,free,cached)=crate::allocator::heap_stats();
   println!("Heap total:      {} bytes",crate::allocator::HEAP_SIZE);
   println!("Live payload:    {} bytes",live);println!("Peak payload:    {} bytes",peak);
   println!("Free pool:       {} bytes",free);println!("Cached blocks:   {} bytes",cached);
   println!("Live payload excludes alignment and allocator metadata.");
  }
  "calc"=>match calculate(args){Ok(n)=>println!("= {}",n),Err(e)=>error(e)},
  "echo"=>println!("{}",args),
  "history"=>{for(i,c)in history.iter().enumerate(){println!("{:2}  {}",i+1,c);}},
  "reboot"=>{println!("Restarting...");reboot();},
  ""=>{},
  _=>error("Unknown command. Type help to see available commands."),
 }
}
fn reboot()->!{
 x86_64::instructions::interrupts::disable();
 // перезапуск системы
 unsafe{
  use x86_64::instructions::port::Port;
  let mut status=Port::<u8>::new(0x64);
  for _ in 0..100000{if status.read()&2==0{break}}
  status.write(0xfe);
 }
 crate::halt_loop()
}
struct Parser<'a>{s:&'a[u8],at:usize}
impl Parser<'_>{
 fn skip(&mut self){while self.at<self.s.len()&&self.s[self.at].is_ascii_whitespace(){self.at+=1;}}
 fn eat(&mut self,b:u8)->bool{self.skip();if self.s.get(self.at)==Some(&b){self.at+=1;true}else{false}}
 fn expr(&mut self)->Result<i64,&'static str>{
  let mut n=self.term()?;
  loop{if self.eat(b'+'){n=n.checked_add(self.term()?).ok_or("Integer overflow")?;}
   else if self.eat(b'-'){n=n.checked_sub(self.term()?).ok_or("Integer overflow")?;}else{return Ok(n)}}
 }
 fn term(&mut self)->Result<i64,&'static str>{
  let mut n=self.unary()?;
  loop{if self.eat(b'*'){n=n.checked_mul(self.unary()?).ok_or("Integer overflow")?;}
   else if self.eat(b'/'){let d=self.unary()?;if d==0{return Err("Division by zero")}n=n.checked_div(d).ok_or("Integer overflow")?;}
   else if self.eat(b'%'){let d=self.unary()?;if d==0{return Err("Division by zero")}n=n.checked_rem(d).ok_or("Integer overflow")?;}
   else{return Ok(n)}}
 }
 fn unary(&mut self)->Result<i64,&'static str>{
  if self.eat(b'+'){return self.unary()}
  if self.eat(b'-'){
   self.skip();if self.s.get(self.at).is_some_and(u8::is_ascii_digit){return self.number(true)}
   return self.unary()?.checked_neg().ok_or("Integer overflow")
  }
  if self.eat(b'('){let n=self.expr()?;if !self.eat(b')'){return Err("Missing closing parenthesis")}return Ok(n)}
  self.number(false)
 }
 fn number(&mut self,negative:bool)->Result<i64,&'static str>{
  self.skip();let start=self.at;let mut n=0u64;
  while let Some(b)=self.s.get(self.at).copied(){if !b.is_ascii_digit(){break}
   n=n.checked_mul(10).and_then(|n|n.checked_add(u64::from(b-b'0'))).ok_or("Integer overflow")?;self.at+=1;
  }
  if self.at==start{return Err("Expected a number or parenthesized expression")}
  let signed=if negative{-(n as i128)}else{n as i128};i64::try_from(signed).map_err(|_|"Integer overflow")
 }
}
pub fn calculate(expression:&str)->Result<i64,&'static str>{
 if expression.len()>MAX_LINE{return Err("Expression is too long")}
 if expression.trim().is_empty(){return Err("Usage: calc (2 + 3) * 4")}
 let mut parser=Parser{s:expression.as_bytes(),at:0};let n=parser.expr()?;parser.skip();
 if parser.at!=parser.s.len(){return Err("Unexpected character in expression")}Ok(n)
}

#[cfg(test)]
mod tests{
 use super::*;
 #[test_case]
 fn calculator_precedence_parentheses_and_signs(){
  assert_eq!(calculate("2+3*4"),Ok(14));assert_eq!(calculate("(2+3)*4"),Ok(20));
  assert_eq!(calculate("-2 * -3 + 9 % 4"),Ok(7));assert_eq!(calculate("10 / 3"),Ok(3));
  assert_eq!(calculate("-(2+3)"),Ok(-5));
 }
 #[test_case]
 fn calculator_rejects_errors_and_checks_integer_limits(){
  assert!(calculate("1/0").is_err());assert!(calculate("1%0").is_err());
  assert!(calculate("(1+2").is_err());assert!(calculate("1x").is_err());assert!(calculate("").is_err());
  assert_eq!(calculate("-9223372036854775808"),Ok(i64::MIN));
  assert!(calculate("9223372036854775807+1").is_err());
  assert!(calculate("-9223372036854775808/-1").is_err());
  assert!(calculate("99999999999999999999999999999").is_err());
 }
 #[test_case]
 fn input_editing_preserves_text_and_prompt_boundary(){
  let mut line=InputLine::new();line.set("ac");line.left();line.insert(b'b');assert_eq!(line.text(),"abc");
  line.backspace();assert_eq!(line.text(),"ac");line.delete();assert_eq!(line.text(),"a");
  line.left();line.backspace();assert_eq!(line.text(),"a");line.right();line.insert(b'!');assert_eq!(line.text(),"a!");
 }
 #[test_case]
 fn input_is_bounded_and_ascii_only(){
  let mut line=InputLine::new();for _ in 0..72{assert!(line.insert(b'a'));}
  assert!(!line.insert(b'b'));assert!(!line.insert(0xff));assert_eq!(line.text().len(),72);
 }
 #[test_case]
 fn command_split_handles_spaces(){
  assert_eq!(split_command("  calc  2 + 3  "),("calc","2 + 3"));
  assert_eq!(split_command("help"),("help",""));assert_eq!(split_command("  "),("",""));
 }
}
