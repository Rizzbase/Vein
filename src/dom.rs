use std::collections::BTreeMap;
#[derive(Debug, Clone, PartialEq)]
pub enum Node { Element(Element), Text(String) }
#[derive(Debug, Clone, PartialEq)]
pub struct Element { pub tag: String, pub attrs: BTreeMap<String,String>, pub children: Vec<Node> }
impl Element {
 pub fn attr(&self,k:&str)->Option<&str>{self.attrs.get(k).map(|s|s.as_str())}
 pub fn classes(&self)->Vec<&str>{self.attr("class").unwrap_or("").split_whitespace().collect()}
 pub fn text(&self)->String{let mut s=String::new();for c in &self.children{match c{Node::Text(t)=>s.push_str(t),Node::Element(e)=>s.push_str(&e.text())}}s}
 pub fn find<'a>(&'a self,tag:&str)->Option<&'a Element>{if self.tag==tag{return Some(self)}for c in &self.children{if let Node::Element(e)=c{if let Some(f)=e.find(tag){return Some(f)}}}None}
}
