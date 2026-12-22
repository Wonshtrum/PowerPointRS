use std::fmt::Write;

#[derive(Debug, Clone)]
pub struct Node {
    tag: String,
    text: Option<String>,
    attrs: Vec<(String, String)>,
    children: Vec<Node>,
}

fn escape_attr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

fn escape_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(c),
        }
    }
    out
}

impl Node {
    pub fn new<S: Into<String>>(tag: S) -> Self {
        Self {
            tag: tag.into(),
            text: None,
            attrs: Vec::new(),
            children: Vec::new(),
        }
    }

    pub fn with_text<T: Into<String>>(mut self, text: T) -> Self {
        self.text = Some(text.into());
        self
    }
    pub fn with_attr<K: Into<String>, V: Into<String>>(mut self, k: K, v: V) -> Self {
        self.attrs.push((k.into(), v.into()));
        self
    }
    pub fn with_attrs(mut self, attrs: &[(&str, &str)]) -> Self {
        self.attrs = attrs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        self
    }

    pub fn attr<K: Into<String>, V: Into<String>>(&mut self, k: K, v: V) -> &mut Self {
        self.attrs.push((k.into(), v.into()));
        self
    }

    pub fn text<T: Into<String>>(&mut self, text: T) -> &mut Self {
        self.text = Some(text.into());
        self
    }

    pub fn open<T: Into<String>>(&mut self, tag: T, attrs: &[(&str, &str)]) -> &mut Node {
        self.children.push(Node::new(tag).with_attrs(attrs));
        self.children.last_mut().unwrap()
    }

    pub fn open_and<T: Into<String>, F: FnOnce(&mut Node)>(
        &mut self,
        tag: T,
        attrs: &[(&str, &str)],
        f: F,
    ) -> &mut Node {
        f(self.open(tag, attrs));
        self
    }

    pub fn open_and_close<T: Into<String>>(&mut self, tag: T, attrs: &[(&str, &str)]) -> &mut Node {
        self.open(tag, attrs);
        self
    }

    pub fn append(&mut self, child: Node) -> &mut Node {
        self.children.push(child);
        self.children.last_mut().unwrap()
    }

    fn write(&self, out: &mut String, depth: usize, pretty: bool) {
        if pretty {
            for _ in 0..depth {
                out.push(' ');
            }
        }
        write!(out, "<{}", self.tag).unwrap();
        for (k, v) in &self.attrs {
            write!(out, " {}=\"{}\"", k, escape_attr(v)).unwrap();
        }
        let has_text = self.text.is_some();
        if self.children.is_empty() && !has_text {
            out.push_str("/>");
        } else {
            out.push('>');
            if let Some(text) = &self.text {
                out.push_str(&escape_text(text));
            } else {
                if pretty {
                    out.push('\n');
                }
                for child in &self.children {
                    child.write(out, depth + 1, pretty);
                    if pretty {
                        out.push('\n');
                    }
                }
                if pretty {
                    for _ in 0..depth {
                        out.push(' ');
                    }
                }
            }
            write!(out, "</{}>", self.tag).unwrap();
        }
    }

    /// Render as compact XML (no extra whitespace between tags).
    pub fn to_string_compact(&self) -> String {
        let mut out = String::new();
        self.write(&mut out, 0, false);
        out
    }

    /// Render as indented, human-readable XML (1 space per depth level).
    pub fn to_string_pretty(&self) -> String {
        let mut out = String::new();
        self.write(&mut out, 0, true);
        out
    }
}

impl std::fmt::Display for Node {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_string_compact())
    }
}

#[cfg(test)]
mod tests {
    use super::Node;

    #[test]
    fn builds_nested_tree() {
        let mut root = Node::new("p:tavLst");
        root.open("p:tav", &[("tm", "0"), ("fmla", "$")])
            .open("p:val", &[])
            .open_and_close("p:fltVal", &[("val", "0")]);
        root.open("p:tav", &[("tm", "100000")])
            .open("p:val", &[])
            .open_and_close("p:fltVal", &[("val", "1")]);

        let xml = root.to_string_compact();
        assert_eq!(
            xml,
            "<p:tavLst><p:tav tm=\"0\" fmla=\"$\"><p:val><p:fltVal val=\"0\"/></p:val></p:tav><p:tav tm=\"100000\"><p:val><p:fltVal val=\"1\"/></p:val></p:tav></p:tavLst>"
        );
    }

    #[test]
    fn self_closing_leaf() {
        let node = Node::new("a:off").with_attrs(&[("x", "0"), ("y", "0")]);
        assert_eq!(node.to_string_compact(), "<a:off x=\"0\" y=\"0\"/>");
    }
}
