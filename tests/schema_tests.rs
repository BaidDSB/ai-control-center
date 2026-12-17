use ai_control_center::config::{AppConfig, EngineFamily, ModelProfile};

#[test]
fn polystrata_and_strata_expose_mmproj_and_vision_controls() {
    let mut cfg = AppConfig::default();
    for id in ["polystrata", "strata"] {
        if cfg.find_engine_family(id).is_none() {
            cfg.engines.push(EngineFamily {
                id: id.to_string(),
                name: id.to_string(),
                schema_id: id.to_string(),
                ..EngineFamily::default()
            });
        }
        let prof = ModelProfile {
            engine_family_id: id.to_string(),
            ..ModelProfile::default()
        };
        let (_, _, schema) = cfg.resolve_profile_engine(&prof);
        assert_eq!(schema.mmproj_flag.as_deref(), Some("--mmproj"), "{id} missing mmproj_flag");

        let keys: Vec<&str> = schema
            .sections
            .iter()
            .flat_map(|sec| sec.options.iter().map(|o| o.key.as_str()))
            .collect();
        assert!(keys.contains(&"vision_device"), "{id} missing vision_device");
        assert!(keys.contains(&"vision_max_tokens"), "{id} missing vision_max_tokens");
    }
}