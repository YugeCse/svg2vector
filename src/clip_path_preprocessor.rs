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

                let own_clip_rule = get_clip_rule(&element);

                let clip_rule = match own_clip_rule.as_deref() {
                    Some("inherit") => parent_clip_rule.clone(),
                    Some(value) => Some(value.to_string()),
                    None => parent_clip_rule.clone(),
                };

                let mut descendants = flatten_children(
                    std::mem::take(&mut element.children),
                    transform,
                    clip_rule
                );

                result.append(&mut descendants);
            }

            XMLNode::Element(mut element) => {
                // 合并 transform
                if let Some(transform) = parent_transform.as_deref() {
                    let own_transform = element.attributes.remove("transform");

                    let merged = merge_transform(Some(transform), own_transform.as_deref());

                    if let Some(merged) = merged {
                        element.attributes.insert("transform".to_string(), merged);
                    }
                }

                // 处理 clip-rule 继承
                apply_clip_rule(&mut element, parent_clip_rule.as_deref());

                result.push(XMLNode::Element(element));
            }

            other => result.push(other),
        }
    }

    result
}

fn get_clip_rule(element: &Element) -> Option<String> {
    // CSS style 优先级高于 presentation attribute
    if let Some(value) = get_style_property(element, "clip-rule") {
        return Some(value);
    }

    element.attributes.get("clip-rule").cloned()
}

fn get_style_property(element: &Element, property: &str) -> Option<String> {
    let style = element.attributes.get("style")?;

    style.split(';').find_map(|declaration| {
        let (key, value) = declaration.split_once(':')?;

        if key.trim().eq_ignore_ascii_case(property) {
            Some(value.trim().to_string())
        } else {
            None
        }
    })
}

fn set_style_property(element: &mut Element, property: &str, value: &str) {
    let mut declarations = Vec::new();
    let mut replaced = false;

    if let Some(style) = element.attributes.get("style") {
        for declaration in style.split(';') {
            let declaration = declaration.trim();

            if declaration.is_empty() {
                continue;
            }

            if let Some((key, _)) = declaration.split_once(':') {
                if key.trim().eq_ignore_ascii_case(property) {
                    if !replaced {
                        declarations.push(format!("{property}:{value}"));
                        replaced = true;
                    }
                    continue;
                }
            }

            declarations.push(declaration.to_string());
        }
    }

    if !replaced {
        declarations.push(format!("{property}:{value}"));
    }

    element.attributes.insert("style".to_string(), declarations.join(";"));
}

fn apply_clip_rule(element: &mut Element, parent_clip_rule: Option<&str>) {
    let style_rule = get_style_property(element, "clip-rule");
    let attr_rule = element.attributes.get("clip-rule").cloned();

    // style 优先于 clip-rule 属性
    if let Some(rule) = style_rule {
        if rule.eq_ignore_ascii_case("inherit") {
            if let Some(parent_rule) = parent_clip_rule {
                set_style_property(element, "clip-rule", parent_rule);
            }
        }

        return;
    }

    if let Some(rule) = attr_rule {
        if rule.eq_ignore_ascii_case("inherit") {
            if let Some(parent_rule) = parent_clip_rule {
                element.attributes.insert("clip-rule".to_string(), parent_rule.to_string());
            }
        }

        return;
    }

    if let Some(parent_rule) = parent_clip_rule {
        element.attributes.insert("clip-rule".to_string(), parent_rule.to_string());
    }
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
