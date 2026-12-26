//! Bridge boundaries. Nothing here claims Servo or SpiderMonkey integration yet.
//! Blood owns the direction for DOM, style, layout and local data policy.
//! Rust owns the shell, process boundary and platform adapters today.
//! Servo components and SpiderMonkey enter behind these traits after licence,
//! build and sandbox review. Until then adapters return NotIntegrated.
//! Full JavaScript plan: docs/JAVASCRIPT_BRIDGE.md
#[derive(Debug, Clone, PartialEq)]
pub enum BridgeError {
    NotIntegrated(&'static str),
    CapabilityDenied(&'static str),
}
/// What a script may touch. Everything defaults to denied; the shell grants
/// per origin, per session, and every grant is logged. See bridge doc.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Capabilities {
    pub dom_read: bool,
    pub dom_write: bool,
    pub network_same_origin: bool,
    pub storage_local: bool,
    pub clipboard: bool,
    pub credentials: bool,
}
/// The only way script changes the page: named mutations the engine applies
/// and can audit, never raw pointers into the DOM.
#[derive(Debug, Clone, PartialEq)]
pub enum DomMutation {
    SetText { selector: String, text: String },
    SetAttribute { selector: String, name: String, value: String },
    AppendElement { parent_selector: String, tag: String, text: String },
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScriptOutcome {
    pub value: String,
    pub mutations: Vec<DomMutation>,
}
pub trait ScriptEngine {
    fn name(&self) -> &'static str;
    fn eval(&mut self, source: &str, caps: Capabilities) -> Result<ScriptOutcome, BridgeError>;
}
pub trait LayoutEngine { fn name(&self) -> &'static str; }
/// Planned adapter. Returns NotIntegrated until the separate process spike
/// in docs/JAVASCRIPT_BRIDGE.md passes its sandbox proof.
pub struct SpiderMonkeyBridge;
impl ScriptEngine for SpiderMonkeyBridge {
    fn name(&self) -> &'static str { "spidermonkey bridge planned, not integrated" }
    fn eval(&mut self, _s: &str, _c: Capabilities) -> Result<ScriptOutcome, BridgeError> {
        Err(BridgeError::NotIntegrated("SpiderMonkey not integrated in proof 0.0.2"))
    }
}
/// Default engine today: scripts are counted and reported, never executed.
pub struct NullScriptEngine;
impl ScriptEngine for NullScriptEngine {
    fn name(&self) -> &'static str { "null engine, scripts not executed" }
    fn eval(&mut self, _s: &str, _c: Capabilities) -> Result<ScriptOutcome, BridgeError> {
        Err(BridgeError::CapabilityDenied("script execution denied by default"))
    }
}
pub struct ServoBridge;
impl LayoutEngine for ServoBridge { fn name(&self) -> &'static str { "servo bridge planned, not integrated" } }
pub struct BloodCore;
impl LayoutEngine for BloodCore { fn name(&self) -> &'static str { "blood core checked with blood 0.0.23, rust proof mirror for layout today" } }
/// Count script elements so the shell can report what was not run.
pub fn count_scripts(doc: &crate::dom::Element) -> usize {
    let mut n = if doc.tag == "script" { 1 } else { 0 };
    for c in &doc.children { if let crate::dom::Node::Element(e) = c { n += count_scripts(e); } }
    n
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scripts_denied_by_default() {
        let mut e = NullScriptEngine;
        assert_eq!(e.eval("alert(1)", Capabilities::default()),
            Err(BridgeError::CapabilityDenied("script execution denied by default")));
        let mut sm = SpiderMonkeyBridge;
        assert!(matches!(sm.eval("1+1", Capabilities::default()), Err(BridgeError::NotIntegrated(_))));
    }
    #[test]
    fn counts_scripts() {
        let doc = crate::html::parse("<body><script>a</script><p>x</p><script src='/s.js'></script></body>");
        assert_eq!(count_scripts(&doc), 2);
    }
}
