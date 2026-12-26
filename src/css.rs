use crate::dom::Element;
use std::collections::BTreeMap;
#[derive(Debug,Clone)] pub struct Rule{pub selector:String,pub decls:BTreeMap<String,String>,pub order:usize}
pub fn parse(css:&str)->Vec<Rule>{let mut out=vec![];for (order,chunk) in css.split('}').enumerate(){let Some((sel,body))=chunk.split_once('{')else{continue};let mut decls=BTreeMap::new();for d in body.split(';'){if let Some((k,v))=d.split_once(':'){decls.insert(k.trim().into(),v.trim().into());}}for s in sel.split(','){let s=s.trim();if !s.is_empty(){out.push(Rule{selector:s.into(),decls:decls.clone(),order});}}}out}
fn specificity(sel:&str)->u32{sel.chars().map(|c|match c{'#'=>100,'.'=>10,_=>0}).sum::<u32>()+sel.split_whitespace().count() as u32}
fn matches(el:&Element,sel:&str)->bool{ // last compound only in proof; descendant checked loosely by caller ancestry omitted
 let s=sel.split_whitespace().last().unwrap_or("");
 if let Some(id)=s.strip_prefix('#'){return el.attr("id")==Some(id);}
 if let Some(cls)=s.strip_prefix('.'){return el.classes().contains(&cls);}
 if let Some((tag,cls))=s.split_once('.'){return el.tag==tag&&el.classes().contains(&cls);}
 el.tag==s||s=="*"}
pub fn style_for(el:&Element,rules:&[Rule],parent:&BTreeMap<String,String>)->BTreeMap<String,String>{
 let mut st=BTreeMap::new();
 for k in ["color","font-size"]{if let Some(v)=parent.get(k){st.insert(k.into(),v.clone());}}
 let mut matched:Vec<&Rule>=rules.iter().filter(|r|matches(el,&r.selector)).collect();
 matched.sort_by_key(|r|(specificity(&r.selector),r.order));
 for r in matched{for(k,v)in &r.decls{st.insert(k.clone(),v.clone());}}
 if let Some(inline)=el.attr("style"){for d in inline.split(';'){if let Some((k,v))=d.split_once(':'){st.insert(k.trim().into(),v.trim().into());}}}
 st}
pub fn px(v:Option<&String>,default:f32)->f32{v.and_then(|s|s.trim().trim_end_matches("px").parse::<f32>().ok()).unwrap_or(default)}
#[cfg(test)]mod tests{use super::*;#[test]fn css(){let r=parse("h1{color:red} .x{color:blue}");assert_eq!(r.len(),2);}}
