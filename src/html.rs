use crate::dom::{Element,Node};
use std::collections::BTreeMap;
const VOID:&[&str]=&["meta","link","br","hr","img","input"];
pub fn parse(input:&str)->Element{
 let mut stack=vec![Element{tag:"document".into(),attrs:BTreeMap::new(),children:vec![]}];
 let b=input.as_bytes(); let mut i=0;
 while i<b.len(){
  if input[i..].starts_with("<!--"){ if let Some(e)=input[i..].find("-->"){i+=e+3;continue;} break; }
  if b[i]==b'<'{
   if let Some(end)=input[i..].find('>'){
    let raw=&input[i+1..i+end]; i+=end+1;
    let raw=raw.trim(); if raw.starts_with('!')||raw.starts_with('?'){continue;}
    if let Some(name)=raw.strip_prefix('/'){
      let name=name.trim().to_ascii_lowercase();
      while stack.len()>1{let done=stack.pop().unwrap();let is=done.tag==name;stack.last_mut().unwrap().children.push(Node::Element(done));if is{break;}}
      continue;
    }
    let self_close=raw.ends_with('/'); let raw=raw.trim_end_matches('/').trim();
    let mut parts=raw.splitn(2,|c:char|c.is_whitespace());
    let tag=parts.next().unwrap_or("").to_ascii_lowercase(); if tag.is_empty(){continue;}
    let attrs=parse_attrs(parts.next().unwrap_or(""));
    let el=Element{tag:tag.clone(),attrs,children:vec![]};
    if tag=="style"||tag=="script"{
      let close=format!("</{}>",tag);
      if let Some(pos)=input[i..].to_ascii_lowercase().find(&close){
        let mut el=el; el.children.push(Node::Text(input[i..i+pos].to_string()));
        stack.last_mut().unwrap().children.push(Node::Element(el)); i+=pos+close.len(); continue;
      }
    }
    if self_close||VOID.contains(&tag.as_str()){stack.last_mut().unwrap().children.push(Node::Element(el));}else{stack.push(el);}
    continue;
   }
  }
  let start=i; while i<b.len()&&b[i]!=b'<'{i+=1;}
  let text=decode(&input[start..i]); let text=text.split_whitespace().collect::<Vec<_>>().join(" ");
  if !text.is_empty(){stack.last_mut().unwrap().children.push(Node::Text(text));}
 }
 while stack.len()>1{let done=stack.pop().unwrap();stack.last_mut().unwrap().children.push(Node::Element(done));}
 stack.pop().unwrap()
}
fn parse_attrs(s:&str)->BTreeMap<String,String>{
 let mut m=BTreeMap::new(); let chars:Vec<char>=s.chars().collect(); let mut i=0;
 while i<chars.len(){while i<chars.len()&&(chars[i].is_whitespace()||chars[i]=='/'){i+=1;} if i>=chars.len(){break;}
  let st=i; while i<chars.len()&&!chars[i].is_whitespace()&&chars[i]!='='{i+=1;}
  let name:String=chars[st..i].iter().collect::<String>().to_ascii_lowercase();
  while i<chars.len()&&chars[i].is_whitespace(){i+=1;}
  let mut val=String::new();
  if i<chars.len()&&chars[i]=='='{i+=1;while i<chars.len()&&chars[i].is_whitespace(){i+=1;}
   if i<chars.len()&&(chars[i]=='\"'||chars[i]=='\''){let q=chars[i];i+=1;let st=i;while i<chars.len()&&chars[i]!=q{i+=1;}val=chars[st..i].iter().collect();i+=1;}
   else{let st=i;while i<chars.len()&&!chars[i].is_whitespace(){i+=1;}val=chars[st..i].iter().collect();}}
  if !name.is_empty(){m.insert(name,decode(&val));}}
 m}
pub fn decode(s:&str)->String{s.replace("&lt;","<").replace("&gt;",">").replace("&quot;","\"").replace("&#39;","'").replace("&amp;","&")}
#[cfg(test)] mod tests{use super::*;#[test]fn parses(){let d=parse("<body><h1 class=\"x\">Hi</h1><p>Yo</p></body>");assert_eq!(d.find("h1").unwrap().text(),"Hi");}}
