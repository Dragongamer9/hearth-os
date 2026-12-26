//! rc.xml and menu.xml as labwc's manual describes them: `<a b="c"/>` and `<a><b>c</b></a>` are the same thing, names
//! don't mind capitals, and yes, true and on are the same word.

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Node {
    /// lower case
    pub name: String,
    pub text: String,
    pub kids: Vec<Node>,
}

pub fn read(xml: &str) -> Result<Node, String> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| e.to_string())?;
    Ok(node(doc.root_element()))
}

fn node(n: roxmltree::Node<'_, '_>) -> Node {
    let mut kids: Vec<Node> = n
        .attributes()
        .map(|a| Node { name: a.name().to_ascii_lowercase(), text: a.value().trim().to_string(), kids: Vec::new() })
        .collect();
    kids.extend(n.children().filter(|c| c.is_element()).map(node));
    let text: String = n.children().filter(|c| c.is_text()).filter_map(|c| c.text()).collect();
    Node { name: n.tag_name().name().to_ascii_lowercase(), text: text.trim().to_string(), kids }
}

/// yes, true, on / no, false, off
pub fn yes_no(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "yes" | "true" | "on" => Some(true),
        "no" | "false" | "off" => Some(false),
        _ => None,
    }
}

impl Node {
    pub fn children<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> + 'a {
        self.kids.iter().filter(move |k| k.name == name)
    }
    /// The last one called that (a later setting wins).
    pub fn child(&self, name: &str) -> Option<&Node> {
        self.kids.iter().rev().find(|k| k.name == name)
    }
    /// The words of the child called that; None when it isn't there.
    pub fn text(&self, name: &str) -> Option<String> {
        self.child(name).map(|k| k.text.clone())
    }
    pub fn own_text(&self) -> Option<String> {
        (!self.text.is_empty()).then(|| self.text.clone())
    }
    pub fn maybe(&self, name: &str) -> Option<bool> {
        self.text(name).and_then(|t| yes_no(&t))
    }
    pub fn yes(&self, name: &str, default: bool) -> bool {
        self.maybe(name).unwrap_or(default)
    }
    pub fn number<T: std::str::FromStr>(&self, name: &str) -> Option<T> {
        self.text(name).and_then(|t| t.parse().ok())
    }
    /// `a/b/c`: a child of a child of a child.
    pub fn at(&self, path: &str) -> Option<&Node> {
        path.split('/').try_fold(self, |n, p| n.child(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attributes_are_children() {
        let a = read("<labwc_config><core gap=\"6\"/></labwc_config>").unwrap();
        let b = read("<labwc_config><core><gap> 6 </gap></core></labwc_config>").unwrap();
        assert_eq!(a.at("core/gap"), b.at("core/gap"));
        assert_eq!(a.child("core").unwrap().number::<i32>("gap"), Some(6));
        assert!(read("<a><b></a>").is_err());
        assert_eq!(read("<A onRelease='On'/>").unwrap().maybe("onrelease"), Some(true));
    }
}
