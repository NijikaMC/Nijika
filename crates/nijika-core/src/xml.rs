//! Small namespace-aware XML tree shared by Maven parsers; no DTD or external entities.
use std::collections::BTreeSet;

use quick_xml::{events::Event, name::ResolveResult, reader::NsReader};

use crate::{NijikaError, Result};

#[derive(Debug)]
pub(crate) struct Node {
    pub name: String,
    pub text: String,
    pub children: Vec<Node>,
    same_namespace: bool,
}

pub(crate) fn error(message: impl Into<String>) -> NijikaError {
    NijikaError::Xml {
        message: message.into(),
    }
}

impl Node {
    pub fn container(&self) -> Result<()> {
        if !self.text.bytes().all(xml_space) {
            return Err(error(format!("unexpected text in {}", self.name)));
        }
        Ok(())
    }

    pub fn named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.children
            .iter()
            .filter(move |child| child.same_namespace && child.name == name)
    }

    pub fn child(&self, name: &str) -> Result<Option<&Node>> {
        self.container()?;
        let mut children = self
            .children
            .iter()
            .filter(|child| child.same_namespace && child.name == name);
        let child = children.next();
        if children.next().is_some() {
            return Err(error(format!("duplicate {name} in {}", self.name)));
        }
        Ok(child)
    }

    pub fn value(&self) -> Result<String> {
        if !self.children.is_empty() {
            return Err(error(format!("unexpected nested element in {}", self.name)));
        }
        Ok(self
            .text
            .trim_matches(|c| matches!(c, ' ' | '\t' | '\r' | '\n'))
            .to_owned())
    }

    pub fn optional(&self, name: &str) -> Result<Option<String>> {
        self.child(name)?.map(Node::value).transpose()
    }

    pub fn maven_children(&self) -> impl Iterator<Item = &Node> {
        self.children.iter().filter(|child| child.same_namespace)
    }
}

fn valid_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..='\u{10ffff}')
}

fn xml_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

fn name_start(c: char) -> bool {
    c == '_'
        || c.is_ascii_alphabetic()
        || matches!(c,
        '\u{c0}'..='\u{d6}' | '\u{d8}'..='\u{f6}' | '\u{f8}'..='\u{2ff}' |
        '\u{370}'..='\u{37d}' | '\u{37f}'..='\u{1fff}' | '\u{200c}'..='\u{200d}' |
        '\u{2070}'..='\u{218f}' | '\u{2c00}'..='\u{2fef}' | '\u{3001}'..='\u{d7ff}' |
        '\u{f900}'..='\u{fdcf}' | '\u{fdf0}'..='\u{fffd}' | '\u{10000}'..='\u{effff}')
}

fn validate_name(bytes: &[u8]) -> Result<()> {
    let name = std::str::from_utf8(bytes).map_err(|e| error(e.to_string()))?;
    let mut parts = name.split(':');
    for part in parts.by_ref().take(2) {
        let mut chars = part.chars();
        if !chars.next().is_some_and(name_start) || !chars.all(|c| {
            name_start(c) || c.is_ascii_digit() || matches!(c, '-' | '.' | '\u{b7}' | '\u{300}'..='\u{36f}' | '\u{203f}'..='\u{2040}')
        }) {
            return Err(error("invalid XML qualified name"));
        }
    }
    if parts.next().is_some() {
        return Err(error("invalid XML qualified name"));
    }
    Ok(())
}

fn namespace<'a>(result: ResolveResult<'a>) -> Result<Option<std::borrow::Cow<'a, str>>> {
    match result {
        ResolveResult::Unbound => Ok(None),
        ResolveResult::Bound(ns) => {
            let raw = std::str::from_utf8(ns.into_inner()).map_err(|e| error(e.to_string()))?;
            quick_xml::escape::unescape(raw)
                .map(Some)
                .map_err(|e| error(e.to_string()))
        }
        ResolveResult::Unknown(_) => Err(error("undeclared XML namespace prefix")),
    }
}

