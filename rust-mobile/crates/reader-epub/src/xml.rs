//! XML tree backed by roxmltree. External entities are never resolved.
use std::collections::HashMap;
#[derive(Debug, Default)]
pub struct Node {
    pub name: String,
    pub attrs: HashMap<String, String>,
    pub children: Vec<usize>,
    pub text: String,
}
#[derive(Debug)]
pub struct Document {
    pub nodes: Vec<Node>,
}
impl Document {
    pub fn parse(s: &str) -> Result<Self, String> {
        // EPUB documents commonly include a harmless XHTML DOCTYPE. The parser
        // does not fetch external DTDs. Limit the total number of nodes.
        let options = roxmltree::ParsingOptions {
            allow_dtd: true,
            nodes_limit: 1_000_000,
            ..Default::default()
        };
        let source =
            roxmltree::Document::parse_with_options(s, options).map_err(|e| e.to_string())?;
        let mut out = Self {
            nodes: vec![Node::default()],
        };
        fn append(
            out: &mut Document,
            node: roxmltree::Node<'_, '_>,
            parent: usize,
            depth: usize,
        ) -> Result<(), String> {
            if depth > 256 {
                return Err("XML nesting limit exceeded".into());
            }
            if !(node.is_element() || node.is_text()) {
                return Ok(());
            }
            let mut result = Node::default();
            if node.is_text() {
                result.name = "#text".into();
                result.text = node.text().unwrap_or("").into()
            } else {
                result.name = node.tag_name().name().into();
                for attr in node.attributes() {
                    let key = if attr.namespace() == Some("http://www.idpf.org/2007/ops") {
                        format!("epub:{}", attr.name())
                    } else {
                        attr.name().to_string()
                    };
                    result.attrs.insert(key, attr.value().into());
                }
            }
            let id = out.nodes.len();
            out.nodes.push(result);
            out.nodes[parent].children.push(id);
            for child in node.children() {
                append(out, child, id, depth + 1)?
            }
            Ok(())
        }
        append(&mut out, source.root_element(), 0, 0)?;
        Ok(out)
    }
    /// Lenient HTML5 fallback for malformed or entity-rich chapter XHTML.
    pub fn parse_html(s: &str) -> Result<Self, String> {
        use html5ever::tendril::TendrilSink;
        use markup5ever_rcdom::{Handle, NodeData, RcDom};
        let dom = html5ever::parse_document(RcDom::default(), Default::default()).one(s);
        let mut out = Self {
            nodes: vec![Node::default()],
        };
        fn append(
            out: &mut Document,
            node: &Handle,
            parent: usize,
            depth: usize,
        ) -> Result<(), String> {
            if depth > 256 || out.nodes.len() > 1_000_000 {
                return Err("HTML complexity limit exceeded".into());
            }
            let mut result = Node::default();
            match &node.data {
                NodeData::Text { contents } => {
                    result.name = "#text".into();
                    result.text = contents.borrow().to_string();
                }
                NodeData::Element { name, attrs, .. } => {
                    result.name = name.local.to_string();
                    for a in attrs.borrow().iter() {
                        result
                            .attrs
                            .insert(a.name.local.to_string(), a.value.to_string());
                    }
                }
                _ => {
                    for child in node.children.borrow().iter() {
                        append(out, child, parent, depth + 1)?
                    }
                    return Ok(());
                }
            }
            let id = out.nodes.len();
            out.nodes.push(result);
            out.nodes[parent].children.push(id);
            for child in node.children.borrow().iter() {
                append(out, child, id, depth + 1)?
            }
            Ok(())
        }
        append(&mut out, &dom.document, 0, 0)?;
        Ok(out)
    }
    pub fn local(&self, i: usize) -> &str {
        &self.nodes[i].name
    }
    pub fn first(&self, name: &str) -> Option<usize> {
        (1..self.nodes.len()).find(|&i| self.local(i).eq_ignore_ascii_case(name))
    }
    pub fn text(&self, i: usize) -> String {
        let n = &self.nodes[i];
        if n.name == "#text" {
            return n.text.clone();
        }
        n.children.iter().map(|&c| self.text(c)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn html_fallback_decodes_entities_and_recovers_malformed_markup() {
        let html = "<html><body><p>fish &amp; chips &nbsp; <b>tasty</body></html>";
        assert!(Document::parse(html).is_err());
        let doc = Document::parse_html(html).unwrap();
        let text = doc.text(doc.first("body").unwrap());
        assert!(text.contains("fish & chips"));
        assert!(text.contains("tasty"));
    }
}
