use xmltree::{ Element, EmitterConfig, XMLNode };

/// 展平 clipPath 内部的 g，并将其 transform 传递给子元素。
pub fn preprocess(svg: &str) -> Result<String, String> {
    let mut root = Element::parse(svg.as_bytes()).map_err(|e|
        format!("Failed to parse SVG XML: {e}")
    )?;

    process_clip_paths(&mut root);

    let mut output = Vec::new();

    root
        .write_with_config(&mut output, EmitterConfig::new().perform_indent(false))
        .map_err(|e| format!("Failed to serialize SVG XML: {e}"))?;

    String::from_utf8(output).map_err(|e| format!("Invalid UTF-8 in SVG XML: {e}"))
}

/// 递归查找所有 clipPath。
fn process_clip_paths(element: &mut Element) {
    if element.name == "clipPath" {
        element.children = flatten_children(std::mem::take(&mut element.children), None, None);
        return;
    }

    for child in &mut element.children {
        if let XMLNode::Element(child_element) = child {
            process_clip_paths(child_element);
        }
    }
}

fn flatten_children(
    children: Vec<XMLNode>,
    parent_transform: Option<String>,
    parent_clip_rule: Option<String>
) -> Vec<XMLNode> {
    let mut result = Vec::new();

    for node in children {
        match node {
            XMLNode::Element(mut element) if element.name == "g" => {
                let own_transform = element.attributes.remove("transform");

                let transform = merge_transform(
                    parent_transform.as_deref(),
                    own_transform.as_deref()
                );

                let own_clip_rule = element.attributes.remove("clip-rule");

                let clip_rule = own_clip_rule.or_else(|| parent_clip_rule.clone());

                let mut descendants = flatten_children(
                    std::mem::take(&mut element.children),
                    transform,
                    clip_rule
                );

                result.append(&mut descendants);
            }

            XMLNode::Element(mut element) => {
                if let Some(transform) = parent_transform.as_deref() {
                    let own_transform = element.attributes.remove("transform");

                    let merged = merge_transform(Some(transform), own_transform.as_deref());

                    if let Some(merged) = merged {
                        element.attributes.insert("transform".to_string(), merged);
                    }
                }

                if !element.attributes.contains_key("clip-rule") {
                    if let Some(clip_rule) = parent_clip_rule.as_ref() {
                        element.attributes.insert("clip-rule".to_string(), clip_rule.clone());
                    }
                }

                result.push(XMLNode::Element(element));
            }

            other => result.push(other),
        }
    }

    result
}

/// 合并父子 transform。
///
/// SVG transform 列表按顺序组合，
/// 父级变换放在子级变换之前。
fn merge_transform(parent: Option<&str>, child: Option<&str>) -> Option<String> {
    match (parent, child) {
        (Some(parent), Some(child)) => { Some(format!("{parent} {child}")) }
        (Some(parent), None) => Some(parent.to_string()),
        (None, Some(child)) => Some(child.to_string()),
        (None, None) => None,
    }
}