/// Enforces exactly one expected root, well-formed UTF-8 XML 1.0, and depth at most 128.
/// Foreign namespace elements are retained but never mistaken for Maven fields.
pub(crate) fn parse(input: &str, root_name: &str, allowed_namespaces: &[&str]) -> Result<Node> {
    if !input.chars().all(valid_char) {
        return Err(error("invalid XML control character"));
    }
    let mut reader = NsReader::from_str(input);
    reader.config_mut().check_comments = true;
    let mut stack: Vec<Node> = Vec::new();
    let mut root = None;
    let mut root_namespace = None;
    let mut declaration = false;
    let mut prolog_started = false;
    loop {
        let event = reader.read_event().map_err(|e| error(e.to_string()))?;
        match &event {
            Event::Start(start) | Event::Empty(start) => {
                if stack.len() >= 128 {
                    return Err(error("XML nesting exceeds 128 elements"));
                }
                if root.is_some() && stack.is_empty() {
                    return Err(error("multiple XML root elements"));
                }
                validate_name(start.name().as_ref())?;
                if start
                    .name()
                    .prefix()
                    .is_some_and(|prefix| prefix.is_xmlns())
                {
                    return Err(error("xmlns cannot be used as an element prefix"));
                }
                let ns = namespace(reader.resolve_element(start.name()).0)?;
                let local_name = std::str::from_utf8(start.local_name().as_ref())
                    .map_err(|e| error(e.to_string()))?
                    .to_owned();
                if stack.is_empty() {
                    if local_name != root_name
                        || ns
                            .as_deref()
                            .is_some_and(|ns| !allowed_namespaces.contains(&ns))
                    {
                        return Err(error(format!("expected Maven {root_name} root")));
                    }
                    root_namespace = ns.as_deref().map(str::to_owned);
                }
                let mut attributes = BTreeSet::new();
                for attribute in start.attributes() {
                    let attribute = attribute.map_err(|e| error(e.to_string()))?;
                    validate_name(attribute.key.as_ref())?;
                    if attribute.value.contains(&b'<') {
                        return Err(error("unescaped < in XML attribute"));
                    }
                    let value = attribute
                        .decode_and_unescape_value(reader.decoder())
                        .map_err(|e| error(e.to_string()))?;
                    if !value.chars().all(valid_char) {
                        return Err(error("invalid character reference in XML attribute"));
                    }
                    if let Some(binding) = attribute.key.as_namespace_binding() {
                        use quick_xml::name::PrefixDeclaration;
                        let xml_uri = "http://www.w3.org/XML/1998/namespace";
                        let valid = match binding {
                            PrefixDeclaration::Named(b"xml") => value == xml_uri,
                            PrefixDeclaration::Named(_) => !value.is_empty() && value != xml_uri,
                            PrefixDeclaration::Default => value != xml_uri,
                        };
                        if !valid || value == "http://www.w3.org/2000/xmlns/" {
                            return Err(error("invalid reserved or empty XML namespace binding"));
                        }
                    }
                    let (attr_ns, local) = reader.resolve_attribute(attribute.key);
                    let attr_ns = namespace(attr_ns)?;
                    if !attributes.insert((attr_ns, local.into_inner())) {
                        return Err(error("duplicate expanded XML attribute"));
                    }
                }
                let node = Node {
                    name: local_name,
                    text: String::new(),
                    children: Vec::new(),
                    same_namespace: ns.as_deref() == root_namespace.as_deref(),
                };
                if matches!(event, Event::Empty(_)) {
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(node);
                    } else {
                        root = Some(node);
                    }
                } else {
                    stack.push(node);
                }
                prolog_started = true;
            }
            Event::End(_) => {
                let node = stack
                    .pop()
                    .ok_or_else(|| error("unexpected XML closing tag"))?;
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                } else {
                    root = Some(node);
                }
            }
            Event::Text(text) => {
                let text = text.xml10_content().map_err(|e| error(e.to_string()))?;
                if text.contains("]]>") {
                    return Err(error("unescaped ]]> in XML text"));
                }
                if let Some(node) = stack.last_mut() {
                    node.text.push_str(&text);
                } else if !text.bytes().all(xml_space) {
                    return Err(error("text outside XML root"));
                } else if !text.is_empty() {
                    prolog_started = true;
                }
            }
            Event::GeneralRef(reference) => {
                let raw = reference.as_ref();
                let value = match raw {
                    b"amp" => '&',
                    b"lt" => '<',
                    b"gt" => '>',
                    b"apos" => '\'',
                    b"quot" => '"',
                    _ => {
                        let digits = raw.strip_prefix(b"#x").or_else(|| raw.strip_prefix(b"#"));
                        let radix = if raw.starts_with(b"#x") { 16 } else { 10 };
                        if !digits.is_some_and(|digits| {
                            !digits.is_empty()
                                && digits.iter().all(|byte| {
                                    if radix == 16 {
                                        byte.is_ascii_hexdigit()
                                    } else {
                                        byte.is_ascii_digit()
                                    }
                                })
                        }) {
                            return Err(error("unknown entity or invalid XML character reference"));
                        }
                        reference
                            .resolve_char_ref()
                            .map_err(|e| error(e.to_string()))?
                            .ok_or_else(|| error("unknown XML entity"))?
                    }
                };
                if !valid_char(value) {
                    return Err(error("invalid XML character reference"));
                }
                stack
                    .last_mut()
                    .ok_or_else(|| error("reference outside XML root"))?
                    .text
                    .push(value);
            }
            Event::CData(text) => {
                let text = text.xml10_content().map_err(|e| error(e.to_string()))?;
                stack
                    .last_mut()
                    .ok_or_else(|| error("CDATA outside XML root"))?
                    .text
                    .push_str(&text);
            }
            Event::DocType(_) => return Err(error("DOCTYPE is not allowed")),
            Event::Decl(decl) => {
                if declaration || prolog_started || !stack.is_empty() || root.is_some() {
                    return Err(error("misplaced XML declaration"));
                }
                let declaration_text =
                    std::str::from_utf8(decl.as_ref()).map_err(|e| error(e.to_string()))?;
                let declaration_start =
                    quick_xml::events::BytesStart::from_content(declaration_text, 3);
                let mut last = 0;
                for attribute in declaration_start.attributes() {
                    let attribute = attribute.map_err(|e| error(e.to_string()))?;
                    let order = match attribute.key.as_ref() {
                        b"version" => 1,
                        b"encoding" => 2,
                        b"standalone" => 3,
                        _ => return Err(error("unknown XML declaration attribute")),
                    };
                    if order <= last {
                        return Err(error("duplicate or out-of-order XML declaration attribute"));
                    }
                    last = order;
                }
                if decl.version().map_err(|e| error(e.to_string()))?.as_ref() != b"1.0" {
                    return Err(error("only XML 1.0 is supported"));
                }
                if let Some(encoding) = decl.encoding() {
                    let encoding = encoding.map_err(|e| error(e.to_string()))?;
                    if !encoding.eq_ignore_ascii_case(b"utf-8") {
                        return Err(error("XML string input must declare UTF-8"));
                    }
                }
                if let Some(standalone) = decl.standalone() {
                    if !matches!(
                        standalone.map_err(|e| error(e.to_string()))?.as_ref(),
                        b"yes" | b"no"
                    ) {
                        return Err(error("invalid XML standalone declaration"));
                    }
                }
                declaration = true;
            }
            Event::Comment(_) => prolog_started = true,
            Event::PI(instruction) => {
                validate_name(instruction.target())?;
                if instruction.target().eq_ignore_ascii_case(b"xml") {
                    return Err(error("reserved XML processing instruction target"));
                }
                prolog_started = true;
            }
            Event::Eof => break,
        }
    }
    if !stack.is_empty() {
        return Err(error("unclosed XML element"));
    }
    root.ok_or_else(|| error("missing XML root"))
}
