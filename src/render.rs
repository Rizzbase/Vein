use crate::layout::BoxNode;
use crate::css::px;
pub fn svg(root:&BoxNode)->String{let mut s=format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{:.0}\" height=\"{:.0}\" viewBox=\"0 0 {:.0} {:.0}\">\n",root.w,root.h,root.w,root.h);paint(root,&mut s);s.push_str("</svg>\n");s}
pub fn paint_fragment(root:&BoxNode)->String{let mut s=String::new();paint(root,&mut s);s}
fn paint(b:&BoxNode,out:&mut String){
 if let Some(bg)=b.style.get("background").or_else(||b.style.get("background-color")){out.push_str(&format!("<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"12\" fill=\"{}\"/>\n",b.x,b.y,b.w,b.h,esc(bg)));}
 if !b.spans.is_empty(){for sp in &b.spans{let deco=if sp.href.is_some(){" text-decoration=\"underline\""}else{""};
   out.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"sans-serif\" font-size=\"{:.0}\" fill=\"{}\"{}>{}</text>\n",sp.x,sp.y+sp.font,sp.font,esc(&sp.color),deco,esc(&sp.text)));}}
 else if let Some(text)=&b.text{let font=px(b.style.get("font-size"),16.0);let color=b.style.get("color").map(|s|s.as_str()).unwrap_or("#111111");
  for (i,line) in text.lines().enumerate(){out.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"sans-serif\" font-size=\"{:.0}\" fill=\"{}\">{}</text>\n",b.x,b.y+font+(i as f32*font*1.35),font,esc(color),esc(line)));}}
 for c in &b.children{paint(c,out);}}
fn esc(s:&str)->String{s.replace('&',"&amp;").replace('<',"&lt;").replace('>',"&gt;").replace('\"',"&quot;")}
pub fn dump(b:&BoxNode,depth:usize,out:&mut String){out.push_str(&format!("{}{} x={:.0} y={:.0} w={:.0} h={:.0}{}\n","  ".repeat(depth),b.tag,b.x,b.y,b.w,b.h,b.text.as_ref().map(|t|format!(" {:?}",t)).unwrap_or_default()));for c in &b.children{dump(c,depth+1,out);}}
