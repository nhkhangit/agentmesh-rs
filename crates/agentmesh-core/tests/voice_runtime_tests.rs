use agentmesh_core::kernel::config::MeshConfig;
use agentmesh_core::runtime::AgentMeshRuntime;
use agentmesh_core::voice::fsm::VoiceState;

#[test]
fn test_voice_vad_barge_in_and_unified_runtime() {
    let cfg = MeshConfig {
        demo_mode: true,
        ..MeshConfig::default()
    };
    let rt = AgentMeshRuntime::build(cfg).unwrap();

    // Runtime demo seeding check across all 50 features
    assert_eq!(rt.registry.enabled_count(), 50);
    assert!(rt.audit.verify_chain().0);
    assert!(!rt.workflows.list().is_empty());
    assert!(!rt.hitl.list().is_empty());
    assert!(rt.roi.summary(&rt.default_tenant.tenant_id).total_value_usd > 500.0);

    // Voice VAD frame sequence: speech -> silence -> silence triggers End-Of-Turn
    let speech = vec![200_u8; 64];
    let silence = vec![32_u8; 64];
    let r1 = rt.voice.ingest_audio_frame("v1", &speech);
    assert!(r1.voice_active);
    assert_eq!(r1.state, VoiceState::Listening);

    let r2 = rt.voice.ingest_audio_frame("v1", &silence);
    assert!(!r2.end_of_turn_detected);
    let r3 = rt.voice.ingest_audio_frame("v1", &silence);
    assert!(r3.end_of_turn_detected);
    assert_eq!(r3.state, VoiceState::Thinking);

    // Voice turn + Barge-In truncation
    let full = rt
        .voice
        .process_turn(
            &rt.default_tenant,
            "v2",
            "Check order ORD-1001 and Nova Retail upgrade",
            None,
        )
        .unwrap();
    assert!(!full.metrics.interrupted);
    assert!(full.chunks.len() >= 2);

    let interrupted = rt
        .voice
        .process_turn(
            &rt.default_tenant,
            "v2",
            "Check order ORD-1001 and Nova Retail upgrade",
            Some(1),
        )
        .unwrap();
    assert!(interrupted.metrics.interrupted);
    assert_eq!(interrupted.state, VoiceState::Interrupted);
    assert_eq!(interrupted.metrics.audio_chunks_emitted, 1);

    let ack = rt.voice.trigger_barge_in("v2");
    assert_eq!(ack.state, VoiceState::Listening);

    // Call transcript archive + urgent warm transfer
    let rec = rt.call_archive.record_turn(
        "v2",
        "ACC-901",
        "Please escalate ORD-1001 breach immediately!",
        "Escalating to P0",
    );
    assert_eq!(rec.sentiment, "urgent_negative");
    assert!(rec.warm_transfer_ticket.is_some());
}
