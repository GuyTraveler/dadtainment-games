//! The game's WGSL, checked the way the engine checks it before anything
//! reaches the GPU: parsed and validated by naga against the engine's API
//! stub, with entry points that call what the contract says a material
//! defines (dadtainment src/scene3d/material.rs, `check`).

#[cfg(test)]
mod tests {
    const STUB: &str = include_str!("../../../../dadtainment/src/scene3d/material_stub.wgsl");

    fn check(name: &str, code: &str, vertex: bool) {
        assert!(
            !code.contains("#import") && !code.contains("@group(") && !code.contains("@binding("),
            "{name}: no imports or bindings"
        );
        let mut src = String::from(STUB);
        let offset = src.lines().count();
        src.push_str(code);
        src.push_str("\n@fragment fn dad_check_fragment() -> @location(0) vec4<f32> { var f: DadFragment; return dad_fragment(f); }\n");
        if vertex {
            src.push_str("@vertex fn dad_check_vertex() -> @builtin(position) vec4<f32> { var v: DadVertex; let o: DadVertexOut = dad_vertex(v); return vec4<f32>(o.world_position, 1.0); }\n");
        }
        let module = naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| {
            panic!(
                "{name} (game code from line {}): {}",
                offset + 1,
                e.emit_to_string(&src)
            )
        });
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap_or_else(|e| {
            panic!(
                "{name} (game code from line {}): {}",
                offset + 1,
                e.emit_to_string(&src)
            )
        });
    }

    #[test]
    fn shaders_pass_the_engines_check() {
        check("stage", include_str!("../assets/shaders/stage.wgsl"), false);
        check(
            "anchors",
            include_str!("../assets/shaders/anchors.wgsl"),
            true,
        );
        check("crowd", include_str!("../assets/shaders/crowd.wgsl"), true);
    }
}
