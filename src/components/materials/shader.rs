use regex::Regex;
use std::collections::HashMap;

use super::shaderlib;

pub struct ShaderParser {
    pub defines: HashMap<String, String>,
    ifdef_stack: Vec<IfdefState>,
    define_regex: Regex,
    define_val_regex: Regex,
    ifdef_regex: Regex,
    endif_regex: Regex,
    include_regex: Regex,
    else_regex: Regex,
    elseif_regex: Regex,
}
// 用于表示条件编译块的状态
struct IfdefState {
    is_active: bool,   // 当前块是否处于激活状态
    has_matched: bool, // 当前 if/elif 链中是否已经有满足的条件
}

impl ShaderParser {
    pub fn new() -> ShaderParser {
        ShaderParser {
            defines: HashMap::new(),
            ifdef_stack: Vec::new(),
            // Every directive is anchored to the start of the (trimmed) line.
            // Without the `^` a directive merely *mentioned* in a comment — or
            // in a doc string like `// see #include <CameraUniform>` — would be
            // executed, silently duplicating whatever it pulls in.
            define_regex: Regex::new(r"^#define\s+(\w+)").unwrap(),
            define_val_regex: Regex::new(r"^#define\s+(\w+)\s+(\w+)").unwrap(),
            ifdef_regex: Regex::new(r"^#ifdef\s+(\w+)").unwrap(),
            elseif_regex: Regex::new(r"^#elseif\s+(\w+)").unwrap(),
            else_regex: Regex::new(r"^#else").unwrap(),
            endif_regex: Regex::new(r"^#endif").unwrap(),
            include_regex: Regex::new(r"^#include\s+<(\w+)>").unwrap(),
        }
    }

    // add #define #ifdef #endif #include <>  syntax
    pub fn parse_shader(&mut self, shader: &str) -> String {
        // parse shader for each line
        let lines = shader.split('\n');
        let line_index = 0;
        let mut res: Vec<String> = Vec::new();
        // put ratio of size
        for line in lines {
            let res_line = self.handle_line(line, line_index);
            if res_line.is_some() {
                res.push(res_line.unwrap());
            }
        }
        return res.join("\n");
    }

    pub fn handle_line(&mut self, line: &str, line_index: usize) -> Option<String> {
        // check define val
        let define_val_vals = self.define_val_regex.captures(line.trim());
        if define_val_vals.is_some() {
            let values = define_val_vals.unwrap();
            let define_val = values.get(1).unwrap().as_str();
            let define_val_val = values.get(2).unwrap().as_str();
            self.defines
                .insert(define_val.to_string(), define_val_val.to_string());
            return None;
        }

        // check for #define
        let define_vals = self.define_regex.captures(line.trim());
        if define_vals.is_some() {
            let define_val = define_vals.unwrap().get(1).unwrap().as_str();
            self.defines
                .insert(define_val.to_string(), "true".to_string());
            return None;
        }

        // check for #ifdef
        let ifdef_vals = self.ifdef_regex.captures(line.trim());
        if ifdef_vals.is_some() {
            let ifdef_val = ifdef_vals.unwrap().get(1).unwrap().as_str();
            let is_defined = self.defines.contains_key(ifdef_val);

            self.ifdef_stack.push(IfdefState {
                is_active: is_defined,
                has_matched: is_defined,
            });
            return None;
        }

        // check for #elseif
        let elseif_vals = self.elseif_regex.captures(line.trim());
        if elseif_vals.is_some() {
            if let Some(current_state) = self.ifdef_stack.last_mut() {
                // 只有当前面的条件都不满足时，才检查当前条件
                if !current_state.has_matched {
                    let elseif_val = elseif_vals.unwrap().get(1).unwrap().as_str();
                    let is_defined = self.defines.contains_key(elseif_val);

                    current_state.is_active = is_defined;
                    if is_defined {
                        current_state.has_matched = true;
                    }
                } else {
                    // 已经有一个条件满足了，所以这个分支不活跃
                    current_state.is_active = false;
                }
            }
            return None;
        }

        // check for #else
        let else_vals = self.else_regex.captures(line.trim());
        if else_vals.is_some() {
            if let Some(current_state) = self.ifdef_stack.last_mut() {
                // else 只在没有匹配到任何条件时激活
                current_state.is_active = !current_state.has_matched;
                if current_state.is_active {
                    current_state.has_matched = true;
                }
            }
            return None;
        }

        // check for #endif
        let endif_vals = self.endif_regex.captures(line.trim());
        if endif_vals.is_some() {
            if self.ifdef_stack.len() != 0 {
                self.ifdef_stack.pop();
            }
            return None;
        }

        // check for #include
        let include_vals = self.include_regex.captures(line.trim());
        if include_vals.is_some() {
            let include_val = include_vals.unwrap().get(1).unwrap().as_str();
            if let Some(shader) = shaderlib::get_shader_lib(include_val) {
                let mut parser = ShaderParser::new();
                parser.defines = self.defines.clone();
                let res = parser.parse_shader(shader);
                return Some(res);
            } else {
                panic!(
                    "Shader include not found: {}, line_index:{}",
                    include_val, line_index
                );
            }
        }

        // match normal line
        for state in &self.ifdef_stack {
            if !state.is_active {
                return None; // 如果在任何未激活的块中，则跳过这一行
            }
        }

        Some(line.to_string())
        // check for #include
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Assert on meaning, not on whitespace: `#define` lines are consumed, and
    /// every name they declared ends up in `defines`.
    #[test]
    fn test_define_parse() {
        let shader = r#"
        #define TEST
        #define TEST2
        #define TEST3
        "#;
        let mut parser = ShaderParser::new();
        let res = parser.parse_shader(shader);

        assert!(!res.contains("#define"), "directives must be consumed");
        for name in ["TEST", "TEST2", "TEST3"] {
            assert_eq!(parser.defines.get(name).map(String::as_str), Some("true"));
        }
    }

    /// Content inside an active `#ifdef` survives; the directives themselves do
    /// not. `#define`s are hoisted as they are met, so a later `#ifdef` sees the
    /// names declared by earlier lines.
    #[test]
    fn test_ifdef_parse() {
        let shader = r#"
        #define TEST
        #ifdef TEST
        1
        #define TEST2
        #endif
        #ifdef TEST2
        2
        #define TEST3
        #endif
        "#;
        let mut parser = ShaderParser::new();
        let res = parser.parse_shader(shader);

        assert!(!res.contains("#ifdef"), "directives must be consumed");
        assert!(res.contains('1'), "the first active branch must survive");
        assert!(
            res.contains('2'),
            "a define made inside an active branch must be visible to later ifdefs"
        );
        assert_eq!(parser.defines.get("TEST3").map(String::as_str), Some("true"));
    }

    /// An `#ifdef` whose name was never defined drops its body.
    #[test]
    fn test_ifdef_inactive_branch_is_dropped() {
        let shader = r#"
        #ifdef NOPE
        should not appear
        #endif
        always appears
        "#;
        let mut parser = ShaderParser::new();
        let res = parser.parse_shader(shader);

        assert!(!res.contains("should not appear"));
        assert!(res.contains("always appears"));
    }

    /// A directive mentioned inside a comment must be left alone. This used to
    /// silently duplicate an included struct, because the regexes were not
    /// anchored to the start of the line.
    #[test]
    fn test_directives_in_comments_are_inert() {
        let shader = r#"
        // see #include <CameraUniform> for the layout
        // #define NOT_A_DEFINE
        @vertex
        fn vs_main() {}
        "#;
        let mut parser = ShaderParser::new();
        let res = parser.parse_shader(shader);

        assert!(
            res.contains("// see #include <CameraUniform>"),
            "the comment should survive verbatim"
        );
        assert!(
            !res.contains("struct CameraUniform"),
            "the include in the comment must not be expanded"
        );
        assert!(
            !parser.defines.contains_key("NOT_A_DEFINE"),
            "the define in the comment must not be registered"
        );
    }

    /// The include only emits the struct — the binding stays the shader's job,
    /// which is easy to forget and produces a `camera` unresolved-value error.
    #[test]
    fn test_include_expands_to_struct_only() {
        let shader = "#include <CameraUniform>\n";
        let mut parser = ShaderParser::new();
        let res = parser.parse_shader(shader);

        assert!(res.contains("struct CameraUniform {"));
        assert!(
            !res.contains("var<uniform> camera"),
            "the include must not declare a binding"
        );
    }

    /// `LightStruct` is the exception to the rule above: the light slot is fixed
    /// by the engine, so the snippet ships its own binding. If this ever changes
    /// to struct-only, `blinn_phong.wgsl` loses its `direction_light` binding and
    /// the pipeline fails validation.
    #[test]
    fn test_light_struct_include_carries_its_binding() {
        let shader = "#include <LightStruct>\n";
        let mut parser = ShaderParser::new();
        let res = parser.parse_shader(shader);

        assert!(res.contains("struct DirectionLight"));
        assert!(
            res.contains("@group(1) @binding(1) var<uniform> direction_light"),
            "the light binding must come along with the struct"
        );
        // The include is not re-parsed for directives, so its layout comment has
        // to survive into the output.
        assert!(res.contains("vec4<f32>  @16"));
    }

    /// Every shipped shader must resolve its includes. Renaming a snippet or
    /// dropping a `.wgsl` from `shaderlib.rs` otherwise only surfaces at pipeline
    /// creation — i.e. at runtime, in whichever app happens to use that material.
    #[test]
    fn test_shipped_shaders_resolve_all_includes() {
        let shaders: [(&str, &str); 6] = [
            ("basic.wgsl", include_str!("shaders/basic.wgsl")),
            ("blinn_phong.wgsl", include_str!("shaders/blinn_phong.wgsl")),
            ("default.wgsl", include_str!("shaders/default.wgsl")),
            ("instance.wgsl", include_str!("shaders/instance.wgsl")),
            ("meshbasic.wgsl", include_str!("shaders/meshbasic.wgsl")),
            ("sprite.wgsl", include_str!("shaders/sprite.wgsl")),
        ];

        for (name, source) in shaders {
            // `parse_shader` panics on an unknown include, so a stale name fails
            // here with the offending shader's name attached.
            let mut parser = ShaderParser::new();
            let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                parser.parse_shader(source)
            }))
            .unwrap_or_else(|_| panic!("{name} references an unknown #include"));

            assert!(
                !out.lines().any(|l| l.trim_start().starts_with("#include")),
                "{name} left an unexpanded #include behind"
            );
        }
    }

    /// A typo'd include is a loud failure, not a silently missing struct.
    #[test]
    #[should_panic(expected = "Shader include not found")]
    fn test_unknown_include_panics() {
        let mut parser = ShaderParser::new();
        parser.parse_shader("#include <CameraUnifrom>\n");
    }
}
